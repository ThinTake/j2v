use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use j2v_timeline::query::ActiveNodeState;
use j2v_types::data_uri;
use j2v_types::style::{ObjectFit, Style};
use skia_safe::{
    skottie::Animation, Canvas, Color4f, Paint, PaintStyle, PathBuilder, Point, Rect,
};

#[derive(Clone, Default)]
pub struct LottieCache {
    base_dir: Option<PathBuf>,
    // `seek_frame` mutates the Skia scene graph behind `&self`, so each
    // cached animation carries its own mutex: seek+render are atomic
    // per animation, never raced across parallel workers.
    animations: Arc<Mutex<HashMap<String, Arc<Mutex<Animation>>>>>,
}

impl LottieCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_base_dir(base_dir: impl AsRef<Path>) -> Self {
        Self {
            base_dir: Some(base_dir.as_ref().to_path_buf()),
            ..Default::default()
        }
    }

    pub fn get_or_load_animation(&self, src: &str) -> Result<Arc<Mutex<Animation>>, String> {
        let src = src.trim();
        {
            let cache = self
                .animations
                .lock()
                .map_err(|e| format!("Lottie cache lock poisoned: {e}"))?;
            if let Some(anim) = cache.get(src) {
                return Ok(Arc::clone(anim));
            }
        }

        // Fetch/parse outside the cache lock so a slow disk/HTTP load
        // does not stall every other worker.
        let inline = src.trim_start_matches('\u{feff}').trim_start();
        let json_str = if data_uri::is_data_uri(src) {
            data_uri::decode_string(src)
                .map_err(|e| format!("Failed to decode Lottie data URI: {}", e))?
        } else if inline.starts_with('{') {
            inline.to_string()
        } else if src.starts_with("http://") || src.starts_with("https://") {
            let client = reqwest::blocking::Client::builder()
                .user_agent("J2V-Engine/1.0 (https://thintake.in)")
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .map_err(|e| format!("Failed to create HTTP client: {}", e))?;
            let resp = client
                .get(src)
                .send()
                .map_err(|e| format!("Failed to fetch Lottie from '{src}': {e}"))?
                .error_for_status()
                .map_err(|e| format!("HTTP error fetching Lottie from '{src}': {e}"))?;
            resp.text()
                .map_err(|e| format!("Failed to read Lottie response body from '{src}': {e}"))?
        } else {
            let resolved_path = if Path::new(src).is_absolute() {
                PathBuf::from(src)
            } else if let Some(ref base) = self.base_dir {
                base.join(src)
            } else {
                PathBuf::from(src)
            };
            fs::read_to_string(&resolved_path).map_err(|e| {
                format!("Failed to read Lottie file '{}': {e}", resolved_path.display())
            })?
        };

        let anim = Animation::from_str(&json_str).ok_or_else(|| {
            if data_uri::is_data_uri(src) {
                "Failed to parse Lottie JSON from data URI".to_string()
            } else if inline.starts_with('{') {
                "Failed to parse inline Lottie JSON".to_string()
            } else {
                format!("Failed to parse Lottie JSON from '{src}'")
            }
        })?;

        let arc_anim = Arc::new(Mutex::new(anim));
        let mut cache = self
            .animations
            .lock()
            .map_err(|e| format!("Lottie cache lock poisoned: {e}"))?;
        // Another worker may have won the race while we were fetching.
        Ok(cache.entry(src.to_string()).or_insert(arc_anim).clone())
    }
}

pub fn render_lottie_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    content: Option<&str>,
    style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    lottie_cache: &LottieCache,
) {
    let src = attrs
        .get("src")
        .and_then(|v| v.as_str())
        .or(content);

    let speed = attrs
        .get("speed")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);

    let loop_anim = attrs
        .get("loop")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let fit = style
        .and_then(|s| s.object_fit)
        .unwrap_or(ObjectFit::Contain);

    let mut rendered = false;

    if let Some(src_str) = src {
        match lottie_cache.get_or_load_animation(src_str) {
            Ok(anim_mutex) => {
                // Hold the per-animation lock across metadata reads,
                // seek, and render so parallel workers cannot interleave.
                let anim = anim_mutex
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let in_point = anim.in_point() as f64;
                let out_point = anim.out_point() as f64;
                let fps = (anim.fps() as f64).max(1.0);
                let total_frames = (out_point - in_point).max(1.0);
                let duration = total_frames / fps;

                let frame = if loop_anim && duration > 0.0 {
                    let elapsed = (active_state.local_time.max(0.0) * speed.abs()) % duration;
                    in_point + elapsed * fps
                } else if duration > 0.0 {
                    let elapsed = active_state.local_time.max(0.0) * speed.abs();
                    (in_point + elapsed * fps).min(out_point - 0.001)
                } else {
                    in_point
                };

                anim.seek_frame(frame);

                let size = anim.size();
                let (dst_rect, need_clip) =
                    compute_object_fit_rect(size.width, size.height, rect, fit);

                if need_clip {
                    canvas.save();
                    canvas.clip_rect(rect, skia_safe::ClipOp::Intersect, true);
                }

                anim.render(canvas, Some(dst_rect));

                if need_clip {
                    canvas.restore();
                }

                rendered = true;
            }
            Err(e) => {
                let label = if data_uri::is_data_uri(src_str) {
                    "<data URI>"
                } else {
                    src_str
                };
                eprintln!(
                    "[LOTTIE ERROR] Failed to load Lottie from '{}': {}",
                    label, e
                );
            }
        }
    }

    if !rendered {
        let rrect = skia_safe::RRect::new_rect_xy(rect, 16.0, 16.0);
        let mut bg_paint = Paint::default();
        bg_paint.set_style(PaintStyle::Fill);
        bg_paint.set_color4f(Color4f::new(0.08, 0.12, 0.22, 0.8), None);
        bg_paint.set_anti_alias(true);
        canvas.draw_rrect(rrect, &bg_paint);

        let cx = rect.left() + rect.width() / 2.0;
        let cy = rect.top() + rect.height() / 2.0;

        let mut dot_paint = Paint::default();
        dot_paint.set_style(PaintStyle::Fill);
        dot_paint.set_color4f(Color4f::new(0.24, 0.76, 0.98, 0.9), None);
        dot_paint.set_anti_alias(true);
        canvas.draw_circle(Point::new(cx, cy), 28.0, &dot_paint);

        let mut tri_builder = PathBuilder::new();
        tri_builder.move_to(Point::new(cx - 8.0, cy - 10.0));
        tri_builder.line_to(Point::new(cx - 8.0, cy + 10.0));
        tri_builder.line_to(Point::new(cx + 12.0, cy));
        tri_builder.close();
        let tri = tri_builder.detach();

        let mut white_p = Paint::default();
        white_p.set_style(PaintStyle::Fill);
        white_p.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
        white_p.set_anti_alias(true);
        canvas.draw_path(&tri, &white_p);
    }
}

fn compute_object_fit_rect(src_w: f32, src_h: f32, bounds: Rect, fit: ObjectFit) -> (Rect, bool) {
    if src_w <= 0.0 || src_h <= 0.0 {
        return (bounds, false);
    }
    let bw = bounds.width();
    let bh = bounds.height();
    let (target_w, target_h, need_clip) = match fit {
        ObjectFit::Fill => (bw, bh, false),
        ObjectFit::Contain => {
            let s = (bw / src_w).min(bh / src_h);
            (src_w * s, src_h * s, false)
        }
        ObjectFit::Cover => {
            let s = (bw / src_w).max(bh / src_h);
            (src_w * s, src_h * s, true)
        }
        ObjectFit::None => (src_w, src_h, true),
        ObjectFit::ScaleDown => {
            let s = (bw / src_w).min(bh / src_h).min(1.0);
            (src_w * s, src_h * s, false)
        }
    };
    let x = bounds.left() + (bw - target_w) / 2.0;
    let y = bounds.top() + (bh - target_h) / 2.0;
    (Rect::from_xywh(x, y, target_w, target_h), need_clip)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_lottie() -> &'static str {
        r##"{
            "v":"5.5.7","fr":30,"ip":0,"op":30,"w":100,"h":100,"nm":"test","ddd":0,"assets":[],
            "layers":[{
                "ddd":0,"ind":1,"ty":4,"nm":"shape","sr":1,
                "ks":{
                    "o":{"a":0,"k":100},"r":{"a":0,"k":0},"p":{"a":0,"k":[50,50,0]},
                    "a":{"a":0,"k":[0,0,0]},"s":{"a":0,"k":[100,100,100]}
                },
                "ao":0,
                "shapes":[{"ty":"gr","it":[
                    {"ty":"rc","d":1,"s":{"a":0,"k":[50,50]},"p":{"a":0,"k":[0,0]},"r":{"a":0,"k":0}},
                    {"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100},"r":1}
                ],"nm":"rect"}],
                "ip":0,"op":30,"st":0,"bm":0
            }]
        }"##
    }

    fn percent_encode(bytes: &[u8]) -> String {
        let mut out = String::new();
        for byte in bytes {
            out.push_str(&format!("%{:02X}", byte));
        }
        out
    }

    #[test]
    fn test_lottie_data_uri_sources() {
        use base64::Engine;

        let cache = LottieCache::new();
        let json = minimal_lottie();

        let b64 = base64::engine::general_purpose::STANDARD.encode(json);
        let anim = cache
            .get_or_load_animation(&format!("data:application/json;base64,{}", b64))
            .expect("base64 Lottie");
        {
            let anim = anim.lock().unwrap();
            assert!(anim.out_point() > anim.in_point());
        }

        let encoded = percent_encode(json.as_bytes());
        let anim = cache
            .get_or_load_animation(&format!("data:application/lottie+json,{}", encoded))
            .expect("percent-encoded Lottie");
        {
            let anim = anim.lock().unwrap();
            assert!(anim.out_point() > anim.in_point());
        }

        assert!(cache
            .get_or_load_animation("data:application/json;base64,%%%%")
            .is_err());
    }
}
