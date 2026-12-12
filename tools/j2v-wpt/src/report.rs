//! `wptreport.json` emission and the baseline regression guard.
//!
//! Report shape:
//! ```json
//! {
//!   "summary": { "total": 6, "pass": 6, "fail": 0, "skip": 0, "passRate": 1.0 },
//!   "bySuite": { "ref": { "pass": 2, "fail": 0, "skip": 0 } },
//!   "results": { "ref/cascade-layer-test.html": "PASS" }
//! }
//! ```
//! `pass_rate` counts `pass / (pass + fail)` (skips excluded from the
//! denominator).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestStatus {
    Pass,
    Fail,
    Skip,
}

impl TestStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            TestStatus::Pass => "PASS",
            TestStatus::Fail => "FAIL",
            TestStatus::Skip => "SKIP",
        }
    }
}

/// One executed (or skipped) test. `path` is the `/`-separated path of the
/// test file relative to the WPT root.
#[derive(Debug, Clone)]
pub struct TestResult {
    pub path: String,
    pub kind: String,
    pub status: TestStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total: usize,
    pub pass: usize,
    pub fail: usize,
    pub skip: usize,
    pub pass_rate: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SuiteCounts {
    pub pass: usize,
    pub fail: usize,
    pub skip: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WptReport {
    pub summary: Summary,
    pub by_suite: BTreeMap<String, SuiteCounts>,
    pub results: BTreeMap<String, String>,
}

fn suite_of(rel_path: &str) -> String {
    match Path::new(rel_path).parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            parent.to_string_lossy().replace('\\', "/")
        }
        _ => "root".to_string(),
    }
}

pub fn build_report(results: &[TestResult]) -> WptReport {
    let mut pass = 0usize;
    let mut fail = 0usize;
    let mut skip = 0usize;
    let mut by_suite: BTreeMap<String, SuiteCounts> = BTreeMap::new();
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for r in results {
        let suite = by_suite.entry(suite_of(&r.path)).or_default();
        match r.status {
            TestStatus::Pass => {
                pass += 1;
                suite.pass += 1;
            }
            TestStatus::Fail => {
                fail += 1;
                suite.fail += 1;
            }
            TestStatus::Skip => {
                skip += 1;
                suite.skip += 1;
            }
        }
        map.insert(r.path.clone(), r.status.as_str().to_string());
    }
    let denom = pass + fail;
    WptReport {
        summary: Summary {
            total: results.len(),
            pass,
            fail,
            skip,
            pass_rate: if denom == 0 {
                0.0
            } else {
                pass as f64 / denom as f64
            },
        },
        by_suite,
        results: map,
    }
}

pub fn write_report(report: &WptReport, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
    }
    let json = serde_json::to_string_pretty(report)
        .map_err(|e| format!("failed to serialize report: {e}"))?;
    fs::write(path, json + "\n").map_err(|e| format!("failed to write {}: {e}", path.display()))
}

#[derive(Debug, Default)]
pub struct BaselineDiff {
    pub improved: Vec<String>,
    pub regressed: Vec<String>,
}

/// Compare the current report against a baseline file (a previous
/// `wptreport.json`, or a bare `path -> "PASS"|"FAIL"|"SKIP"` map).
/// A regression is a test that was `PASS` in the baseline and is not `PASS`
/// now (including tests that vanished from the run entirely).
pub fn check_baseline(report: &WptReport, baseline_path: &Path) -> Result<BaselineDiff, String> {
    let raw = fs::read_to_string(baseline_path)
        .map_err(|e| format!("failed to read baseline {}: {e}", baseline_path.display()))?;
    let value: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse baseline {}: {e}", baseline_path.display()))?;
    let baseline: &serde_json::Map<String, serde_json::Value> = value
        .as_object()
        .ok_or_else(|| "baseline must be a JSON object".to_string())?;
    let results_obj: &serde_json::Map<String, serde_json::Value> = match baseline.get("results") {
        Some(v) => v
            .as_object()
            .ok_or_else(|| "baseline.results must be an object".to_string())?,
        None => baseline,
    };

    let mut diff = BaselineDiff::default();
    for (path, base_status) in results_obj {
        let base = base_status.as_str().unwrap_or("");
        let current = report.results.get(path).map(|s| s.as_str());
        if base == "PASS" && current != Some("PASS") {
            diff.regressed.push(path.clone());
        } else if base != "PASS" && current == Some("PASS") {
            diff.improved.push(path.clone());
        }
    }
    diff.improved.sort();
    diff.regressed.sort();

    println!("+{} IMPROVED", diff.improved.len());
    for path in &diff.improved {
        println!("  + {path}");
    }
    println!("-{} REGRESSED", diff.regressed.len());
    for path in &diff.regressed {
        println!("  - {path}");
    }
    Ok(diff)
}

/// Path of a test file relative to the WPT root, `/`-separated on every OS.
pub fn relative_key(path: &Path, wpt_root: &Path) -> String {
    let rel: PathBuf = match path.strip_prefix(wpt_root) {
        Ok(r) => r.to_path_buf(),
        Err(_) => PathBuf::from(path.file_name().unwrap_or(path.as_os_str())),
    };
    rel.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(path: &str, status: TestStatus) -> TestResult {
        TestResult {
            path: path.to_string(),
            kind: "REF".to_string(),
            status,
            detail: String::new(),
        }
    }

    #[test]
    fn builds_summary_and_suites() {
        let results = vec![
            result("ref/a.html", TestStatus::Pass),
            result("ref/b.html", TestStatus::Fail),
            result("att/c.html", TestStatus::Skip),
            result("att/d.html", TestStatus::Pass),
        ];
        let report = build_report(&results);
        assert_eq!(report.summary.total, 4);
        assert_eq!(report.summary.pass, 2);
        assert_eq!(report.summary.fail, 1);
        assert_eq!(report.summary.skip, 1);
        assert!((report.summary.pass_rate - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(report.by_suite["ref"].fail, 1);
        assert_eq!(report.results["att/c.html"], "SKIP");
    }

    #[test]
    fn baseline_diff_detects_regression_and_improvement() {
        let out_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.j2v/wpt-output");
        let _ = fs::create_dir_all(&out_dir);
        let baseline_path = out_dir.join("test-baseline.json");
        let baseline = r#"{"results": {"ref/a.html": "PASS", "ref/b.html": "FAIL"}}"#;
        fs::write(&baseline_path, baseline).expect("write baseline");
        let report = build_report(&[
            result("ref/a.html", TestStatus::Fail),
            result("ref/b.html", TestStatus::Pass),
        ]);
        let diff = check_baseline(&report, &baseline_path).expect("check baseline");
        assert_eq!(diff.regressed, vec!["ref/a.html".to_string()]);
        assert_eq!(diff.improved, vec!["ref/b.html".to_string()]);
        let _ = fs::remove_file(&baseline_path);
    }
}
