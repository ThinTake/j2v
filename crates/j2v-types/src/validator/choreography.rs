//! Progressive-choreography and visual-craft lints.
//!
//! Catches the most common AI-generated J2V slide-deck failure modes:
//! 1. **Faded-spoiler PowerPoint slide**: cards mounted at `t = 0s` with
//!    `opacity: 0.28` and brightened on `@word:` anchors.
//! 2. **Static text-card-only scenes**: narrated scenes made purely of `div`
//!    boxes and typography with zero visual anchor (`diagram`, `svg`, `math`,
//!    `chart`, `icon`, `img`, `rich-code`, `presenter`, `camera`, etc.).
//! 3. **Math formulas stuffed into plain text**: equations/exponents/inequalities
//!    rendered via `h1`–`h6`/`p`/`span` instead of native `<math>`.
//! 4. **Per-scene decorative progress bars**: a linear `<progress>` bar
//!    stamped into ≥3 scenes instead of a single project-level `overlays[]` bar.
//! 5. **Fixed scene duration shorter than narration**: hardcoded numeric
//!    `scene.duration` that risks cutting off the narrator mid-sentence.
//!
//! These lints are warnings (never errors) so they steer authors toward lively,
//! visual-first choreography without blocking intentional edge cases.

use serde_json::Value;

use super::fuzzy::KNOWN_TAGS;
use super::issue::{format_node_label, ValidationError, ValidationSeverity};
use super::pointer::JsonPointer;

/// Opacity at or below this value, pre-seeded at scene start, is considered
/// "faded" (readable-but-dim) rather than a deliberate entrance.
const FADED_OPACITY_CEILING: f64 = 0.6;

/// Minimum spoken words in a narrated scene before enforcing a non-text visual
/// centerpiece (keeps short title cards, stings, and bumpers exempt).
const MIN_NARRATED_WORDS_FOR_VISUAL_ANCHOR: usize = 15;

/// Minimum number of scenes containing linear `<progress>` bars before
/// flagging the per-scene progress-bar anti-pattern.
const PER_SCENE_PROGRESS_THRESHOLD: usize = 3;

/// Node tags that count as a genuine visual, graphical, media, or kinetic anchor
/// (as opposed to plain `div`/text cards or decorative chrome).
const VISUAL_ANCHOR_TAGS: &[&str] = &[
    "diagram",
    "flow",
    "svg",
    "shape",
    "chart",
    "math",
    "typst",
    "icon",
    "video",
    "3d",
    "rich-code",
    "code",
    "terminal",
    "table",
    "compare",
    "presenter",
    "camera",
    "waveform",
    "lottie",
    "qrcode",
    "particles",
    "counter",
    "kpi",
    "callout",
    "cursor",
];

const PLAIN_TEXT_TAGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6", "p", "span", "text"];

/// Audits every node in a scene for faded spoilers, static text-card-only
/// layouts, plain-text math formulas, and hardcoded durations that truncate
/// narration.
pub fn validate_scene_choreography(
    scene_val: &Value,
    scene_ptr: &JsonPointer,
    scene_idx: usize,
    scene_id: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    let Some(nodes) = scene_val.get("nodes").and_then(|v| v.as_array()) else {
        return;
    };

    let beat_managed = collect_beat_managed_ids(scene_val);
    let mut stats = SceneVisualStats::default();

    let mut nodes_ptr = scene_ptr.clone();
    nodes_ptr.push("nodes");
    for (idx, node) in nodes.iter().enumerate() {
        nodes_ptr.push_index(idx);
        walk_node(
            node,
            &nodes_ptr,
            scene_idx,
            scene_id,
            &beat_managed,
            &mut stats,
            issues,
        );
        nodes_ptr.pop();
    }

    lint_static_text_card_scene(&stats, scene_ptr, scene_idx, scene_id, issues);
    lint_fixed_scene_duration_narrator_cutoff(
        scene_val, &stats, scene_ptr, scene_idx, scene_id, issues,
    );
}

/// Project-wide choreography audit across all scenes.
///
/// Currently flags stamping a linear `<progress>` bar into ≥3 separate scenes
/// (which resets on every cut and masquerades as motion instead of animating
/// the subject visual). Video-wide progress chrome belongs in root `overlays[]`.
pub fn validate_project_choreography(scenes: &[Value], issues: &mut Vec<ValidationError>) {
    let mut scenes_with_linear_progress: Vec<(usize, Option<String>, String, Option<String>)> =
        Vec::new();

    for (s_idx, scene_val) in scenes.iter().enumerate() {
        let scene_id = scene_val
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let mut ptr = JsonPointer::root();
        ptr.push("scenes");
        ptr.push_index(s_idx);
        if let Some(nodes) = scene_val.get("nodes").and_then(|v| v.as_array()) {
            ptr.push("nodes");
            if let Some((path, node_id)) = find_linear_progress_node(nodes, &ptr) {
                scenes_with_linear_progress.push((s_idx, scene_id, path, node_id));
            }
        }
    }

    if scenes_with_linear_progress.len() >= PER_SCENE_PROGRESS_THRESHOLD {
        let (first_idx, first_scene, first_path, first_node_id) = &scenes_with_linear_progress[0];
        issues.push(ValidationError {
            path: first_path.clone(),
            message: format!(
                "Per-scene linear <progress> bar found in {} scenes (first in scene '{}'). \
                 Scene-local progress bars reset on every cut and do not make static cards feel alive.",
                scenes_with_linear_progress.len(),
                first_scene.as_deref().unwrap_or("untitled")
            ),
            severity: ValidationSeverity::Warning,
            suggestion: Some(
                "Remove per-scene <progress> bars. If the video needs a timeline progress bar, \
                 place ONE global <progress> node in root `overlays[]`, and animate each scene's \
                 actual visual centerpiece (`diagram`, `svg` + `onFrame`, `math`, `chart`, `presenter`)."
                    .to_string(),
            ),
            scene: first_scene.clone(),
            scene_index: Some(*first_idx),
            node_id: first_node_id.clone(),
            node_tag: Some("progress".to_string()),
            file: None,
        });
    }
}

#[derive(Default)]
struct SceneVisualStats {
    narrator_words: usize,
    narrator_min_est_secs: f64,
    first_narrator_id: Option<String>,
    text_or_card_nodes: usize,
    has_visual_anchor: bool,
}

fn find_linear_progress_node(nodes: &[Value], ptr: &JsonPointer) -> Option<(String, Option<String>)> {
    let mut cur = ptr.clone();
    for (i, node) in nodes.iter().enumerate() {
        cur.push_index(i);
        let tag = node.get("tag").and_then(|v| v.as_str()).unwrap_or("");
        // Inline progress meters inside data tables (e.g. business-data KPI
        // tables) are legitimate data visualization, not per-scene chrome.
        if matches!(tag, "table" | "thead" | "tbody" | "tfoot" | "tr" | "td" | "th") {
            cur.pop();
            continue;
        }
        if tag == "progress" {
            let mode = node
                .get("attrs")
                .and_then(|a| a.get("mode"))
                .and_then(|v| v.as_str())
                .unwrap_or("linear");
            if mode.eq_ignore_ascii_case("linear") {
                let id = node
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                return Some((cur.to_rfc6902(), id));
            }
        }
        if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
            cur.push("children");
            if let Some(hit) = find_linear_progress_node(children, &cur) {
                return Some(hit);
            }
            cur.pop();
        }
        cur.pop();
    }
    None
}

fn is_small_watermark_img(node: &Value) -> bool {
    let id = node
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let src = node
        .get("attrs")
        .and_then(|a| a.get("src"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if id.contains("wm") || id.contains("watermark") || src.contains("watermark") || src.contains("mark-") {
        return true;
    }
    let style = node.get("style").and_then(|v| v.as_object());
    let parse_px = |k: &str| -> Option<f64> {
        let raw = style?.get(k)?;
        if let Some(n) = raw.as_f64() {
            return Some(n);
        }
        let s = raw.as_str()?.trim();
        s.strip_suffix("px")?.trim().parse::<f64>().ok()
    };
    match (parse_px("width"), parse_px("height")) {
        (Some(w), Some(h)) => w <= 120.0 && h <= 120.0,
        _ => false,
    }
}

fn is_chrome_template_tag(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    lower.contains("badge")
        || lower.contains("watermark")
        || lower.contains("header")
        || lower.contains("footer")
        || lower.contains("chrome")
}

fn lint_static_text_card_scene(
    stats: &SceneVisualStats,
    scene_ptr: &JsonPointer,
    scene_idx: usize,
    scene_id: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    if stats.narrator_words < MIN_NARRATED_WORDS_FOR_VISUAL_ANCHOR
        || stats.has_visual_anchor
        || stats.text_or_card_nodes < 3
    {
        return;
    }
    issues.push(ValidationError {
        path: scene_ptr.join("nodes"),
        message: format!(
            "Static text-card-only scene '{}': {} narrated words over {} div/text nodes with no \
             non-text visual centerpiece. Scenes made only of bordered text cards read like presentation slides.",
            scene_id.unwrap_or("untitled"),
            stats.narrator_words,
            stats.text_or_card_nodes
        ),
        severity: ValidationSeverity::Warning,
        suggestion: Some(
            "Add an animated visual centerpiece proving the spoken concept: `<diagram>`/`<flow>` \
             with `attrs.steps`, a multi-element `<svg>` driven by `onFrame`/Rhai, `<math>`, \
             `<chart>`, `<icon>` choreography, `<rich-code>`+`<terminal>`, `<compare>`, or a real `<img>` with `<camera>` motion."
                .to_string(),
        ),
        scene: scene_id.map(|s| s.to_string()),
        scene_index: Some(scene_idx),
        node_id: None,
        node_tag: None,
        file: None,
    });
}

fn lint_fixed_scene_duration_narrator_cutoff(
    scene_val: &Value,
    stats: &SceneVisualStats,
    scene_ptr: &JsonPointer,
    scene_idx: usize,
    scene_id: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    if stats.narrator_words < 8 || stats.narrator_min_est_secs <= 0.0 {
        return;
    }
    let Some(dur_str) = scene_val.get("duration").and_then(|v| v.as_str()) else {
        return;
    };
    let trimmed = dur_str.trim();
    if trimmed.starts_with("until:") || trimmed.contains('@') {
        return;
    }
    let Some(fixed_secs) = parse_absolute_seconds(trimmed) else {
        return;
    };
    // Flag when fixed scene duration is shorter than even a conservative
    // estimate of the spoken narration.
    if fixed_secs + 0.15 < stats.narrator_min_est_secs {
        let vo_id = stats.first_narrator_id.as_deref().unwrap_or("voice");
        issues.push(ValidationError {
            path: scene_ptr.join("duration"),
            message: format!(
                "Fixed scene duration '{}' ({:.1}s) on '{}' is shorter than estimated narration \
                 ({} words, ~{:.1}s) — speech will be cut off before finishing.",
                trimmed,
                fixed_secs,
                scene_id.unwrap_or("untitled"),
                stats.narrator_words,
                stats.narrator_min_est_secs
            ),
            severity: ValidationSeverity::Warning,
            suggestion: Some(format!(
                "Use speech-driven duration \"until:{}@end + 0.6s\" (or omit `duration` to auto-fit the narrator).",
                vo_id
            )),
            scene: scene_id.map(|s| s.to_string()),
            scene_index: Some(scene_idx),
            node_id: stats.first_narrator_id.clone(),
            node_tag: Some("narrator".to_string()),
            file: None,
        });
    }
}

fn parse_absolute_seconds(raw: &str) -> Option<f64> {
    let lower = raw.trim().to_ascii_lowercase();
    if let Some(ms) = lower.strip_suffix("ms") {
        return ms.trim().parse::<f64>().ok().map(|v| v / 1000.0);
    }
    if let Some(s) = lower.strip_suffix('s') {
        return s.trim().parse::<f64>().ok();
    }
    if let Some(m) = lower.strip_suffix('m') {
        return m.trim().parse::<f64>().ok().map(|v| v * 60.0);
    }
    None
}

/// Detects clear mathematical notation stuffed into plain typography nodes
/// (`h1`–`h6`, `p`, `span`, `text`) that should use native `<math>` instead.
fn looks_like_math_formula(content: &str) -> bool {
    let s = content.trim();
    if s.len() < 4 {
        return false;
    }

    // 1. Caret exponentiation: `(log n)^(log n)`, `n^2`, `2^n`, `x^{k}`
    let bytes = s.as_bytes();
    for i in 1..bytes.len().saturating_sub(1) {
        if bytes[i] == b'^' {
            let prev = bytes[i - 1];
            let next = bytes[i + 1];
            let valid_prev = prev.is_ascii_alphanumeric() || prev == b')' || prev == b']';
            let valid_next =
                next.is_ascii_alphanumeric() || next == b'(' || next == b'{' || next == b'-';
            if valid_prev && valid_next {
                return true;
            }
        }
    }

    // 2. Explicit calculus / summation / radical math symbols
    if s.contains('∑') || s.contains('∫') || s.contains('∏') || s.contains('√') {
        return true;
    }

    // 3. `log n` / `log(` combined with math comparison or division/equality operators
    let lower = s.to_ascii_lowercase();
    let has_log_expr = lower.contains("log n")
        || lower.contains("log(")
        || lower.contains("log_2")
        || lower.contains("log2(");
    if has_log_expr
        && (s.contains('<')
            || s.contains('>')
            || s.contains('≤')
            || s.contains('≥')
            || s.contains('=')
            || s.contains('/'))
    {
        return true;
    }

    // 4. Recurrence or algebraic equation like `T(n) = ...` or `f(n) <= c * g(n)`
    let has_fn_call = s.contains("T(n)") || s.contains("f(n)") || s.contains("g(n)");
    if has_fn_call
        && (s.contains('=')
            || s.contains('<')
            || s.contains('>')
            || s.contains('≤')
            || s.contains('≥'))
    {
        return true;
    }

    false
}

fn lint_math_in_text_node(
    node: &Value,
    ptr: &JsonPointer,
    scene_idx: usize,
    scene_id: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    let tag = node.get("tag").and_then(|v| v.as_str()).unwrap_or("");
    if !PLAIN_TEXT_TAGS.contains(&tag) {
        return;
    }
    let Some(content) = node.get("content").and_then(|v| v.as_str()) else {
        return;
    };
    if !looks_like_math_formula(content) {
        return;
    }
    let node_id = node.get("id").and_then(|v| v.as_str());
    let label = format_node_label(Some(tag), node_id);
    let preview: String = content.replace('\n', " ").chars().take(48).collect();
    issues.push(ValidationError {
        path: ptr.join("content"),
        message: format!(
            "Mathematical expression \"{}\" rendered in plain typography {} instead of `<math>`.",
            preview, label
        ),
        severity: ValidationSeverity::Warning,
        suggestion: Some(
            "Use `{\"tag\": \"math\", \"content\": \"<LaTeX>\"}` (with explicit width/height) \
             for equations, exponents, fractions, and inequalities so formulas typeset cleanly."
                .to_string(),
        ),
        scene: scene_id.map(|s| s.to_string()),
        scene_index: Some(scene_idx),
        node_id: node_id.map(|s| s.to_string()),
        node_tag: Some(tag.to_string()),
        file: None,
    });
}

/// Ids progressively mounted by `beats[*].show` with a non-zero `at`.
///
/// Such nodes resolve to a later `resolved_start` during timeline resolution,
/// so they must not be treated as pre-mounted at `t = 0s` for the
/// faded-spoiler lint. Beats at a true-zero time (`"0s"`) still mount at the
/// first frame and are therefore not exempt.
fn collect_beat_managed_ids(scene_val: &Value) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    let Some(beats) = scene_val.get("beats").and_then(|v| v.as_array()) else {
        return out;
    };
    for beat in beats {
        let Some(obj) = beat.as_object() else {
            continue;
        };
        let at_zero = obj
            .get("at")
            .and_then(|v| v.as_str())
            .map(is_zero_time)
            .unwrap_or(true);
        if at_zero {
            continue;
        }
        if let Some(show) = obj.get("show").and_then(|v| v.as_array()) {
            for tok in show {
                if let Some(raw) = tok.as_str() {
                    let norm = raw.trim().trim_start_matches('#').trim();
                    if !norm.is_empty() {
                        out.insert(norm.to_string());
                    }
                }
            }
        }
    }
    out
}

fn walk_node(
    node: &Value,
    ptr: &JsonPointer,
    scene_idx: usize,
    scene_id: Option<&str>,
    beat_managed: &std::collections::HashSet<String>,
    stats: &mut SceneVisualStats,
    issues: &mut Vec<ValidationError>,
) {
    let tag = node.get("tag").and_then(|v| v.as_str()).unwrap_or("");
    let node_id = node.get("id").and_then(|v| v.as_str());

    if tag == "narrator" {
        if stats.first_narrator_id.is_none() {
            stats.first_narrator_id = node_id.map(|s| s.to_string());
        }
        let text = node
            .get("attrs")
            .and_then(|a| a.get("text"))
            .and_then(|v| v.as_str())
            .or_else(|| node.get("content").and_then(|v| v.as_str()))
            .unwrap_or("");
        let words = text.split_whitespace().count();
        stats.narrator_words += words;
        let pace = node
            .get("attrs")
            .and_then(|a| a.get("pace").or_else(|| a.get("speed")))
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0)
            .clamp(0.2, 5.0);
        // Conservative lower-bound estimate (~2.8 words/s at pace=1.0) so we
        // only warn on genuinely short fixed durations.
        let est_secs = (words as f64) / (2.8 * pace);
        let start_secs = node
            .get("start")
            .and_then(|v| v.as_str())
            .and_then(parse_absolute_seconds)
            .unwrap_or(0.0);
        stats.narrator_min_est_secs = stats.narrator_min_est_secs.max(start_secs + est_secs);
    } else if VISUAL_ANCHOR_TAGS.contains(&tag) {
        stats.has_visual_anchor = true;
    } else if tag == "img" {
        if !is_small_watermark_img(node) {
            stats.has_visual_anchor = true;
        }
    } else if !tag.is_empty() && !KNOWN_TAGS.contains(&tag) && !is_chrome_template_tag(tag) {
        // Custom user/bundled visual template (e.g. phone-frame, lesson-roadmap,
        // bento-grid) counts as a visual anchor unless it is header/badge chrome.
        stats.has_visual_anchor = true;
    } else if tag == "div" || PLAIN_TEXT_TAGS.contains(&tag) {
        stats.text_or_card_nodes += 1;
    }

    let is_beat_managed = node_id
        .map(|id| beat_managed.contains(id.trim()))
        .unwrap_or(false);
    if !is_beat_managed && mounts_at_scene_start(node) {
        lint_faded_spoilers(node, ptr, scene_idx, scene_id, issues);
    }

    lint_math_in_text_node(node, ptr, scene_idx, scene_id, issues);

    if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
        let mut child_ptr = ptr.clone();
        child_ptr.push("children");
        for (idx, child) in children.iter().enumerate() {
            child_ptr.push_index(idx);
            walk_node(
                child,
                &child_ptr,
                scene_idx,
                scene_id,
                beat_managed,
                stats,
                issues,
            );
            child_ptr.pop();
        }
    }
}

/// True when the node (or a template-expanded equivalent) is on screen from the
/// first frame of the scene.
fn mounts_at_scene_start(node: &Value) -> bool {
    if let Some(trigger) = node.get("triggerBy") {
        // A word/node anchor always mounts later than the scene start.
        if !trigger.is_null() {
            return false;
        }
    }

    match node.get("start") {
        // No `start` means the scene resolves it to 0 by default.
        None | Some(Value::Null) => true,
        Some(Value::Number(n)) => n.as_f64().map(|v| v <= 0.0).unwrap_or(true),
        Some(Value::String(s)) => is_zero_time(s),
        Some(_) => true,
    }
}

fn is_zero_time(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() {
        return true;
    }
    if let Ok(v) = s.parse::<f64>() {
        return v <= 0.0;
    }
    let lower = s.to_ascii_lowercase();
    let (num, _unit) = lower.split_at(
        lower
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .unwrap_or(lower.len()),
    );
    num.parse::<f64>().map(|v| v <= 0.0).unwrap_or(false)
}

fn lint_faded_spoilers(
    node: &Value,
    ptr: &JsonPointer,
    scene_idx: usize,
    scene_id: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    let Some(animations) = node.get("animations").and_then(|v| v.as_array()) else {
        return;
    };

    for (anim_idx, anim) in animations.iter().enumerate() {
        // The anti-pattern is specifically a *word-synced* faded reveal: the card
        // sits on screen from `t = 0s` and is brightened when the narrator reaches
        // it. Plain numeric `trigger` keyframes are ordinary timed animation, so
        // they are not flagged.
        if anim.get("triggerBy").is_none() {
            continue;
        }
        // A keyframe that begins at the very start of the scene is an entrance,
        // not a spoiler.
        if starts_at_local_zero(anim, anim_idx) {
            continue;
        }

        let Some(properties) = anim.get("properties").and_then(|v| v.as_object()) else {
            continue;
        };

        for (prop, keyframe) in properties {
            if !is_opacity_property(prop) {
                continue;
            }
            let Some(from) = keyframe.get("from") else {
                continue;
            };
            let Some(from_opacity) = as_number(from) else {
                continue;
            };
            if from_opacity >= FADED_OPACITY_CEILING {
                continue;
            }

            let trigger = anim_trigger_label(anim);
            let node_id = node.get("id").and_then(|v| v.as_str());
            let node_tag = node.get("tag").and_then(|v| v.as_str());
            let label = format_node_label(node_tag, node_id);

            let mut path = ptr.clone();
            path.push("animations");
            path.push_index(anim_idx);
            path.push("properties");
            path.push(prop);
            path.push("from");

            issues.push(ValidationError {
                path: path.to_rfc6902(),
                message: format!(
                    "Faded-spoiler anti-pattern on {}: it is on screen from the scene start at \
                     opacity {} while waiting for '{}'. Viewers read the whole scene before the \
                     narrator introduces it, which makes the video feel like a PowerPoint slide.",
                    label, from_opacity, trigger
                ),
                severity: ValidationSeverity::Warning,
                suggestion: Some(
                    "Mount the node when it is spoken instead: move this animation to the node \
                     level via \"triggerBy\": \"vo@word:...\" + an `animationIn` preset (popIn / \
                     slideInRight / fadeInUp). Reserve `opacity` dimming (1.0 -> 0.45) for \
                     receding a node that was already read."
                        .to_string(),
                ),
                scene: scene_id.map(|s| s.to_string()),
                scene_index: Some(scene_idx),
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
            });
            // One warning per node is enough signal; the rest are the same fix.
            return;
        }
    }
}

fn is_opacity_property(prop: &str) -> bool {
    let stripped = prop
        .strip_prefix("style.")
        .or_else(|| prop.strip_prefix("style-"))
        .unwrap_or(prop);
    stripped.eq_ignore_ascii_case("opacity")
}

fn starts_at_local_zero(anim: &Value, anim_idx: usize) -> bool {
    if let Some(trigger_by) = anim.get("triggerBy") {
        if !trigger_by.is_null() {
            return false;
        }
    }
    match anim.get("trigger") {
        None | Some(Value::Null) => anim_idx == 0,
        Some(Value::String(s)) => is_zero_time(s),
        Some(Value::Number(n)) => n.as_f64().map(|v| v <= 0.0).unwrap_or(false),
        Some(_) => false,
    }
}

fn anim_trigger_label(anim: &Value) -> String {
    if let Some(Value::String(s)) = anim.get("triggerBy") {
        return s.clone();
    }
    if let Some(Value::Array(items)) = anim.get("triggerBy") {
        let joined = items
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        if !joined.is_empty() {
            return joined;
        }
    }
    if let Some(Value::String(s)) = anim.get("trigger") {
        if !s.trim().is_empty() {
            return s.clone();
        }
    }
    "a later trigger".to_string()
}

fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(scene: Value) -> Vec<ValidationError> {
        let mut issues = Vec::new();
        validate_scene_choreography(&scene, &JsonPointer::root(), 0, Some("s0"), &mut issues);
        issues
    }

    fn scene_with(node: Value) -> Value {
        json!({ "id": "s0", "nodes": [node] })
    }

    #[test]
    fn flags_faded_card_mounted_at_zero() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "id": "card-2",
            "start": "0s",
            "animations": [{
                "triggerBy": "vo@word:second",
                "duration": "0.6s",
                "properties": { "opacity": { "from": 0.28, "to": 1.0 } }
            }]
        })));
        assert_eq!(issues.len(), 1, "expected one faded-spoiler warning");
        assert_eq!(
            issues[0].path,
            "/nodes/0/animations/0/properties/opacity/from"
        );
        assert_eq!(issues[0].severity, ValidationSeverity::Warning);
    }

    #[test]
    fn allows_receding_an_already_read_card() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "id": "card-1",
            "triggerBy": "vo@word:first",
            "animations": [{
                "triggerBy": "vo@word:second",
                "duration": "0.45s",
                "properties": { "opacity": { "from": 1.0, "to": 0.45 } }
            }]
        })));
        assert!(issues.is_empty(), "unexpected warnings: {:?}", issues);
    }

    #[test]
    fn allows_mounting_at_zero_outside_the_faded_range() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "start": "0s",
            "animations": [{
                "triggerBy": "vo@word:later",
                "duration": "0.4s",
                "properties": { "opacity": { "from": 0.85, "to": 1.0 } }
            }]
        })));
        assert!(issues.is_empty(), "unexpected warnings: {:?}", issues);
    }

    #[test]
    fn allows_first_opacity_keyframe_starting_at_zero() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "start": "0s",
            "animations": [{
                "duration": "0.5s",
                "properties": { "opacity": { "from": 0.2, "to": 1.0 } }
            }]
        })));
        assert!(
            issues.is_empty(),
            "an entrance keyframe at t=0 is not a spoiler: {:?}",
            issues
        );
    }

    #[test]
    fn allows_numeric_timed_opacity_animation() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "start": "0s",
            "animations": [{
                "trigger": "1.4s",
                "duration": "0.6s",
                "properties": { "opacity": { "from": 0.15, "to": 1.0 } }
            }]
        })));
        assert!(
            issues.is_empty(),
            "numeric timed keyframes are not word-synced spoilers: {:?}",
            issues
        );
    }

    #[test]
    fn walks_nested_children() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "start": "0s",
            "children": [{
                "tag": "div",
                "id": "nested-card",
                "animations": [{
                    "triggerBy": "vo@word:third",
                    "duration": "0.5s",
                    "properties": { "opacity": { "from": 0.3, "to": 1.0 } }
                }]
            }]
        })));
        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].path,
            "/nodes/0/children/0/animations/0/properties/opacity/from"
        );
        assert_eq!(issues[0].node_id.as_deref(), Some("nested-card"));
    }

    #[test]
    fn beat_managed_nodes_are_not_flagged() {
        let scene = json!({
            "id": "s0",
            "beats": [{"at": "vo@word:second", "show": ["#card-2"]}],
            "nodes": [{
                "tag": "div",
                "id": "card-2",
                "animations": [{
                    "triggerBy": "vo@word:second",
                    "duration": "0.6s",
                    "properties": { "opacity": { "from": 0.28, "to": 1.0 } }
                }]
            }]
        });
        let issues = run(scene);
        assert!(issues.is_empty(), "beat-managed node should not flag: {:?}", issues);
    }

    #[test]
    fn beat_at_zero_still_flags() {
        let scene = json!({
            "id": "s0",
            "beats": [{"at": "0s", "show": ["#card-2"]}],
            "nodes": [{
                "tag": "div",
                "id": "card-2",
                "start": "0s",
                "animations": [{
                    "triggerBy": "vo@word:second",
                    "duration": "0.6s",
                    "properties": { "opacity": { "from": 0.28, "to": 1.0 } }
                }]
            }]
        });
        let issues = run(scene);
        assert_eq!(issues.len(), 1, "zero-at beat still mounts at start: {:?}", issues);
    }

    #[test]
    fn flags_static_text_card_only_narrated_scene() {
        let scene = json!({
            "id": "05-why-definitions",
            "duration": "until:vo_def@end + 0.6s",
            "nodes": [
                {
                    "tag": "narrator",
                    "id": "vo_def",
                    "start": "0.2s",
                    "attrs": {
                        "text": "A Data Structure is a systematic way of organizing and storing data in memory so operations like searching, inserting, or updating stay fast."
                    }
                },
                { "tag": "img", "id": "wm-dark", "attrs": { "src": "assets/mark-dark.svg" }, "style": { "width": "48px", "height": "48px" } },
                { "tag": "h1", "content": "Two halves of DSA" },
                { "tag": "div", "children": [{ "tag": "h2", "content": "Data Structure" }, { "tag": "p", "content": "How data is organised" }] }
            ]
        });
        let issues = run(scene);
        assert!(
            issues.iter().any(|i| i.message.contains("Static text-card-only scene")),
            "expected static text-card-only warning, got: {:?}",
            issues
        );
    }

    #[test]
    fn allows_narrated_scene_with_diagram_or_svg() {
        let scene = json!({
            "id": "05-why-definitions",
            "duration": "until:vo_def@end + 0.6s",
            "nodes": [
                {
                    "tag": "narrator",
                    "id": "vo_def",
                    "start": "0.2s",
                    "attrs": {
                        "text": "A Data Structure is a systematic way of organizing and storing data in memory so operations like searching, inserting, or updating stay fast."
                    }
                },
                { "tag": "h1", "content": "Two halves of DSA" },
                { "tag": "diagram", "id": "ops-flow", "attrs": { "nodes": [] } }
            ]
        });
        let issues = run(scene);
        assert!(issues.is_empty(), "diagram anchor should pass cleanly: {:?}", issues);
    }

    #[test]
    fn flags_math_formula_in_heading() {
        let scene = json!({
            "id": "01-hook",
            "nodes": [
                { "tag": "h2", "id": "formula-h2", "content": "(log n)^(log n)\n< n / log n ?" },
                { "tag": "p", "id": "normal-p", "content": "24/7 Grid Output in 100% pure Rust" }
            ]
        });
        let issues = run(scene);
        assert_eq!(issues.len(), 1, "only formula heading should warn: {:?}", issues);
        assert!(issues[0].message.contains("<math>"));
        assert_eq!(issues[0].node_id.as_deref(), Some("formula-h2"));
    }

    #[test]
    fn flags_per_scene_linear_progress_bars() {
        let mk = |id: &str| {
            json!({
                "id": id,
                "nodes": [
                    { "tag": "progress", "id": format!("{id}-bar"), "attrs": { "mode": "linear", "from": 0, "to": 100 } }
                ]
            })
        };
        let scenes = vec![mk("s1"), mk("s2"), mk("s3")];
        let mut issues = Vec::new();
        validate_project_choreography(&scenes, &mut issues);
        assert_eq!(issues.len(), 1, "expected per-scene progress warning: {:?}", issues);
        assert!(issues[0].message.contains("Per-scene linear <progress>"));
        assert!(issues[0].suggestion.as_deref().unwrap_or("").contains("overlays[]"));
    }

    #[test]
    fn allows_inline_progress_bars_inside_tables() {
        let mk = |id: &str| {
            json!({
                "id": id,
                "nodes": [{
                    "tag": "table",
                    "children": [{
                        "tag": "tr",
                        "children": [{
                            "tag": "td",
                            "children": [
                                { "tag": "progress", "attrs": { "mode": "linear", "value": 80 } }
                            ]
                        }]
                    }]
                }]
            })
        };
        let scenes = vec![mk("s1"), mk("s2"), mk("s3")];
        let mut issues = Vec::new();
        validate_project_choreography(&scenes, &mut issues);
        assert!(
            issues.is_empty(),
            "table-cell progress bars should not trigger per-scene chrome warning: {:?}",
            issues
        );
    }

    #[test]
    fn flags_fixed_scene_duration_shorter_than_narration() {
        let scene = json!({
            "id": "s-short",
            "duration": "3s",
            "nodes": [
                {
                    "tag": "narrator",
                    "id": "vo1",
                    "start": "0.2s",
                    "attrs": {
                        "text": "This narration sentence has plenty of spoken words so three seconds will definitely cut off the final phrase mid sentence."
                    }
                },
                { "tag": "svg", "id": "graphic", "content": "<svg/>" }
            ]
        });
        let issues = run(scene);
        assert!(
            issues.iter().any(|i| i.message.contains("shorter than estimated narration")),
            "expected fixed-duration cutoff warning, got: {:?}",
            issues
        );
    }
}
