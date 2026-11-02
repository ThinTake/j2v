use j2v_timeline::{parse_time_value, ResolvedNode, TimeValue};
use j2v_types::Project;

/// One playable audio occurrence on the global timeline.
/// Mirrors the JS `AudioSegment` built in `packages/core/src/encoder/encoder.ts`
/// (segment splitting on >0.5s playback jumps), but computed analytically from
/// the resolved DAG instead of a per-frame DOM walk.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioSegment {
    /// Asset key (`attrs.src` / track `src`).
    pub src: String,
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
) -> Option<AudioSegment> {
    let src = node.attrs.get("src")?.as_str()?.to_string();
    if src.trim().is_empty() {
        return None;
    }
    // `playing: false` and `muted: true` both contribute silence: skip the
    // segment entirely (identical mix output, cheaper).
    if !attr_bool(&node.attrs, "playing", true) {
        return None;
    }
    if attr_bool(&node.attrs, "muted", false) {
        return None;
    }
    let global_start = scene_start + resolved_start;
    let global_end = scene_start + resolved_end;
    if global_end <= global_start {
        return None;
    }
    Some(AudioSegment {
        src,
        global_start,
        global_end,
        source_start: parse_offset(node.attrs.get("offset"), fps),
        volume: attr_f64(&node.attrs, "volume", 1.0).clamp(0.0, 1.0) as f32,
        pan: attr_f64(&node.attrs, "pan", 0.0).clamp(-1.0, 1.0) as f32,
        loop_: attr_bool(&node.attrs, "loop", false),
        playback_rate: attr_f64(&node.attrs, "playbackRate", 1.0).clamp(0.1, 10.0),
    })
}

fn walk_nodes(
    nodes: &[ResolvedNode],
    scene_start: f64,
    fps: u32,
    out: &mut Vec<AudioSegment>,
) {
    for n in nodes {
        if n.tag == "audio" || n.tag == "video" || n.tag == "narrator" {
            if let Some(seg) = node_segment(&n.node, n.resolved_start, n.resolved_end, scene_start, fps) {
                out.push(seg);
            }
        }
        if !n.children.is_empty() {
            walk_nodes(&n.children, scene_start, fps, out);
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

    for scene in &resolved.scenes {
        walk_nodes(&scene.nodes, scene.start_time, fps, &mut out);
    }
    walk_nodes(&resolved.overlays, 0.0, fps, &mut out);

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
                global_start: start,
                global_end: end.min(resolved.total_duration),
                source_start: t.offset.max(0.0),
                volume: t.effective_volume(),
                pan: t.effective_pan(),
                loop_: t.loop_,
                playback_rate: 1.0,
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
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: Some("10s".to_string()),
                background: None,
                transition: None,
                nodes,
            }],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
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
}
