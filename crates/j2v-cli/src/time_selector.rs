use j2v_timeline::{ResolvedProject, ResolvedScene};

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
        let (sc_idx, scene) = find_scene(resolved, sc_filter).ok_or_else(|| {
            let known: Vec<&str> = resolved.scenes.iter().map(|s| s.id.as_str()).collect();
            format!("Scene \"{}\" not found. Known scenes: {:?}", sc_filter, known)
        })?;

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

    // 2. Scene-relative selector with @: "intro@1.5s", "0@500ms", "scene@start+0.5s", "scene@end-0.2s"
    if let Some(at_idx) = raw.rfind('@') {
        let scene_ref = raw[..at_idx].trim();
        let offset_expr = raw[at_idx + 1..].trim();

        if scene_ref.is_empty() {
            return Err(format!("Invalid selector \"{}\": missing scene reference before '@'", selector));
        }

        let (sc_idx, scene) = find_scene(resolved, scene_ref).ok_or_else(|| {
            let known: Vec<&str> = resolved.scenes.iter().map(|s| s.id.as_str()).collect();
            format!("Scene \"{}\" not found in project. Known scenes: {:?}", scene_ref, known)
        })?;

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

fn resolve_scene_offset(offset_raw: &str, scene: &ResolvedScene, fps: u32) -> Result<f64, String> {
    let trimmed = offset_raw.trim();
    let lower = trimmed.to_lowercase();

    if lower == "start" {
        return Ok(0.0);
    }
    if lower == "end" {
        return Ok(scene.duration);
    }
    if lower == "center" {
        return Ok(scene.duration * 0.5);
    }

    // Check for edge plus/minus offset: "start + 0.5s", "end - 1s"
    if let Some(rest) = lower.strip_prefix("start") {
        let rest = rest.trim();
        if rest.is_empty() {
            return Ok(0.0);
        }
        if let Some(pos) = rest.strip_prefix('+') {
            return parse_offset_to_seconds(pos.trim(), fps, Some(scene.duration));
        }
        if let Some(neg) = rest.strip_prefix('-') {
            let val = parse_offset_to_seconds(neg.trim(), fps, Some(scene.duration))?;
            return Ok(-val);
        }
    }

    if let Some(rest) = lower.strip_prefix("end") {
        let rest = rest.trim();
        if rest.is_empty() {
            return Ok(scene.duration);
        }
        if let Some(pos) = rest.strip_prefix('+') {
            let delta = parse_offset_to_seconds(pos.trim(), fps, Some(scene.duration))?;
            return Ok(scene.duration + delta);
        }
        if let Some(neg) = rest.strip_prefix('-') {
            let delta = parse_offset_to_seconds(neg.trim(), fps, Some(scene.duration))?;
            return Ok(scene.duration - delta);
        }
    }

    parse_offset_to_seconds(trimmed, fps, Some(scene.duration))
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
        let (_, scene) = find_scene(resolved, sc_filter).ok_or_else(|| {
            let known: Vec<&str> = resolved.scenes.iter().map(|s| s.id.as_str()).collect();
            format!("Scene \"{}\" not found. Known scenes: {:?}", sc_filter, known)
        })?;
        (scene.start_time, scene.start_time + scene.duration)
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
            raw_times.push(t);
            t += step;
        }
        if raw_times.is_empty() || (range_end - raw_times.last().unwrap() > step * 0.5) {
            raw_times.push((range_end - 0.001).max(range_start));
        }
    } else {
        let count = count_opt.unwrap_or(8).max(1);
        let span = range_end - range_start;
        for i in 0..count {
            let t = range_start + ((i as f64 + 0.5) / (count as f64)) * span;
            raw_times.push(t.min(range_end - 0.001));
        }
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
        }
    }

    #[test]
    fn test_parse_offset_units() {
        assert!((parse_offset_to_seconds("2s", 30, None).unwrap() - 2.0).abs() < 1e-6);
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
}
