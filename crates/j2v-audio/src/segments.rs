use j2v_timeline::{parse_time_value, ResolvedNode, TimeValue};
use j2v_types::{Project, SfxSpec};

/// Resolved sidechain-ducking behavior for one segment: while any narrator
/// segment is active, the segment gain eases toward `depth` (target
/// multiplier) with an `attack`-second fade-down and a `release`-second
/// fade-up (one-pole smoothing, so no clicks at the boundaries).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuckConfig {
    /// Target gain multiplier while voice is active (0.2 = duck to 20%).
    pub depth: f32,
    /// Fade-down time in seconds.
    pub attack: f32,
    /// Fade-up time in seconds.
    pub release: f32,
}

impl Default for DuckConfig {
    fn default() -> Self {
        Self { depth: 0.2, attack: 0.4, release: 0.9 }
    }
}

impl DuckConfig {
    /// Resolve explicit parts into a config with defaults + clamping.
    pub fn from_parts(depth: Option<f32>, attack: Option<f32>, release: Option<f32>) -> DuckConfig {
        let d = DuckConfig::default();
        DuckConfig {
            depth: depth.unwrap_or(d.depth).clamp(0.0, 1.0),
            attack: attack.unwrap_or(d.attack).clamp(0.02, 5.0),
            release: release.unwrap_or(d.release).clamp(0.02, 5.0),
        }
    }

    /// Resolve user JSON (`true` = defaults, map = overrides) into a config.
    /// `false`/missing/unparseable = `None` (no ducking).
    pub fn parse(value: Option<&serde_json::Value>) -> Option<DuckConfig> {
        match value {
            None => None,
            Some(serde_json::Value::Bool(true)) => Some(DuckConfig::default()),
            Some(serde_json::Value::Bool(false)) => None,
            Some(serde_json::Value::Object(map)) => {
                let num = |k: &str| map.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
                // Bare `{}` opts into defaults; explicit depth 0 mutes under voice.
                Some(DuckConfig::from_parts(num("depth"), num("attack"), num("release")))
            }
            _ => None,
        }
    }

    /// Resolve a typed track setting (`None` = no ducking).
    pub fn from_setting(setting: Option<&j2v_types::DuckingSetting>) -> Option<DuckConfig> {
        setting.map(|s| DuckConfig::from_parts(s.depth, s.attack, s.release))
    }
}

/// One playable audio occurrence on the global timeline.
/// Mirrors the JS `AudioSegment` built in `packages/core/src/encoder/encoder.ts`
/// (segment splitting on >0.5s playback jumps), but computed analytically from
/// the resolved DAG instead of a per-frame DOM walk.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioSegment {
    /// Asset key (`attrs.src` / track `src`). Empty when this is a
    /// procedural [`SfxSpec`] segment.
    pub src: String,
    /// Procedural sound effect (authored via `attrs.sfx`). When `Some`, the
    /// mixer synthesizes the clip instead of decoding `src`.
    pub sfx: Option<SfxSpec>,
    /// Global start in seconds (scene start + node start, or track start).
    pub global_start: f64,
    /// Global end in seconds.
    pub global_end: f64,
    /// Read position into the source at `global_start` (the `offset` attr).
    pub source_start: f64,
    /// Linear gain 0..1 (0 when muted).
    pub volume: f32,
    /// Stereo position -1 (left) .. 1 (right).
    pub pan: f32,
    /// Repeat the source to fill `[global_start, global_end)`.
    pub loop_: bool,
    /// Source seconds advanced per timeline second (JS `playbackRate`).
    pub playback_rate: f64,
    /// Duck under narration while any narrator segment is active.
    pub duck: Option<DuckConfig>,
    /// Narrator segments are the ducking key sources.
    pub is_voice: bool,
}

impl AudioSegment {
    pub fn duration(&self) -> f64 {
        (self.global_end - self.global_start).max(0.0)
    }
}

fn attr_f64(attrs: &std::collections::HashMap<String, serde_json::Value>, key: &str, default: f64) -> f64 {
    attrs.get(key).and_then(|v| v.as_f64()).unwrap_or(default)
}

fn attr_bool(attrs: &std::collections::HashMap<String, serde_json::Value>, key: &str, default: bool) -> bool {
    attrs.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

/// `offset` accepts a bare number (seconds) or an absolute TimeValue string
/// (`"1.5s"`, `"90f"`), matching JS `parseOffsetSeconds`.
pub fn parse_offset(value: Option<&serde_json::Value>, fps: u32) -> f64 {
    match value {
        None => 0.0,
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0).max(0.0),
        Some(serde_json::Value::String(s)) => match parse_time_value(s) {
            Ok(TimeValue::Absolute { value, unit }) => unit.to_seconds(value, fps).max(0.0),
            // Relative refs are meaningless for offsets; JS keeps only the offset part.
            Ok(TimeValue::Relative { offset, offset_unit, .. }) => {
                offset_unit.to_seconds(offset, fps).max(0.0)
            }
            Err(_) => s.parse::<f64>().unwrap_or(0.0).max(0.0),
        },
        _ => 0.0,
    }
}

fn node_segment(
    node: &j2v_types::Node,
    resolved_start: f64,
    resolved_end: f64,
    scene_start: f64,
    fps: u32,
    is_voice: bool,
    index: &std::collections::HashMap<&str, (&ResolvedNode, f64)>,
) -> Option<AudioSegment> {
    // `playing: false` and `muted: true` both contribute silence: skip the
    // segment entirely (identical mix output, cheaper).
    if !attr_bool(&node.attrs, "playing", true) {
        return None;
    }
    if attr_bool(&node.attrs, "muted", false) {
        return None;
    }
    // File source wins when both `src` and `sfx` are present (validation
    // warns); otherwise fall through to the procedural path.
    if let Some(src) = node.attrs.get("src").and_then(|v| v.as_str()) {
        if !src.trim().is_empty() {
            let global_start = scene_start + resolved_start;
            let global_end = scene_start + resolved_end;
            if global_end <= global_start {
                return None;
            }
            return Some(AudioSegment {
                src: src.to_string(),
                sfx: None,
                global_start,
                global_end,
                source_start: parse_offset(node.attrs.get("offset"), fps),
                volume: attr_f64(&node.attrs, "volume", 1.0).clamp(0.0, 1.0) as f32,
                pan: attr_f64(&node.attrs, "pan", 0.0).clamp(-1.0, 1.0) as f32,
                loop_: attr_bool(&node.attrs, "loop", false),
                playback_rate: attr_f64(&node.attrs, "playbackRate", 1.0).clamp(0.1, 10.0),
                duck: DuckConfig::parse(node.attrs.get("ducking")),
                is_voice,
            });
        }
    }
    // Procedural path: `attrs.sfx`. Malformed specs are skipped here (the
    // validator reports them); only renderable specs reach the mixer.
    let mut spec = SfxSpec::parse_attrs(&node.attrs).ok()??;
    let global_start = scene_start + resolved_start;
    // Scheduled `typing`: resolve `syncTo` against the scene/overlay index.
    if spec.name == "typing" {
        if let Some(target_id) = spec.sync_to.clone() {
            if let Some((target, target_scene_start)) = index.get(target_id.as_str()).copied() {
                if let Some(times) = scheduled_typing_times(
                    target,
                    target_scene_start,
                    &spec,
                    global_start,
                ) {
                    if !times.is_empty() {
                        spec.tick_times = Some(times);
                    }
                }
            }
        }
    }
    let global_end = if node.duration.is_some() || node.end.is_some() {
        scene_start + resolved_end
    } else {
        // No explicit window: the clip's own length is the segment.
        global_start + spec.default_len() as f64
    };
    if global_end <= global_start {
        return None;
    }
    Some(AudioSegment {
        src: String::new(),
        sfx: Some(spec),
        global_start,
        global_end,
        source_start: parse_offset(node.attrs.get("offset"), fps),
        volume: attr_f64(&node.attrs, "volume", 1.0).clamp(0.0, 1.0) as f32,
        pan: attr_f64(&node.attrs, "pan", 0.0).clamp(-1.0, 1.0) as f32,
        loop_: attr_bool(&node.attrs, "loop", false),
        playback_rate: attr_f64(&node.attrs, "playbackRate", 1.0).clamp(0.1, 10.0),
        duck: DuckConfig::parse(node.attrs.get("ducking")),
        is_voice,
    })
}

/// Tick schedule for `typing` + `syncTo`, clip-relative seconds.
/// `None` = fall back to the `cps` metronome.
fn scheduled_typing_times(
    target: &ResolvedNode,
    target_scene_start: f64,
    spec: &SfxSpec,
    sfx_global_start: f64,
) -> Option<Vec<f32>> {
    const TEXT_TAGS: &[&str] = &[
        "h1", "h2", "h3", "h4", "h5", "h6", "p", "span", "text", "strong", "em",
    ];
    if target.tag == "rich-code" {
        let reveal = crate::sfx::schedule::rich_code_reveal_times(&target.node.attrs)?;
        let target_global = target_scene_start + target.resolved_start;
        let times: Vec<f32> = reveal
            .into_iter()
            .map(|t| (target_global + t - sfx_global_start) as f32)
            .filter(|t| *t >= 0.0)
            .collect();
        return Some(times);
    }
    if TEXT_TAGS.contains(&target.tag.as_str()) {
        if let Some(content) = target.node.content.as_deref() {
            if content.trim().is_empty() {
                return None;
            }
            // Linear schedule over the playback window (mirrors the text
            // typewriter's `chars.len() * progress` reveal).
            let window = spec
                .duration
                .unwrap_or(spec.default_len())
                .clamp(0.05, 5.0) as f64;
            return Some(
                crate::sfx::schedule::linear_reveal_times(content, window)
                    .into_iter()
                    .map(|t| t as f32)
                    .collect(),
            );
        }
    }
    None
}

fn index_nodes<'a>(
    nodes: &'a [ResolvedNode],
    scene_start: f64,
    map: &mut std::collections::HashMap<&'a str, (&'a ResolvedNode, f64)>,
) {
    for n in nodes {
        if let Some(id) = n.node.id.as_deref() {
            if !id.is_empty() {
                map.entry(id).or_insert((n, scene_start));
            }
        }
        index_nodes(&n.children, scene_start, map);
    }
}

fn walk_nodes(
    nodes: &[ResolvedNode],
    scene_start: f64,
    fps: u32,
    index: &std::collections::HashMap<&str, (&ResolvedNode, f64)>,
    out: &mut Vec<AudioSegment>,
) {
    for n in nodes {
        if n.tag == "audio" || n.tag == "video" || n.tag == "narrator" {
            if let Some(seg) =
                node_segment(&n.node, n.resolved_start, n.resolved_end, scene_start, fps, n.tag == "narrator", index)
            {
                out.push(seg);
            }
        }
        if !n.children.is_empty() {
            walk_nodes(&n.children, scene_start, fps, index, out);
        }
    }
}

/// Collect every audible segment: project-level `audio[]` tracks plus all
/// `audio` nodes and `video` nodes' audio streams (video segments whose file
/// has no audio track are skipped silently by the mixer).
pub fn collect_audio_segments(
    project: &Project,
    resolved: &j2v_timeline::ResolvedProject,
) -> Vec<AudioSegment> {
    let fps = resolved.fps;
    let mut out = Vec::new();

    // Index every node by id (scenes + overlays) for `syncTo` resolution.
    let mut index: std::collections::HashMap<&str, (&ResolvedNode, f64)> =
        std::collections::HashMap::new();
    for scene in &resolved.scenes {
        index_nodes(&scene.nodes, scene.start_time, &mut index);
    }
    index_nodes(&resolved.overlays, 0.0, &mut index);

    for scene in &resolved.scenes {
        walk_nodes(&scene.nodes, scene.start_time, fps, &index, &mut out);
    }
    walk_nodes(&resolved.overlays, 0.0, fps, &index, &mut out);

    if let Some(tracks) = &project.audio {
        for t in tracks.iter() {
            if t.src.trim().is_empty() || t.muted {
                continue;
            }
            let start = match &t.start {
                None => 0.0,
                Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0).max(0.0),
                Some(serde_json::Value::String(s)) => match parse_time_value(s) {
                    Ok(TimeValue::Absolute { value, unit }) => unit.to_seconds(value, fps).max(0.0),
                    Ok(TimeValue::Relative { offset, offset_unit, .. }) => {
                        offset_unit.to_seconds(offset, fps).max(0.0)
                    }
                    Err(_) => 0.0,
                },
                _ => 0.0,
            };
            let mut end = resolved.total_duration;
            if let Some(d) = &t.duration {
                let dur = match d {
                    serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
                    serde_json::Value::String(s) => match parse_time_value(s) {
                        Ok(TimeValue::Absolute { value, unit }) => unit.to_seconds(value, fps),
                        _ => 0.0,
                    },
                    _ => 0.0,
                };
                if dur > 0.0 {
                    end = start + dur;
                }
            }
            if end <= start {
                continue;
            }
            out.push(AudioSegment {
                src: t.src.clone(),
                sfx: None,
                global_start: start,
                global_end: end.min(resolved.total_duration),
                source_start: t.offset.max(0.0),
                volume: t.effective_volume(),
                pan: t.effective_pan(),
                loop_: t.loop_,
                playback_rate: 1.0,
                duck: DuckConfig::from_setting(t.ducking.as_ref()),
                is_voice: false,
            });
        }
    }

    out.sort_by(|a, b| {
        a.global_start
            .partial_cmp(&b.global_start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::{Node, ProjectMeta, Scene};
    use std::collections::HashMap;

    fn node(tag: &str, attrs: &[(&str, serde_json::Value)]) -> Node {
        Node {
            tag: tag.to_string(),
            id: None,
            role: None,
            surface: None,
            morph_id: None,
            start: None,
            duration: None,
            end: None,
            trigger_by: None,
            content: None,
            attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
            style: None,
            animation_in: None,
            animation_out: None,
            animations: vec![],
            children: vec![],
            slot: None,
            on_frame: None,
            frame_exprs: Default::default(),
            script: None,
            baked_frames: None,
            words: Default::default(),
            allow_overflow: None,
            raw: None,
            unprocessed: None,
        }
    }

    fn project_with(nodes: Vec<Node>, audio: Option<j2v_types::AudioTracks>) -> (Project, j2v_timeline::ResolvedProject) {
        let project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta { fps: 30, ..Default::default() },
            variables: HashMap::new(),
            fonts: vec![],
            audio,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: Some("10s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes,
            }],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
        };
        let resolved = j2v_timeline::resolve_project(&project).unwrap();
        (project, resolved)
    }

    #[test]
    fn test_audio_node_defaults() {
        let (p, r) = project_with(
            vec![node("audio", &[("src", serde_json::json!("a.wav"))])],
            None,
        );
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        let s = &segs[0];
        assert_eq!(s.src, "a.wav");
        assert_eq!(s.global_start, 0.0);
        assert_eq!(s.volume, 1.0);
        assert_eq!(s.pan, 0.0);
        assert!(!s.loop_);
        assert_eq!(s.playback_rate, 1.0);
        assert_eq!(s.source_start, 0.0);
    }

    #[test]
    fn test_start_offsets_global_start() {
        let mut n = node("audio", &[("src", serde_json::json!("a.wav"))]);
        n.start = Some("2s".to_string());
        n.duration = Some("3s".to_string());
        let (p, r) = project_with(vec![n], None);
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].global_start, 2.0);
        assert_eq!(segs[0].global_end, 5.0);
        assert_eq!(segs[0].duration(), 3.0);
    }

    #[test]
    fn test_duration_caps_playback_window() {
        let mut n = node("audio", &[("src", serde_json::json!("a.wav"))]);
        n.duration = Some("1.5s".to_string());
        let (p, r) = project_with(vec![n], None);
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs[0].duration(), 1.5);
    }

    #[test]
    fn test_volume_clamped() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("volume", serde_json::json!(0.4)),
            ])],
            None,
        );
        assert_eq!(collect_audio_segments(&p, &r)[0].volume, 0.4);

        let (p2, r2) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("volume", serde_json::json!(7.0)),
            ])],
            None,
        );
        assert_eq!(collect_audio_segments(&p2, &r2)[0].volume, 1.0);
    }

    #[test]
    fn test_loop_flag_collected() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("loop", serde_json::json!(true)),
            ])],
            None,
        );
        assert!(collect_audio_segments(&p, &r)[0].loop_);
    }

    #[test]
    fn test_offset_number_and_time_string() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("offset", serde_json::json!(2.5)),
            ])],
            None,
        );
        assert_eq!(collect_audio_segments(&p, &r)[0].source_start, 2.5);

        let (p2, r2) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("offset", serde_json::json!("90f")),
            ])],
            None,
        );
        assert_eq!(collect_audio_segments(&p2, &r2)[0].source_start, 3.0);
    }

    #[test]
    fn test_pan_clamped() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("pan", serde_json::json!(-0.75)),
            ])],
            None,
        );
        assert_eq!(collect_audio_segments(&p, &r)[0].pan, -0.75);

        let (p2, r2) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("pan", serde_json::json!(5.0)),
            ])],
            None,
        );
        assert_eq!(collect_audio_segments(&p2, &r2)[0].pan, 1.0);
    }

    #[test]
    fn test_muted_produces_no_segment() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("muted", serde_json::json!(true)),
            ])],
            None,
        );
        assert!(collect_audio_segments(&p, &r).is_empty());
    }

    #[test]
    fn test_playing_false_produces_no_segment() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("playing", serde_json::json!(false)),
            ])],
            None,
        );
        assert!(collect_audio_segments(&p, &r).is_empty());
    }

    #[test]
    fn test_missing_src_produces_no_segment() {
        let (p, r) = project_with(vec![node("audio", &[])], None);
        assert!(collect_audio_segments(&p, &r).is_empty());
    }

    #[test]
    fn test_video_node_contributes_audio_segment() {
        let (p, r) = project_with(
            vec![node("video", &[
                ("src", serde_json::json!("clip.mp4")),
                ("volume", serde_json::json!(0.8)),
            ])],
            None,
        );
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].src, "clip.mp4");
        assert_eq!(segs[0].volume, 0.8);
    }

    #[test]
    fn test_project_track_start_duration_volume_loop_offset_pan_muted() {
        use j2v_types::{AudioTracks, ProjectAudioTrack};
        let track = ProjectAudioTrack {
            id: Some("bgm".to_string()),
            src: "music.wav".to_string(),
            start: Some(serde_json::json!(1.0)),
            duration: Some(serde_json::json!(4.0)),
            volume: 0.5,
            loop_: true,
            offset: 2.0,
            pan: 0.5,
            muted: false,
            ducking: None,
        };
        let (p, r) = project_with(vec![], Some(AudioTracks::Single(track)));
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        let s = &segs[0];
        assert_eq!(s.global_start, 1.0);
        assert_eq!(s.global_end, 5.0);
        assert_eq!(s.volume, 0.5);
        assert!(s.loop_);
        assert_eq!(s.source_start, 2.0);
        assert_eq!(s.pan, 0.5);
    }

    #[test]
    fn test_project_track_muted_skipped() {
        use j2v_types::{AudioTracks, ProjectAudioTrack};
        let track = ProjectAudioTrack {
            id: None,
            src: "music.wav".to_string(),
            start: None,
            duration: None,
            volume: 1.0,
            loop_: false,
            offset: 0.0,
            pan: 0.0,
            muted: true,
            ducking: None,
        };
        let (p, r) = project_with(vec![], Some(AudioTracks::Single(track)));
        assert!(collect_audio_segments(&p, &r).is_empty());
    }

    #[test]
    fn test_segments_sorted_by_start() {
        let mut late = node("audio", &[("src", serde_json::json!("b.wav"))]);
        late.start = Some("5s".to_string());
        late.duration = Some("1s".to_string());
        let mut early = node("audio", &[("src", serde_json::json!("a.wav"))]);
        early.start = Some("1s".to_string());
        early.duration = Some("1s".to_string());
        let (p, r) = project_with(vec![late, early], None);
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].src, "a.wav");
        assert_eq!(segs[1].src, "b.wav");
    }

    #[test]
    fn test_narrator_node_contributes_audio_segment() {
        let mut narrator = node("narrator", &[("src", serde_json::json!("speech.wav")), ("volume", serde_json::json!(0.8))]);
        narrator.start = Some("2s".to_string());
        narrator.duration = Some("3.5s".to_string());
        let (p, r) = project_with(vec![narrator], None);
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].src, "speech.wav");
        assert_eq!(segs[0].global_start, 2.0);
        assert_eq!(segs[0].global_end, 5.5);
        assert_eq!(segs[0].volume, 0.8);
    }

    #[test]
    fn test_narrator_marks_voice_source() {
        let (p, r) = project_with(
            vec![node("narrator", &[("src", serde_json::json!("speech.wav"))])],
            None,
        );
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        assert!(segs[0].is_voice);
        assert_eq!(segs[0].duck, None);

        let (p2, r2) = project_with(
            vec![node("audio", &[("src", serde_json::json!("music.wav"))])],
            None,
        );
        let segs2 = collect_audio_segments(&p2, &r2);
        assert!(!segs2[0].is_voice);
    }

    #[test]
    fn test_audio_node_ducking_attr_parsed() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("music.wav")),
                ("ducking", serde_json::json!(true)),
            ])],
            None,
        );
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs[0].duck, Some(DuckConfig::default()));

        let (p2, r2) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("music.wav")),
                ("ducking", serde_json::json!({"depth": 0.3, "attack": 0.2})),
            ])],
            None,
        );
        let d = collect_audio_segments(&p2, &r2)[0].duck.unwrap();
        assert_eq!(d.depth, 0.3);
        assert_eq!(d.attack, 0.2);
        assert_eq!(d.release, DuckConfig::default().release);

        let (p3, r3) = project_with(
            vec![node("audio", &[("src", serde_json::json!("music.wav"))])],
            None,
        );
        assert_eq!(collect_audio_segments(&p3, &r3)[0].duck, None);
    }

    #[test]
    fn test_sfx_node_collected_with_default_duration() {
        let (p, r) = project_with(
            vec![node("audio", &[("sfx", serde_json::json!("click"))])],
            None,
        );
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        let s = &segs[0];
        assert_eq!(s.src, "");
        let spec = s.sfx.as_ref().expect("sfx segment");
        assert_eq!(spec.name, "click");
        assert!((s.duration() - 0.06).abs() < 1e-6, "{}", s.duration());
        assert_eq!(s.volume, 1.0);
    }

    #[test]
    fn test_sfx_explicit_node_duration_wins() {
        let mut n = node("audio", &[("sfx", serde_json::json!("typing"))]);
        n.start = Some("1s".to_string());
        n.duration = Some("2s".to_string());
        let (p, r) = project_with(vec![n], None);
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].global_start, 1.0);
        assert_eq!(segs[0].duration(), 2.0);
    }

    #[test]
    fn test_src_wins_over_sfx() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("src", serde_json::json!("a.wav")),
                ("sfx", serde_json::json!("click")),
            ])],
            None,
        );
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].src, "a.wav");
        assert!(segs[0].sfx.is_none());
    }

    #[test]
    fn test_unknown_sfx_name_produces_no_segment() {
        let (p, r) = project_with(
            vec![node("audio", &[("sfx", serde_json::json!("whosh"))])],
            None,
        );
        assert!(collect_audio_segments(&p, &r).is_empty());
    }

    #[test]
    fn test_sfx_muted_or_not_playing_skipped() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("sfx", serde_json::json!("click")),
                ("muted", serde_json::json!(true)),
            ])],
            None,
        );
        assert!(collect_audio_segments(&p, &r).is_empty());
        let (p2, r2) = project_with(
            vec![node("audio", &[
                ("sfx", serde_json::json!("click")),
                ("playing", serde_json::json!(false)),
            ])],
            None,
        );
        assert!(collect_audio_segments(&p2, &r2).is_empty());
    }

    #[test]
    fn test_sfx_volume_pan_loop_attrs_flow_through() {
        let (p, r) = project_with(
            vec![node("audio", &[
                ("sfx", serde_json::json!("whoosh")),
                ("volume", serde_json::json!(0.4)),
                ("pan", serde_json::json!(-0.5)),
                ("loop", serde_json::json!(true)),
            ])],
            None,
        );
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].volume, 0.4);
        assert_eq!(segs[0].pan, -0.5);
        assert!(segs[0].loop_);
    }

    fn typing_target() -> Node {
        let mut n = node("rich-code", &[
            ("code", serde_json::json!("ab cd")),
            ("typing", serde_json::json!(true)),
            ("typingSpeed", serde_json::json!(30.0)),
        ]);
        n.id = Some("code-1".to_string());
        n.start = Some("1s".to_string());
        n.duration = Some("5s".to_string());
        n
    }

    #[test]
    fn test_typing_sync_to_rich_code_schedules_ticks() {
        let mut sfx = node("audio", &[
            ("sfx", serde_json::json!("typing")),
            ("syncTo", serde_json::json!("code-1")),
        ]);
        sfx.start = Some("1s".to_string());
        let (p, r) = project_with(vec![typing_target(), sfx], None);
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        let spec = segs[0].sfx.as_ref().expect("sfx segment");
        let times = spec.tick_times.as_ref().expect("scheduled ticks");
        // "ab cd" has 4 non-space chars.
        assert_eq!(times.len(), 4, "{times:?}");
        assert!(times.windows(2).all(|w| w[1] > w[0]));
        // Segment starts with the target: first tick near t=0 of the clip,
        // last tick near the reveal end; duration derives from the tail.
        assert!(times[0] < 0.1, "{times:?}");
        assert!((segs[0].duration() - (times[times.len() - 1] as f64 + 0.1)).abs() < 1e-6);
    }

    #[test]
    fn test_typing_sync_to_missing_target_falls_back_to_metronome() {
        let sfx = node("audio", &[
            ("sfx", serde_json::json!("typing")),
            ("syncTo", serde_json::json!("nope")),
        ]);
        let (p, r) = project_with(vec![sfx], None);
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 1);
        assert!(segs[0].sfx.as_ref().unwrap().tick_times.is_none());
    }

    #[test]
    fn test_typing_sync_to_non_typing_target_falls_back() {
        let mut target = typing_target();
        target.attrs.insert("typing".to_string(), serde_json::json!(false));
        let sfx = node("audio", &[
            ("sfx", serde_json::json!("typing")),
            ("syncTo", serde_json::json!("code-1")),
        ]);
        let (p, r) = project_with(vec![target, sfx], None);
        let segs = collect_audio_segments(&p, &r);
        assert!(segs[0].sfx.as_ref().unwrap().tick_times.is_none());
    }

    #[test]
    fn test_typing_explicit_duration_overrides_scheduled_tail() {
        let mut sfx = node("audio", &[
            ("sfx", serde_json::json!("typing")),
            ("syncTo", serde_json::json!("code-1")),
        ]);
        sfx.start = Some("1s".to_string());
        sfx.duration = Some("3s".to_string());
        let (p, r) = project_with(vec![typing_target(), sfx], None);
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs[0].duration(), 3.0);
        assert!(segs[0].sfx.as_ref().unwrap().tick_times.is_some());
    }

    fn animated_card() -> Node {
        use j2v_types::{AnimationIn, AnimationOut};
        let mut n = node("div", &[]);
        n.id = Some("card".to_string());
        n.start = Some("1s".to_string());
        n.duration = Some("4s".to_string());
        n.animation_in = Some(AnimationIn {
            preset: "popIn".to_string(),
            duration: "0.6s".to_string(),
            delay: Some("0.2s".to_string()),
            easing: None,
            distance: None,
            speed: None,
            typing: None,
            caret: None,
        });
        n.animation_out = Some(AnimationOut {
            preset: "fadeOut".to_string(),
            duration: "0.5s".to_string(),
            easing: None,
            distance: None,
        });
        n
    }

    #[test]
    fn test_sfx_on_animation_anchors_matches_explicit_offsets() {
        // card: 1..5, in:end = 1.8, out:start = 4.5.
        let mut anchor_in = node("audio", &[("sfx", serde_json::json!("pop"))]);
        anchor_in.start = Some("card@in:end".to_string());
        let mut explicit_in = node("audio", &[("sfx", serde_json::json!("pop"))]);
        explicit_in.start = Some("1.8s".to_string());
        let mut anchor_out = node("audio", &[("sfx", serde_json::json!("click"))]);
        anchor_out.start = Some("card@out:start".to_string());
        let mut explicit_out = node("audio", &[("sfx", serde_json::json!("click"))]);
        explicit_out.start = Some("4.5s".to_string());
        let (p, r) = project_with(
            vec![animated_card(), anchor_in, explicit_in, anchor_out, explicit_out],
            None,
        );
        let segs = collect_audio_segments(&p, &r);
        assert_eq!(segs.len(), 4);
        // pop is 0.06s, click is 0.06s: anchor and explicit segments coincide.
        assert!((segs[0].global_start - 1.8).abs() < 1e-9, "{}", segs[0].global_start);
        assert!((segs[1].global_start - 1.8).abs() < 1e-9, "{}", segs[1].global_start);
        assert!((segs[2].global_start - 4.5).abs() < 1e-9, "{}", segs[2].global_start);
        assert!((segs[3].global_start - 4.5).abs() < 1e-9, "{}", segs[3].global_start);
    }

    #[test]
    fn test_project_track_ducking_setting_flows_through() {
        use j2v_types::{AudioTracks, DuckingSetting, ProjectAudioTrack};
        let track = ProjectAudioTrack {
            id: None,
            src: "music.wav".to_string(),
            start: None,
            duration: None,
            volume: 0.5,
            loop_: true,
            offset: 0.0,
            pan: 0.0,
            muted: false,
            ducking: Some(DuckingSetting { depth: Some(0.35), attack: None, release: None }),
        };
        let (p, r) = project_with(vec![], Some(AudioTracks::Single(track)));
        let segs = collect_audio_segments(&p, &r);
        let d = segs[0].duck.unwrap();
        assert_eq!(d.depth, 0.35);
        assert_eq!(d.attack, DuckConfig::default().attack);
        assert!(!segs[0].is_voice);
    }
}
