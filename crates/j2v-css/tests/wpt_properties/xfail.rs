//! Two-tier `wpt_xfail.json` manifest + triple ratchet.
//!
//! Tier 1 (`implemented`) gaps are tracked per-case in `entries`;
//! Tier 2 (`roadmap`) properties are tracked once per property in
//! `unimplemented_properties` and skipped without counting as passing.
//! The ratchet panics on `FAIL`, `XPASS`, `STALE_XFAIL`,
//! `STALE_ROADMAP` (`stale_roadmap`), and `PROMOTE_ROADMAP_PROPERTY`.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde::Deserialize;

use super::harness::{self, WptCase};

pub const ALLOWED_CATEGORIES: &[&str] = &[
    "unsupported_syntax",
    "intentional_scope",
    "engine_bug",
    "serializer_gap",
];

#[derive(Debug, Clone, Deserialize)]
pub struct XfailEntry {
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct XfailManifest {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub unimplemented_properties: BTreeMap<String, String>,
    #[serde(default)]
    pub entries: BTreeMap<String, XfailEntry>,
}

#[derive(Debug, Default)]
pub struct RatchetReport {
    pub passed: usize,
    pub xfailed: usize,
    pub roadmap_skipped: usize,
    pub failures: Vec<String>,
    pub xpasses: Vec<String>,
    pub stale_xfails: Vec<String>,
    pub stale_roadmap: Vec<String>,
    pub promote_roadmap: Vec<String>,
}

impl RatchetReport {
    pub fn is_clean(&self) -> bool {
        self.failures.is_empty()
            && self.xpasses.is_empty()
            && self.stale_xfails.is_empty()
            && self.stale_roadmap.is_empty()
            && self.promote_roadmap.is_empty()
    }
}

pub fn load_xfail(path: &Path) -> Result<XfailManifest, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn load_default_xfail() -> Result<XfailManifest, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wpt_xfail.json");
    load_xfail(&path)
}

/// Structural validation: schema version, allowed categories, and
/// non-blank reasons in both maps. Returns human-readable errors.
pub fn validate_xfail(manifest: &XfailManifest) -> Vec<String> {
    let mut errors = Vec::new();
    if manifest.schema_version != 1 {
        errors.push(format!(
            "wpt_xfail.json: schema_version {} != 1",
            manifest.schema_version
        ));
    }
    for (id, entry) in &manifest.entries {
        if !ALLOWED_CATEGORIES.contains(&entry.category.as_str()) {
            errors.push(format!(
                "wpt_xfail.json: entry '{id}' has category '{}', expected one of {}",
                entry.category,
                ALLOWED_CATEGORIES.join(", ")
            ));
        }
        if entry.reason.trim().is_empty() {
            errors.push(format!("wpt_xfail.json: entry '{id}' has a blank reason"));
        }
    }
    for (prop, reason) in &manifest.unimplemented_properties {
        if reason.trim().is_empty() {
            errors.push(format!(
                "wpt_xfail.json: unimplemented_properties '{prop}' has a blank reason"
            ));
        }
    }
    errors
}

/// Executes every case under the two-tier rules and collects the
/// ratchet report without panicking (see [`assert_clean`]).
pub fn run_cases<I>(cases: I, manifest: &XfailManifest) -> RatchetReport
where
    I: Iterator<Item = (WptCase, Option<String>)>,
{
    let mut report = RatchetReport::default();

    for error in validate_xfail(manifest) {
        report.failures.push(format!("FAIL: invalid wpt_xfail.json: {error}"));
    }

    // Pre-check roadmap properties against the live Tier-1 set.
    for prop in manifest.unimplemented_properties.keys() {
        if harness::is_implemented_property(prop) {
            report.promote_roadmap.push(format!(
                "PROMOTE_ROADMAP_PROPERTY: '{prop}' is now in KNOWN_CSS_PROPERTIES — remove from unimplemented_properties to activate its WPT tests!"
            ));
        }
    }

    let mut hit_entries: HashSet<String> = HashSet::new();
    let mut hit_roadmap: HashSet<String> = HashSet::new();

    for (case, setup_css) in cases {
        if manifest.unimplemented_properties.contains_key(&case.property) {
            hit_roadmap.insert(case.property.clone());
            report.roadmap_skipped += 1;
            continue;
        }
        if !harness::is_implemented_property(&case.property) {
            report.failures.push(format!(
                "FAIL: '{}' untracked unimplemented property '{}': add to unimplemented_properties or implement in KNOWN_CSS_PROPERTIES",
                case.id, case.property
            ));
            continue;
        }

        let in_entries = manifest.entries.contains_key(&case.id);
        if in_entries {
            hit_entries.insert(case.id.clone());
        }
        match (harness::run_case(&case, setup_css.as_deref()), in_entries) {
            (Ok(()), false) => report.passed += 1,
            (Err(_), true) => report.xfailed += 1,
            (Ok(()), true) => report.xpasses.push(format!(
                "XPASS: '{}' ({}) passes but is listed in wpt_xfail.json entries — remove it",
                case.id, case.property
            )),
            (Err(msg), false) => report.failures.push(format!(
                "FAIL: '{}' ({}): {msg}",
                case.id, case.property
            )),
        }
    }

    for id in manifest.entries.keys() {
        if !hit_entries.contains(id.as_str()) {
            report.stale_xfails.push(id.clone());
        }
    }
    for prop in manifest.unimplemented_properties.keys() {
        if !hit_roadmap.contains(prop.as_str()) {
            report.stale_roadmap.push(prop.clone());
        }
    }

    report
}

/// Panics with a structured report (containing `FAIL`, `XPASS`,
/// `STALE_XFAIL`, `STALE_ROADMAP`, and/or `PROMOTE_ROADMAP_PROPERTY`
/// sections) when the report is not clean.
pub fn assert_clean(report: &RatchetReport) {
    if report.is_clean() {
        return;
    }
    let mut msg = String::from("WPT property ratchet failed:");
    if !report.promote_roadmap.is_empty() {
        msg.push_str("\nPROMOTE_ROADMAP_PROPERTY:");
        for line in &report.promote_roadmap {
            msg.push_str(&format!("\n  {line}"));
        }
    }
    if !report.xpasses.is_empty() {
        msg.push_str("\nXPASS:");
        for line in &report.xpasses {
            msg.push_str(&format!("\n  {line}"));
        }
    }
    if !report.stale_xfails.is_empty() {
        msg.push_str("\nSTALE_XFAIL:");
        for id in &report.stale_xfails {
            msg.push_str(&format!(
                "\n  {id} (listed in entries but never hit — remove it)"
            ));
        }
    }
    if !report.stale_roadmap.is_empty() {
        msg.push_str("\nSTALE_ROADMAP (stale_roadmap):");
        for prop in &report.stale_roadmap {
            msg.push_str(&format!(
                "\n  {prop} (listed in unimplemented_properties but no vector uses it — remove it)"
            ));
        }
    }
    if !report.failures.is_empty() {
        msg.push_str("\nFAIL:");
        for line in &report.failures {
            msg.push_str(&format!("\n  {line}"));
        }
    }
    msg.push_str(&format!(
        "\npassed={} xfailed={} roadmap_skipped={}",
        report.passed, report.xfailed, report.roadmap_skipped
    ));
    panic!("{msg}");
}
