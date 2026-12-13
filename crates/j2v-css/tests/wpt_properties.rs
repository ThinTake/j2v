//! Phase 2: native WPT per-property CSS conformance harness.
//!
//! Loads every module JSON registered in `wpt_vectors/manifest.json`,
//! executes the extracted `valid` / `invalid` / `computed` /
//! `inherited` / `not_inherited` cases for Tier-1 (implemented)
//! properties, skips Tier-2 (roadmap) properties via
//! `wpt_xfail.json`'s `unimplemented_properties`, and enforces the
//! triple ratchet (`XPASS`, `STALE_XFAIL`, `PROMOTE_ROADMAP_PROPERTY`).
//! With the initial empty manifest this suite passes cleanly and the
//! 8 canaries in `wpt_properties::canaries` prove the harness bites.

#[path = "wpt_properties/canaries.rs"]
mod canaries;
#[path = "wpt_properties/harness.rs"]
mod harness;
#[path = "wpt_properties/serializer.rs"]
mod serializer;
#[path = "wpt_properties/xfail.rs"]
mod xfail;

use std::path::Path;

#[test]
fn wpt_properties_all_vectors() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let vectors_dir = root.join("tests").join("wpt_vectors");
    let manifest_path = vectors_dir.join("manifest.json");

    let manifest_text = std::fs::read_to_string(&manifest_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", manifest_path.display()));
    let manifest: harness::Manifest = serde_json::from_str(&manifest_text)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", manifest_path.display()));
    assert_eq!(
        manifest.schema_version, 1,
        "wpt_vectors/manifest.json schema_version must be 1"
    );

    // Every `.json` file on disk in `wpt_vectors/` (except
    // `manifest.json` itself) must be registered in the manifest —
    // unregistered vector files are never silently ignored.
    let mut on_disk: Vec<String> = Vec::new();
    let entries = std::fs::read_dir(&vectors_dir)
        .unwrap_or_else(|e| panic!("failed to list {}: {e}", vectors_dir.display()));
    for entry in entries {
        let entry = entry.expect("wpt_vectors directory entry");
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name != "manifest.json" {
                    on_disk.push(name.to_string());
                }
            }
        }
    }
    on_disk.sort();
    let mut unregistered: Vec<&str> = on_disk
        .iter()
        .map(String::as_str)
        .filter(|name| !manifest.modules.iter().any(|m| m == name))
        .collect();
    assert!(
        unregistered.is_empty(),
        "wpt_vectors/*.json files missing from manifest.json modules: {unregistered:?}"
    );
    unregistered.clear();

    // Load every registered module and flatten its cases (with the
    // owning file's `setup_css` attached).
    let mut cases: Vec<(harness::WptCase, Option<String>)> = Vec::new();
    for module_name in &manifest.modules {
        let module_path = vectors_dir.join(module_name);
        let text = std::fs::read_to_string(&module_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", module_path.display()));
        let module: harness::ModuleFile = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("failed to parse {}: {e}", module_path.display()));
        assert_eq!(
            module.schema_version, 1,
            "{} schema_version must be 1",
            module_path.display()
        );
        for file in module.files {
            for case in file.cases {
                cases.push((case, file.setup_css.clone()));
            }
        }
    }

    let manifest_xfail = xfail::load_default_xfail()
        .unwrap_or_else(|e| panic!("failed to load wpt_xfail.json: {e}"));

    // Structural xfail validation (categories / blank reasons) is
    // enforced inside `run_cases` as report failures.
    let report = xfail::run_cases(cases.into_iter(), &manifest_xfail);
    eprintln!(
        "wpt_properties: passed={} xfailed={} roadmap_skipped={}",
        report.passed, report.xfailed, report.roadmap_skipped
    );

    // Triple ratchet: panics with FAIL / XPASS / STALE_XFAIL /
    // STALE_ROADMAP / PROMOTE_ROADMAP_PROPERTY sections when dirty.
    xfail::assert_clean(&report);
}
