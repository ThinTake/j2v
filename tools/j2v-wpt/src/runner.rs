//! Test execution: `REF` pixel-compare reftests, `ATT` layout-attribute
//! assertions, and `CRA` panic-safety crashtests.
//!
//! Rendering reuses the exact pattern from
//! `crates/j2v-render/tests/css_animation_render.rs`: stylesheet cascade at
//! load time, timeline resolution, then `render_project_frame` at `t = 0.0`
//! into an 800x600 RGBA buffer.

use std::collections::HashMap;
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;

use j2v_render::fonts::SharedFontRegistry;
use j2v_render::layout_bridge::{compute_scene_layout, get_node_key};
use j2v_render::{
    render_project_frame, FontRegistry, ImageCache, LottieCache, MathCache, QrMatrixCache,
    RenderContext, SvgCache, VideoCache,
};
use j2v_timeline::types::{ResolvedNode, ResolvedProject};

use crate::html_to_j2v::{has_attr_expectations, load_wpt_html, WptDocument};
use crate::report::{TestResult, TestStatus};

const VIEWPORT_W: i32 = 800;
const VIEWPORT_H: i32 = 600;
const ATTR_TOLERANCE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestKind {
    Reftest,
    AttrLayout,
    Crash,
    Unsupported,
}

impl TestKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            TestKind::Reftest => "REF",
            TestKind::AttrLayout => "ATT",
            TestKind::Crash => "CRA",
            TestKind::Unsupported => "UNSUPPORTED",
        }
    }
}

fn make_result(rel_path: &str, kind: &str, status: TestStatus, detail: String) -> TestResult {
    TestResult {
        path: rel_path.to_string(),
        kind: kind.to_string(),
        status,
        detail,
    }
}

/// Classify a loaded document. `-crash.html` / `-crash.htm` filenames win
/// first so malformed inputs never reach classification heuristics.
pub fn classify_test(doc: &WptDocument, path: &Path) -> TestKind {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if file_name.contains("-crash.") {
        return TestKind::Crash;
    }
    if !doc.match_refs.is_empty() || !doc.mismatch_refs.is_empty() {
        return TestKind::Reftest;
    }
    let has_expectations = doc
        .project
        .scenes
        .first()
        .map(|s| has_attr_expectations(&s.nodes))
        .unwrap_or(false);
    if has_expectations {
        return TestKind::AttrLayout;
    }
    TestKind::Unsupported
}

fn guess_kind_from_path(path: &Path) -> TestKind {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if file_name.contains("-crash.") {
        TestKind::Crash
    } else {
        TestKind::Unsupported
    }
}

fn prepare_project(doc: &WptDocument) -> Result<ResolvedProject, String> {
    let mut project = doc.project.clone();
    let _diagnostics = j2v_css::apply_project_stylesheets(&mut project);
    j2v_timeline::resolve_project(&project).map_err(|e| format!("timeline resolve failed: {e:?}"))
}

/// Render a document at t=0 into an 800x600 RGBA (unpremultiplied) buffer.
pub fn render_pixels(doc: &WptDocument, fonts: &FontRegistry) -> Result<Vec<u8>, String> {
    let resolved = prepare_project(doc)?;
    let mut ctx = RenderContext::new(VIEWPORT_W, VIEWPORT_H)?;
    let images = ImageCache::new();
    let videos = VideoCache::new();
    let lotties = LottieCache::new();
    let svgs = SvgCache::new();
    let qrs = QrMatrixCache::new();
    let maths = MathCache::new();
    let audios = j2v_audio::AudioCache::new();
    render_project_frame(
        &resolved, 0.0, &mut ctx, fonts, &images, &videos, &lotties, &svgs, &qrs, &audios, &maths,
    );
    let mut buffer = vec![0u8; (VIEWPORT_W * VIEWPORT_H * 4) as usize];
    ctx.extract_pixels(&mut buffer)?;
    Ok(buffer)
}

/// Per-channel max pixel difference across the whole frame.
/// Returns `(diff_pixels, peak_diff)`.
pub fn compare_pixels(a: &[u8], b: &[u8]) -> (usize, u8) {
    let mut diff_pixels = 0usize;
    let mut peak = 0u8;
    for i in (0..a.len().min(b.len())).step_by(4) {
        let mut pixel_peak = 0u8;
        for c in 0..4 {
            let d = a[i + c].abs_diff(b[i + c]);
            if d > pixel_peak {
                pixel_peak = d;
            }
        }
        if pixel_peak > 0 {
            diff_pixels += 1;
            if pixel_peak > peak {
                peak = pixel_peak;
            }
        }
    }
    (diff_pixels, peak)
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn write_png(path: &Path, pixels: &[u8]) -> Result<(), String> {
    let img = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(
        VIEWPORT_W as u32,
        VIEWPORT_H as u32,
        pixels.to_vec(),
    )
    .ok_or_else(|| "pixel buffer size mismatch".to_string())?;
    img.save(path)
        .map_err(|e| format!("failed to write {}: {e}", path.display()))
}

fn diff_dir_name(rel_path: &str) -> String {
    let trimmed = rel_path
        .strip_suffix(".html")
        .or_else(|| rel_path.strip_suffix(".htm"))
        .or_else(|| rel_path.strip_suffix(".HTML"))
        .or_else(|| rel_path.strip_suffix(".HTM"))
        .unwrap_or(rel_path);
    let sanitized = sanitize(trimmed);
    if sanitized.is_empty() {
        "test".to_string()
    } else {
        sanitized
    }
}

fn dump_diffs(out_dir: &Path, rel_path: &str, test_px: &[u8], ref_px: &[u8]) -> Result<(), String> {
    let dir = out_dir.join("diffs").join(diff_dir_name(rel_path));
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
    let mut diff_px = vec![255u8; test_px.len()];
    for i in (0..test_px.len().min(ref_px.len())).step_by(4) {
        let differs = (0..4).any(|c| test_px[i + c] != ref_px[i + c]);
        if differs {
            diff_px[i] = 255;
            diff_px[i + 1] = 0;
            diff_px[i + 2] = 255;
            diff_px[i + 3] = 255;
        }
    }
    write_png(&dir.join("test.png"), test_px)?;
    write_png(&dir.join("ref.png"), ref_px)?;
    write_png(&dir.join("diff.png"), &diff_px)?;
    Ok(())
}

fn run_reftest(
    doc: &WptDocument,
    wpt_root: &Path,
    rel_path: &str,
    out_dir: Option<&Path>,
    save_diffs: bool,
    fonts: &FontRegistry,
) -> TestResult {
    let test_px = match render_pixels(doc, fonts) {
        Ok(px) => px,
        Err(e) => {
            return make_result(
                rel_path,
                "REF",
                TestStatus::Fail,
                format!("test render failed: {e}"),
            )
        }
    };
    let mut failures: Vec<String> = Vec::new();
    let mut checks = 0usize;

    for ref_path in &doc.match_refs {
        checks += 1;
        let rendered = (|| -> Result<Vec<u8>, String> {
            let ref_doc = load_wpt_html(ref_path, wpt_root)?;
            render_pixels(&ref_doc, fonts)
        })();
        match rendered {
            Ok(ref_px) => {
                let (diff_pixels, peak) = compare_pixels(&test_px, &ref_px);
                let ok = peak <= doc.fuzzy.max_diff && diff_pixels <= doc.fuzzy.max_pixels;
                if !ok {
                    failures.push(format!(
                        "match {} failed: peak_diff={peak} diff_pixels={diff_pixels} \
                         (fuzzy max_diff={} max_pixels={})",
                        ref_path.display(),
                        doc.fuzzy.max_diff,
                        doc.fuzzy.max_pixels
                    ));
                    if save_diffs {
                        if let Some(dir) = out_dir {
                            let _ = dump_diffs(dir, rel_path, &test_px, &ref_px);
                        }
                    }
                }
            }
            Err(e) => failures.push(format!("match {} failed: {e}", ref_path.display())),
        }
    }

    for ref_path in &doc.mismatch_refs {
        checks += 1;
        let rendered = (|| -> Result<Vec<u8>, String> {
            let ref_doc = load_wpt_html(ref_path, wpt_root)?;
            render_pixels(&ref_doc, fonts)
        })();
        match rendered {
            Ok(ref_px) => {
                let (diff_pixels, _) = compare_pixels(&test_px, &ref_px);
                if diff_pixels == 0 {
                    failures.push(format!(
                        "mismatch {} failed: frames are identical",
                        ref_path.display()
                    ));
                    if save_diffs {
                        if let Some(dir) = out_dir {
                            let _ = dump_diffs(dir, rel_path, &test_px, &ref_px);
                        }
                    }
                }
            }
            Err(e) => failures.push(format!("mismatch {} failed: {e}", ref_path.display())),
        }
    }

    if checks == 0 {
        return make_result(
            rel_path,
            "REF",
            TestStatus::Fail,
            "no match/mismatch refs".to_string(),
        );
    }
    if failures.is_empty() {
        make_result(
            rel_path,
            "REF",
            TestStatus::Pass,
            format!("{checks} ref check(s) passed"),
        )
    } else {
        make_result(rel_path, "REF", TestStatus::Fail, failures.join("; "))
    }
}

fn attr_f64(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<f64> {
    match attrs.get(key) {
        Some(serde_json::Value::Number(n)) => n.as_f64(),
        Some(serde_json::Value::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn run_att(doc: &WptDocument, rel_path: &str, fonts: &FontRegistry) -> TestResult {
    let resolved = match prepare_project(doc) {
        Ok(r) => r,
        Err(e) => {
            return make_result(
                rel_path,
                "ATT",
                TestStatus::Fail,
                format!("prepare failed: {e}"),
            )
        }
    };
    let scene = match resolved.scenes.first() {
        Some(s) => s,
        None => return make_result(rel_path, "ATT", TestStatus::Fail, "no scenes".to_string()),
    };
    let node_refs: Vec<&ResolvedNode> = scene.nodes.iter().collect();
    let layout = compute_scene_layout(&node_refs, VIEWPORT_W as f32, VIEWPORT_H as f32, fonts);

    let mut failures: Vec<String> = Vec::new();
    let mut checked = 0usize;

    fn walk(
        node: &ResolvedNode,
        parent_rect: Option<kurbo::Rect>,
        layout: &j2v_render::layout_bridge::ComputedSceneLayout,
        failures: &mut Vec<String>,
        checked: &mut usize,
    ) {
        let key = get_node_key(node);
        let rect = layout.node_bounds.get(&key).copied();
        let attrs = &node.node.attrs;
        let checks: [(&str, Option<f64>); 6] = [
            ("data-expected-width", rect.map(|r| r.width())),
            ("data-expected-height", rect.map(|r| r.height())),
            (
                "data-offset-x",
                rect.map(|r| r.x0 - parent_rect.map(|p| p.x0).unwrap_or(0.0)),
            ),
            (
                "data-offset-y",
                rect.map(|r| r.y0 - parent_rect.map(|p| p.y0).unwrap_or(0.0)),
            ),
            (
                "data-total-x",
                rect.map(|r| r.x1 - parent_rect.map(|p| p.x0).unwrap_or(0.0)),
            ),
            (
                "data-total-y",
                rect.map(|r| r.y1 - parent_rect.map(|p| p.y0).unwrap_or(0.0)),
            ),
        ];
        for (attr_name, actual) in checks {
            if let Some(expected) = attr_f64(attrs, attr_name) {
                *checked += 1;
                match actual {
                    Some(actual_value) if (actual_value - expected).abs() <= ATTR_TOLERANCE => {}
                    Some(actual_value) => failures.push(format!(
                        "{attr_name} for node {key}: expected {expected}, got {actual_value:.2}"
                    )),
                    None => failures.push(format!("{attr_name} for node {key}: no layout rect")),
                }
            }
        }
        for child in &node.children {
            walk(child, rect.or(parent_rect), layout, failures, checked);
        }
    }

    for node in &scene.nodes {
        walk(node, None, &layout, &mut failures, &mut checked);
    }

    if checked == 0 {
        return make_result(
            rel_path,
            "ATT",
            TestStatus::Fail,
            "no layout assertions found".to_string(),
        );
    }
    if failures.is_empty() {
        make_result(
            rel_path,
            "ATT",
            TestStatus::Pass,
            format!("{checked} layout assertion(s) passed"),
        )
    } else {
        make_result(rel_path, "ATT", TestStatus::Fail, failures.join("; "))
    }
}

fn run_cra(
    path: &Path,
    wpt_root: &Path,
    rel_path: &str,
    fonts: &Arc<SharedFontRegistry>,
) -> TestResult {
    // Deep DOMs recurse through cascade/layout/paint; run on a thread with
    // a large stack so ordinary generated inputs finish instead of
    // overflowing the small test-harness stack (a true overflow aborts
    // the process and cannot be caught, by design of the platform).
    let path = path.to_path_buf();
    let wpt_root = wpt_root.to_path_buf();
    let fonts = Arc::clone(fonts);
    let spawned = std::thread::Builder::new()
        .name("j2v-wpt-cra".to_string())
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            catch_unwind(AssertUnwindSafe(|| -> Result<(), String> {
                let doc = load_wpt_html(&path, &wpt_root)?;
                let _pixels = render_pixels(&doc, fonts.inner())?;
                Ok(())
            }))
        });
    let outcome = match spawned {
        Ok(handle) => match handle.join() {
            Ok(outcome) => outcome,
            Err(_) => {
                return make_result(
                    rel_path,
                    "CRA",
                    TestStatus::Fail,
                    "panicked during parse/cascade/resolve/render".to_string(),
                )
            }
        },
        Err(e) => {
            return make_result(
                rel_path,
                "CRA",
                TestStatus::Fail,
                format!("failed to spawn CRA thread: {e}"),
            )
        }
    };
    match outcome {
        Ok(Ok(())) => make_result(
            rel_path,
            "CRA",
            TestStatus::Pass,
            "completed without panic".to_string(),
        ),
        Ok(Err(e)) => make_result(
            rel_path,
            "CRA",
            TestStatus::Fail,
            format!("pipeline error (no panic): {e}"),
        ),
        Err(_) => make_result(
            rel_path,
            "CRA",
            TestStatus::Fail,
            "panicked during parse/cascade/resolve/render".to_string(),
        ),
    }
}

/// Run a single test file. Returns `None` when `wanted` filters the test out.
pub fn run_test(
    path: &Path,
    wpt_root: &Path,
    rel_path: &str,
    wanted: Option<TestKind>,
    out_dir: Option<&Path>,
    save_diffs: bool,
    fonts: &Arc<SharedFontRegistry>,
) -> Option<TestResult> {
    // Crash tests are classified by filename before any parsing attempt.
    let by_name = guess_kind_from_path(path);
    if by_name == TestKind::Crash {
        if wanted == Some(TestKind::Crash) || wanted.is_none() {
            return Some(run_cra(path, wpt_root, rel_path, fonts));
        }
        return None;
    }

    let doc = match load_wpt_html(path, wpt_root) {
        Ok(d) => d,
        Err(e) => {
            return Some(make_result(
                rel_path,
                by_name.as_str(),
                TestStatus::Fail,
                format!("load failed: {e}"),
            ))
        }
    };
    let kind = classify_test(&doc, path);
    if let Some(want) = wanted {
        if want != kind {
            return None;
        }
    }
    Some(match kind {
        TestKind::Reftest => run_reftest(&doc, wpt_root, rel_path, out_dir, save_diffs, fonts.inner()),
        TestKind::AttrLayout => run_att(&doc, rel_path, fonts.inner()),
        TestKind::Crash => run_cra(path, wpt_root, rel_path, fonts),
        TestKind::Unsupported => make_result(
            rel_path,
            "UNSUPPORTED",
            TestStatus::Skip,
            "JS-only testharness or unsupported (no match/mismatch refs, no data-expected-* attrs)"
                .to_string(),
        ),
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    use super::*;

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
    }

    fn shared_fonts() -> &'static Arc<SharedFontRegistry> {
        static FONTS: OnceLock<Arc<SharedFontRegistry>> = OnceLock::new();
        FONTS.get_or_init(|| Arc::new(SharedFontRegistry::new(FontRegistry::new())))
    }

    fn run(rel: &str) -> TestResult {
        let root = fixtures();
        run_test(
            &root.join(rel),
            &root,
            rel,
            None,
            None,
            false,
            shared_fonts(),
        )
        .expect("test not filtered out")
    }

    #[test]
    fn diff_dir_names_do_not_collide_across_suites() {
        let flex = diff_dir_name("css/css-flexbox/basic.html");
        let grid = diff_dir_name("css/css-grid/basic.html");
        assert_ne!(flex, grid);
        assert_eq!(flex, "css_css-flexbox_basic");
        assert_eq!(grid, "css_css-grid_basic");
    }

    #[test]
    fn ref_fixtures_pass() {
        for rel in [
            "ref/cascade-layer-test.html",
            "ref/selector-nth-test.html",
            "ref/individual-transforms-test.html",
            "ref/place-items-test.html",
            "ref/border-image-test.html",
            "ref/list-style-type-test.html",
            "ref/column-count-test.html",
            "ref/hr-test.html",
            "ref/ol-reversed-test.html",
            "ref/ifc-br-test.html",
            "ref/inline-mark-u-s-test.html",
            "ref/details-open-test.html",
        ] {
            let result = run(rel);
            assert_eq!(result.status, TestStatus::Pass, "{rel}: {}", result.detail);
        }
    }

    #[test]
    fn att_fixtures_pass() {
        for rel in ["att/flex-row-layout.html", "att/grid-columns-layout.html"] {
            let result = run(rel);
            assert_eq!(result.status, TestStatus::Pass, "{rel}: {}", result.detail);
        }
    }

    #[test]
    fn cra_fixtures_do_not_panic() {
        for rel in [
            "cra/malformed-css-crash.html",
            "cra/deep-nesting-crash.html",
        ] {
            let result = run(rel);
            assert_eq!(result.status, TestStatus::Pass, "{rel}: {}", result.detail);
        }
    }

    #[test]
    fn pixel_compare_counts_differences() {
        let a = vec![0u8, 10, 20, 255, 5, 5, 5, 255];
        let b = vec![0u8, 12, 20, 255, 5, 5, 9, 255];
        let (diff_pixels, peak) = compare_pixels(&a, &b);
        assert_eq!(diff_pixels, 2);
        assert_eq!(peak, 4);
        assert_eq!(compare_pixels(&a, &a), (0, 0));
    }
}
