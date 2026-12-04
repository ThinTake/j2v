use j2v_timeline::{ResolvedNode, ResolvedProject, ResolvedScene};

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTime {
    pub seconds: f64,
    pub frame: u64,
    pub scene_index: Option<usize>,
    pub scene_id: Option<String>,
    pub label: String,
}

/// Parses timecode string: mm:ss, mm:ss.ms, or hh:mm:ss.ms -> seconds.
fn parse_timecode(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() == 2 {
        let mins: f64 = parts[0].parse().ok()?;
        let secs: f64 = parts[1].parse().ok()?;
        Some(mins * 60.0 + secs)
    } else if parts.len() == 3 {
        let hours: f64 = parts[0].parse().ok()?;
        let mins: f64 = parts[1].parse().ok()?;
        let secs: f64 = parts[2].parse().ok()?;
        Some(hours * 3600.0 + mins * 60.0 + secs)
    } else {
        None
    }
}

/// Parses offset string (1.5s, 500ms, 30f, f30, 50%, 01:23.4) into seconds.
pub fn parse_offset_to_seconds(raw: &str, fps: u32, basis: Option<f64>) -> Result<f64, String> {
    let s = raw.trim().to_lowercase();
    if s.is_empty() {
        return Err("Empty time offset".to_string());
    }

    if let Some(pct_str) = s.strip_suffix('%') {
        let basis_val = basis.ok_or_else(|| format!("Percentage offset \"{}\" requires a duration basis", raw))?;
        let pct: f64 = pct_str.trim().parse().map_err(|_| format!("Invalid percentage offset: \"{}\"", raw))?;
        return Ok((pct / 100.0) * basis_val);
    }

    if let Some(ms_str) = s.strip_suffix("ms") {
        let ms: f64 = ms_str.trim().parse().map_err(|_| format!("Invalid millisecond offset: \"{}\"", raw))?;
        return Ok(ms / 1000.0);
    }

    if let Some(f_str) = s.strip_suffix('f') {
        let f: f64 = f_str.trim().parse().map_err(|_| format!("Invalid frame offset: \"{}\"", raw))?;
        return Ok(f / (fps as f64));
    }

    if let Some(f_str) = s.strip_prefix('f') {
        let f: f64 = f_str.trim().parse().map_err(|_| format!("Invalid frame offset: \"{}\"", raw))?;
        return Ok(f / (fps as f64));
    }

    if let Some(tc) = parse_timecode(&s) {
        return Ok(tc);
    }

    let sec_str = s.strip_suffix('s').unwrap_or(&s);
    let sec: f64 = sec_str.trim().parse().map_err(|_| format!("Invalid time offset: \"{}\"", raw))?;
    Ok(sec)
}

/// Finds a scene in resolved project by index or id.
pub fn find_scene<'a>(resolved: &'a ResolvedProject, ref_str: &str) -> Option<(usize, &'a ResolvedScene)> {
    let trimmed = ref_str.trim();
    if let Ok(idx) = trimmed.parse::<usize>() {
        if let Some(sc) = resolved.scenes.get(idx) {
            return Some((idx, sc));
        }
    }

    resolved
        .scenes
        .iter()
        .enumerate()
        .find(|(_, s)| s.id == trimmed)
}

/// Finds an overlay node in resolved project by id (searches root overlays and their children recursively).
pub fn find_overlay<'a>(resolved: &'a ResolvedProject, ref_str: &str) -> Option<&'a ResolvedNode> {
    let trimmed = ref_str.trim();
    for overlay in &resolved.overlays {
        if let Some(found) = find_node_by_id_recursive(overlay, trimmed) {
            return Some(found);
        }
    }
    None
}

fn find_node_by_id_recursive<'a>(node: &'a ResolvedNode, target_id: &str) -> Option<&'a ResolvedNode> {
    if node.id.as_deref() == Some(target_id) {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node_by_id_recursive(child, target_id) {
            return Some(found);
        }
    }
    None
}

fn collect_overlay_ids(node: &ResolvedNode, out: &mut Vec<String>) {
    if let Some(id) = &node.id {
        out.push(id.clone());
    }
    for child in &node.children {
        collect_overlay_ids(child, out);
    }
}

/// Finds any node by id across scenes and overlays, with its global start
/// time (scene start + node start; overlays use 0).
fn find_node_anywhere<'a>(
    resolved: &'a ResolvedProject,
    target_id: &str,
) -> Option<(f64, &'a ResolvedNode)> {
    for scene in &resolved.scenes {
        for node in &scene.nodes {
            if let Some(found) = find_node_by_id_recursive(node, target_id) {
                return Some((scene.start_time, found));
            }
        }
    }
    for overlay in &resolved.overlays {
        if let Some(found) = find_node_by_id_recursive(overlay, target_id) {
            return Some((0.0, found));
        }
    }
    None
}

/// Word-level node anchor for `-t`/`--from`/`--to` selectors:
/// `vo@word:cat#2~end +0.2s`. Resolves against the narrator's injected word
/// table (needs `render` or a warm sidecar for measured timings; otherwise
/// the estimator table applies).
fn resolve_node_word_selector(
    raw: &str,
    target_ref: &str,
    resolved: &ResolvedProject,
) -> Option<Result<ResolvedTime, String>> {
    let lower = raw.to_ascii_lowercase();
    if !lower.contains("@word:") {
        return None;
    }
    let (global_start, node) = find_node_anywhere(resolved, target_ref)?;
    let total = resolved.total_duration;
    let fps = resolved.fps;
    if node.node.words.is_empty() {
        return Some(Err(format!(
            "Node '{}' has no word timings (align the project first: `render` writes the sidecar, or check tts.align mode)",
            target_ref
        )));
    }
    let tv = match j2v_timeline::parse_time_value(raw) {
        Ok(tv) => tv,
        Err(e) => return Some(Err(format!("Invalid word selector \"{}\": {}", raw, e))),
    };
    let (selector, sub, offset, offset_unit) = match tv {
        j2v_timeline::TimeValue::Relative {
            reference_id: _,
            anchor: j2v_timeline::TimeAnchor::Word { selector, sub },
            offset,
            offset_unit,
        } => (selector, sub, offset, offset_unit),
        _ => return None,
    };
    let local = match j2v_timeline::match_word_span(&node.node.words, &selector, &sub) {
        Ok(v) => v,
        Err(reason) => return Some(Err(format!("Invalid word selector \"{}\": {}", raw, reason))),
    };
    let node_start = global_start + node.resolved_start;
    let node_end = global_start + node.resolved_end;
    let sec = (node_start + local + offset_unit.to_seconds(offset, fps))
        .clamp(node_start.min(node_end), node_start.max(node_end))
        .clamp(0.0, total);
    let frame = (sec * (fps as f64)).round() as u64;
    let matched_scene = resolved
        .scenes
        .iter()
        .enumerate()
        .find(|(_, s)| sec >= s.start_time && sec <= (s.start_time + s.duration));
    Some(Ok(ResolvedTime {
        seconds: sec,
        frame,
        scene_index: matched_scene.map(|(i, _)| i),
        scene_id: matched_scene.map(|(_, s)| s.id.clone()),
        label: format!("{:.2}s (f{})", sec, frame),
    }))
}

/// Resolves user-facing time selector to absolute project seconds.
pub fn parse_time_selector(
    selector: &str,
    resolved: &ResolvedProject,
    scene_filter: Option<&str>,
) -> Result<ResolvedTime, String> {
    let fps = resolved.fps;
    let total = resolved.total_duration;
    let raw = selector.trim();
    if raw.is_empty() {
        return Err("Empty time selector".to_string());
    }

    // 1. If explicit --scene filter was given
    if let Some(sc_filter) = scene_filter {
        if let Some((sc_idx, scene)) = find_scene(resolved, sc_filter) {
            let rel_sec = resolve_scene_offset(raw, scene, fps)?;
            let sec = (scene.start_time + rel_sec).clamp(0.0, total);
            let frame = (sec * (fps as f64)).round() as u64;

            return Ok(ResolvedTime {
                seconds: sec,
                frame,
                scene_index: Some(sc_idx),
                scene_id: Some(scene.id.clone()),
                label: format!("{:.2}s (f{})", sec, frame),
            });
        }

        if let Some(overlay) = find_overlay(resolved, sc_filter) {
            let duration = (overlay.resolved_end - overlay.resolved_start).max(0.0);
            let rel_sec = resolve_duration_offset(raw, duration, fps)?;
            let sec = (overlay.resolved_start + rel_sec).clamp(0.0, total);
            let frame = (sec * (fps as f64)).round() as u64;

            let matched_scene = resolved
                .scenes
                .iter()
                .enumerate()
                .find(|(_, s)| sec >= s.start_time && sec <= (s.start_time + s.duration));

            return Ok(ResolvedTime {
                seconds: sec,
                frame,
                scene_index: matched_scene.map(|(i, _)| i),
                scene_id: matched_scene.map(|(_, s)| s.id.clone()),
                label: format!("{:.2}s (f{})", sec, frame),
            });
        }

        let mut known: Vec<String> = resolved.scenes.iter().map(|s| s.id.clone()).collect();
        for ov in &resolved.overlays {
            collect_overlay_ids(ov, &mut known);
        }
        return Err(format!("Scene or overlay \"{}\" not found. Known targets: {:?}", sc_filter, known));
    }

    // 2. Scene- or overlay-relative selector with @: "intro@1.5s", "0@500ms", "scene@start+0.5s", "badge@50%"
    if let Some(at_idx) = raw.rfind('@') {
        let target_ref = raw[..at_idx].trim();
        let offset_expr = raw[at_idx + 1..].trim();

        if target_ref.is_empty() {
            return Err(format!("Invalid selector \"{}\": missing target reference before '@'", selector));
        }

        if let Some((sc_idx, scene)) = find_scene(resolved, target_ref) {
            let rel_sec = resolve_scene_offset(offset_expr, scene, fps)?;
            let sec = (scene.start_time + rel_sec).clamp(0.0, total);
            let frame = (sec * (fps as f64)).round() as u64;

            return Ok(ResolvedTime {
                seconds: sec,
                frame,
                scene_index: Some(sc_idx),
                scene_id: Some(scene.id.clone()),
                label: format!("{:.2}s (f{})", sec, frame),
            });
        }

        if let Some(overlay) = find_overlay(resolved, target_ref) {
            let duration = (overlay.resolved_end - overlay.resolved_start).max(0.0);
            let rel_sec = resolve_duration_offset(offset_expr, duration, fps)?;
            let sec = (overlay.resolved_start + rel_sec).clamp(0.0, total);
            let frame = (sec * (fps as f64)).round() as u64;

            let matched_scene = resolved
                .scenes
                .iter()
                .enumerate()
                .find(|(_, s)| sec >= s.start_time && sec <= (s.start_time + s.duration));

            return Ok(ResolvedTime {
                seconds: sec,
                frame,
                scene_index: matched_scene.map(|(i, _)| i),
                scene_id: matched_scene.map(|(_, s)| s.id.clone()),
                label: format!("{:.2}s (f{})", sec, frame),
            });
        }

        let mut known: Vec<String> = resolved.scenes.iter().map(|s| s.id.clone()).collect();
        for ov in &resolved.overlays {
            collect_overlay_ids(ov, &mut known);
        }
        // Node word anchor (`vo@word:cat#2~end +0.2s`) — resolved against
        // the narrator's word table rather than scene/overlay clocks.
        if let Some(word_result) = resolve_node_word_selector(raw, target_ref, resolved) {
            return word_result;
        }
        return Err(format!("Target \"{}\" not found in project scenes or overlays. Known targets: {:?}", target_ref, known));
    }

    // 3. Absolute project time
    let lower = raw.to_lowercase();
    let sec = if lower == "start" {
        0.0
    } else if lower == "end" {
        total
    } else {
        parse_offset_to_seconds(raw, fps, Some(total))?
    };

    if sec < 0.0 || sec > total {
        return Err(format!(
            "Time selector \"{}\" resolves to {:.2}s, outside project duration [0.00s, {:.2}s]",
            selector, sec, total
        ));
    }

    let frame = (sec * (fps as f64)).round() as u64;

    // Find which scene contains this timestamp
    let matched_scene = resolved
        .scenes
        .iter()
        .enumerate()
        .find(|(_, s)| sec >= s.start_time && sec <= (s.start_time + s.duration));

    Ok(ResolvedTime {
        seconds: sec,
        frame,
        scene_index: matched_scene.map(|(i, _)| i),
        scene_id: matched_scene.map(|(_, s)| s.id.clone()),
        label: format!("{:.2}s (f{})", sec, frame),
    })
}

fn resolve_duration_offset(offset_raw: &str, duration: f64, fps: u32) -> Result<f64, String> {
    let trimmed = offset_raw.trim();
    let lower = trimmed.to_lowercase();

    if lower == "start" {
        return Ok(0.0);
    }
    if lower == "end" {
        return Ok(duration);
    }
    if lower == "center" {
        return Ok(duration * 0.5);
    }

    // Check for edge plus/minus offset: "start + 0.5s", "end - 1s"
    if let Some(rest) = lower.strip_prefix("start") {
        let rest = rest.trim();
        if rest.is_empty() {
            return Ok(0.0);
        }
        if let Some(pos) = rest.strip_prefix('+') {
            return parse_offset_to_seconds(pos.trim(), fps, Some(duration));
        }
        if let Some(neg) = rest.strip_prefix('-') {
            let val = parse_offset_to_seconds(neg.trim(), fps, Some(duration))?;
            return Ok(-val);
        }
    }

    if let Some(rest) = lower.strip_prefix("end") {
        let rest = rest.trim();
        if rest.is_empty() {
            return Ok(duration);
        }
        if let Some(pos) = rest.strip_prefix('+') {
            let delta = parse_offset_to_seconds(pos.trim(), fps, Some(duration))?;
            return Ok(duration + delta);
        }
        if let Some(neg) = rest.strip_prefix('-') {
            let delta = parse_offset_to_seconds(neg.trim(), fps, Some(duration))?;
            return Ok(duration - delta);
        }
    }

    parse_offset_to_seconds(trimmed, fps, Some(duration))
}

fn resolve_scene_offset(offset_raw: &str, scene: &ResolvedScene, fps: u32) -> Result<f64, String> {
    resolve_duration_offset(offset_raw, scene.duration, fps)
}

/// Resolves sample timestamps for contact sheet / filmstrip.
pub fn resolve_strip_times(
    resolved: &ResolvedProject,
    times_opt: Option<&str>,
    every_opt: Option<&str>,
    count_opt: Option<usize>,
    from_opt: Option<&str>,
    to_opt: Option<&str>,
    scene_opt: Option<&str>,
) -> Result<Vec<ResolvedTime>, String> {
    let total = resolved.total_duration;
    if total <= 0.0 {
        return Err("Project has zero duration; cannot sample strip frames".to_string());
    }

    // Determine range [range_start, range_end]
    let (range_start, range_end) = if let Some(sc_filter) = scene_opt {
        if let Some((_, scene)) = find_scene(resolved, sc_filter) {
            (scene.start_time, scene.start_time + scene.duration)
        } else if let Some(overlay) = find_overlay(resolved, sc_filter) {
            (overlay.resolved_start, overlay.resolved_end)
        } else {
            let mut known: Vec<String> = resolved.scenes.iter().map(|s| s.id.clone()).collect();
            for ov in &resolved.overlays {
                collect_overlay_ids(ov, &mut known);
            }
            return Err(format!("Scene or overlay \"{}\" not found. Known targets: {:?}", sc_filter, known));
        }
    } else {
        let s = if let Some(from_sel) = from_opt {
            parse_time_selector(from_sel, resolved, None)?.seconds
        } else {
            0.0
        };

        let e = if let Some(to_sel) = to_opt {
            parse_time_selector(to_sel, resolved, None)?.seconds
        } else {
            total
        };

        (s, e)
    };

    if range_start >= range_end {
        return Err(format!(
            "Invalid strip range: start ({:.2}s) must be before end ({:.2}s)",
            range_start, range_end
        ));
    }

    let mut raw_times = Vec::new();

    if let Some(times_str) = times_opt {
        for t_part in times_str.split(',') {
            let trimmed = t_part.trim();
            if !trimmed.is_empty() {
                let resolved_t = parse_time_selector(trimmed, resolved, scene_opt)?;
                raw_times.push(resolved_t.seconds);
            }
        }
    } else if let Some(every_str) = every_opt {
        let step = parse_offset_to_seconds(every_str, resolved.fps, Some(total))?;
        if step <= 0.0 {
            return Err(format!("--every must be a positive interval, got \"{}\"", every_str));
        }

        let mut t = range_start;
        while t < range_end - 1e-6 {
            if raw_times.len() >= MAX_STRIP_TOTAL_FRAMES {
                return Err(format!(
                    "Strip sampling at interval '{}' exceeds maximum {} frames; increase interval or narrow --from/--to",
                    every_str, MAX_STRIP_TOTAL_FRAMES
                ));
            }
            raw_times.push(t);
            t += step;
        }
        if raw_times.is_empty() || (range_end - raw_times.last().unwrap() > step * 0.5) {
            if raw_times.len() >= MAX_STRIP_TOTAL_FRAMES {
                return Err(format!(
                    "Strip sampling at interval '{}' exceeds maximum {} frames; increase interval or narrow --from/--to",
                    every_str, MAX_STRIP_TOTAL_FRAMES
                ));
            }
            raw_times.push((range_end - 0.001).max(range_start));
        }
    } else {
        let count = count_opt.unwrap_or(8);
        if count == 0 || count > MAX_STRIP_TOTAL_FRAMES {
            return Err(format!(
                "Strip frame count {} out of bounds (must be 1..={})",
                count, MAX_STRIP_TOTAL_FRAMES
            ));
        }
        let span = range_end - range_start;
        for i in 0..count {
            let t = range_start + ((i as f64 + 0.5) / (count as f64)) * span;
            raw_times.push(t.min(range_end - 0.001));
        }
    }

    if raw_times.len() > MAX_STRIP_TOTAL_FRAMES {
        return Err(format!(
            "Requested {} strip frames, exceeding maximum {}",
            raw_times.len(),
            MAX_STRIP_TOTAL_FRAMES
        ));
    }

    // Sort and deduplicate
    raw_times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    raw_times.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

    let mut result = Vec::new();
    for sec in raw_times {
        let frame = (sec * (resolved.fps as f64)).round() as u64;
        let matched_scene = resolved
            .scenes
            .iter()
            .enumerate()
            .find(|(_, s)| sec >= s.start_time && sec <= (s.start_time + s.duration));

        result.push(ResolvedTime {
            seconds: sec,
            frame,
            scene_index: matched_scene.map(|(i, _)| i),
            scene_id: matched_scene.map(|(_, s)| s.id.clone()),
            label: format!("{:.2}s (f{})", sec, frame),
        });
    }

    Ok(result)
}

/// Hard cap on frames sampled per scene in batched multi-scene strip mode.
pub const MAX_STRIP_FRAMES_PER_SCENE: usize = 20;
/// Hard cap on total frames rendered in a single strip call (CPU/OOM guard).
pub const MAX_STRIP_TOTAL_FRAMES: usize = 100;

/// Resolves per-scene evenly spaced sample timestamps for batched QA contact sheets.
pub fn resolve_scene_strip_times(
    resolved: &ResolvedProject,
    scene_specs: &[String],
    frames_per_scene: usize,
) -> Result<Vec<(usize, String, Vec<ResolvedTime>)>, String> {
    if resolved.scenes.is_empty() {
        return Err("Project contains no scenes to sample".to_string());
    }
    if frames_per_scene == 0 || frames_per_scene > MAX_STRIP_FRAMES_PER_SCENE {
        return Err(format!(
            "framesPerScene ({}) must be between 1 and {}",
            frames_per_scene, MAX_STRIP_FRAMES_PER_SCENE
        ));
    }
    let scene_ids: Vec<Option<&str>> = resolved
        .scenes
        .iter()
        .map(|s| Some(s.id.as_str()))
        .collect();
    let indices = crate::project_load::resolve_scene_selection(&scene_ids, scene_specs)?;
    let count = frames_per_scene;
    let total_frames = indices.len().saturating_mul(count);
    if total_frames > MAX_STRIP_TOTAL_FRAMES {
        return Err(format!(
            "Batched strip requests {} frames ({} scenes × {} framesPerScene), exceeding maximum {}; slice scenes into smaller batches (e.g. \"0..24\")",
            total_frames,
            indices.len(),
            count,
            MAX_STRIP_TOTAL_FRAMES
        ));
    }
    let mut out = Vec::with_capacity(indices.len());

    for idx in indices {
        let scene = &resolved.scenes[idx];
        let span = scene.duration.max(0.001);
        let mut times = Vec::with_capacity(count);
        for i in 0..count {
            let t = scene.start_time + ((i as f64 + 0.5) / (count as f64)) * span;
            let sec = t
                .min(scene.start_time + span - 0.001)
                .max(scene.start_time)
                .clamp(0.0, resolved.total_duration);
            let frame = (sec * (resolved.fps as f64)).round() as u64;
            times.push(ResolvedTime {
                seconds: sec,
                frame,
                scene_index: Some(idx),
                scene_id: Some(scene.id.clone()),
                label: format!("{:.2}s (f{})", sec, frame),
            });
        }
        out.push((idx, scene.id.clone(), times));
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_project() -> ResolvedProject {
        ResolvedProject {
            width: 1920,
            height: 1080,
            fps: 30,
            background: "#000000".to_string(),
            total_duration: 10.0,
            scenes: vec![
                ResolvedScene {
                    id: "intro".to_string(),
                    start_time: 0.0,
                    duration: 4.0,
                    background: None,
                    transition: None,
                    nodes: vec![],
                },
                ResolvedScene {
                    id: "features".to_string(),
                    start_time: 4.0,
                    duration: 6.0,
                    background: None,
                    transition: None,
                    nodes: vec![],
                },
            ],
            outro: None,
            overlays: vec![
                ResolvedNode {
                    id: Some("speaker_badge".to_string()),
                    tag: "div".to_string(),
                    resolved_start: 5.0,
                    resolved_end: 8.0,
                    node: j2v_types::Node {
                        tag: "div".to_string(),
                        id: Some("speaker_badge".to_string()),
                        ..Default::default()
                    },
                    children: vec![],
                    resolved_attr_times: Default::default(),
                },
            ],
            warnings: vec![],
            keyframes: std::collections::BTreeMap::new(),
        }
    }

    fn word_project() -> ResolvedProject {
        use j2v_types::WordTiming;
        let words = ["the", "cat", "sat"]
            .iter()
            .enumerate()
            .map(|(i, t)| WordTiming {
                text: t.to_string(),
                start: i as f64 * 0.5,
                end: i as f64 * 0.5 + 0.5,
                score: 0.9,
                estimated: false,
            })
            .collect::<Vec<_>>();
        let mut p = mock_project();
        p.scenes[0].nodes = vec![ResolvedNode {
            id: Some("vo".to_string()),
            tag: "narrator".to_string(),
            resolved_start: 0.5,
            resolved_end: 2.0,
            node: j2v_types::Node {
                tag: "narrator".to_string(),
                id: Some("vo".to_string()),
                words,
                ..Default::default()
            },
            children: vec![],
            resolved_attr_times: Default::default(),
        }];
        p
    }

    #[test]
    fn test_word_anchors_in_time_selector() {
        let p = word_project();
        // the(0.0) cat(0.5) sat(1.0); node starts at scene time 0.5.
        let t = parse_time_selector("vo@word:cat", &p, None).unwrap();
        assert!((t.seconds - 1.0).abs() < 1e-9);
        assert_eq!(t.frame, 30);
        let t = parse_time_selector("vo@word:sat~end", &p, None).unwrap();
        assert!((t.seconds - 2.0).abs() < 1e-9);
        // Offset clamps to the narrator end (0.5 + 1.5 = 2.0).
        let t = parse_time_selector("vo@word:sat~end +5s", &p, None).unwrap();
        assert!((t.seconds - 2.0).abs() < 1e-9);
        // Errors stay actionable.
        assert!(parse_time_selector("vo@word:zebra", &p, None).is_err());
        assert!(parse_time_selector("nope@word:cat", &p, None).is_err());
        // Bare word with a single occurrence resolves (ambiguity errors
        // only trigger on duplicates — covered in j2v-timeline tests).
        let t = parse_time_selector("vo@word:the", &p, None).unwrap();
        assert!((t.seconds - 0.5).abs() < 1e-9);
    }

    #[test]
    fn test_parse_offset_units() {        assert!((parse_offset_to_seconds("2s", 30, None).unwrap() - 2.0).abs() < 1e-6);
        assert!((parse_offset_to_seconds("500ms", 30, None).unwrap() - 0.5).abs() < 1e-6);
        assert!((parse_offset_to_seconds("15f", 30, None).unwrap() - 0.5).abs() < 1e-6);
        assert!((parse_offset_to_seconds("f60", 30, None).unwrap() - 2.0).abs() < 1e-6);
        assert!((parse_offset_to_seconds("25%", 30, Some(8.0)).unwrap() - 2.0).abs() < 1e-6);
        assert!((parse_offset_to_seconds("01:30", 30, None).unwrap() - 90.0).abs() < 1e-6);
    }

    #[test]
    fn test_parse_project_global_time() {
        let p = mock_project();
        let t1 = parse_time_selector("2.5s", &p, None).unwrap();
        assert!((t1.seconds - 2.5).abs() < 1e-6);
        assert_eq!(t1.frame, 75);
        assert_eq!(t1.scene_id.as_deref(), Some("intro"));

        let t2 = parse_time_selector("50%", &p, None).unwrap();
        assert!((t2.seconds - 5.0).abs() < 1e-6);
        assert_eq!(t2.frame, 150);
        assert_eq!(t2.scene_id.as_deref(), Some("features"));

        let t3 = parse_time_selector("start", &p, None).unwrap();
        assert_eq!(t3.seconds, 0.0);

        let t4 = parse_time_selector("end", &p, None).unwrap();
        assert!((t4.seconds - 10.0).abs() < 1e-6);
    }

    #[test]
    fn test_parse_scene_relative_selector() {
        let p = mock_project();

        // features scene starts at 4.0s, duration 6.0s
        let t1 = parse_time_selector("features@1.0s", &p, None).unwrap();
        assert!((t1.seconds - 5.0).abs() < 1e-6);
        assert_eq!(t1.scene_id.as_deref(), Some("features"));

        let t2 = parse_time_selector("features@50%", &p, None).unwrap();
        assert!((t2.seconds - 7.0).abs() < 1e-6);

        let t3 = parse_time_selector("features@start+0.5s", &p, None).unwrap();
        assert!((t3.seconds - 4.5).abs() < 1e-6);

        let t4 = parse_time_selector("features@end-1.0s", &p, None).unwrap();
        assert!((t4.seconds - 9.0).abs() < 1e-6);

        // Numeric scene index
        let t5 = parse_time_selector("0@2.0s", &p, None).unwrap();
        assert!((t5.seconds - 2.0).abs() < 1e-6);
        assert_eq!(t5.scene_id.as_deref(), Some("intro"));
    }

    #[test]
    fn test_resolve_strip_times_count() {
        let p = mock_project();
        let samples = resolve_strip_times(&p, None, None, Some(4), None, None, None).unwrap();
        assert_eq!(samples.len(), 4);
        assert!(samples[0].seconds > 0.0 && samples[0].seconds < 3.0);
        assert!(samples[3].seconds > 7.0 && samples[3].seconds < 10.0);
    }

    #[test]
    fn test_resolve_strip_times_scene_scope() {
        let p = mock_project();
        let samples = resolve_strip_times(&p, None, None, Some(3), None, None, Some("intro")).unwrap();
        assert_eq!(samples.len(), 3);
        for s in samples {
            assert!(s.seconds >= 0.0 && s.seconds <= 4.0);
            assert_eq!(s.scene_id.as_deref(), Some("intro"));
        }
    }

    #[test]
    fn test_parse_overlay_relative_selector() {
        let p = mock_project();

        // speaker_badge: start 5.0s, end 8.0s (duration 3.0s)
        let t1 = parse_time_selector("speaker_badge@start", &p, None).unwrap();
        assert!((t1.seconds - 5.0).abs() < 1e-6);
        assert_eq!(t1.frame, 150);
        assert_eq!(t1.scene_id.as_deref(), Some("features"));

        let t2 = parse_time_selector("speaker_badge@50%", &p, None).unwrap();
        assert!((t2.seconds - 6.5).abs() < 1e-6);
        assert_eq!(t2.frame, 195);

        let t3 = parse_time_selector("speaker_badge@start+0.5s", &p, None).unwrap();
        assert!((t3.seconds - 5.5).abs() < 1e-6);

        let t4 = parse_time_selector("speaker_badge@end-0.5s", &p, None).unwrap();
        assert!((t4.seconds - 7.5).abs() < 1e-6);

        // Through scene_filter parameter
        let t5 = parse_time_selector("1.0s", &p, Some("speaker_badge")).unwrap();
        assert!((t5.seconds - 6.0).abs() < 1e-6);
    }

    #[test]
    fn test_resolve_strip_times_overlay_scope() {
        let p = mock_project();
        let samples = resolve_strip_times(&p, None, None, Some(3), None, None, Some("speaker_badge")).unwrap();
        assert_eq!(samples.len(), 3);
        for s in samples {
            assert!(s.seconds >= 5.0 && s.seconds <= 8.0);
        }
    }
}
