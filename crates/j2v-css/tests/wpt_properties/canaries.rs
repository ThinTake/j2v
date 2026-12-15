//! Mandatory `#[should_panic]` canaries proving the harness and the
//! triple ratchet genuinely catch broken inputs. If any evaluator
//! silently accepts a bad case, its canary fails loudly.

use std::collections::BTreeMap;

use super::harness::{self, WptCase};
use super::xfail::{self, XfailEntry, XfailManifest};

#[test]
#[should_panic]
fn canary_valid_must_fail_on_garbage_value() {
    // If `check_valid` wrongly accepts garbage, `expect` never panics
    // and this `#[should_panic]` canary fails loudly.
    harness::check_valid(
        "opacity",
        "definitely-not-a-number",
        &["definitely-not-a-number".to_string()],
        None,
    )
    .expect("canary: check_valid must fail on a garbage value");
}

#[test]
#[should_panic]
fn canary_invalid_must_fail_on_valid_value() {
    harness::check_invalid("opacity", "0.5")
        .expect("canary: check_invalid must fail on a valid value");
}

#[test]
#[should_panic]
fn canary_computed_must_fail_on_wrong_expected() {
    harness::check_computed("opacity", "0.5", &["0.9".to_string()], None)
        .expect("canary: check_computed must fail on a wrong expected value");
}

#[test]
#[should_panic(expected = "expected inherited")]
fn canary_inherited_must_fail_on_non_inherited_property() {
    // `opacity` is not inherited: #target must not take the container's
    // value, so asserting inheritance has to fail on the inheritance check.
    harness::check_inherited("opacity", "1", "0.5", None)
        .expect("canary: check_inherited must fail for non-inherited 'opacity'");
}

#[test]
#[should_panic(expected = "property must not inherit")]
fn canary_not_inherited_must_fail_on_inherited_property() {
    // `color` IS inherited: #target takes the container's red, so
    // asserting non-inheritance has to fail (panic via expect).
    harness::check_not_inherited("color", "rgb(0, 0, 0)", "rgb(255, 0, 0)", None)
        .expect("canary: check_not_inherited must fail for inherited 'color'");
}

fn canary_entry() -> XfailEntry {
    XfailEntry {
        category: "engine_bug".to_string(),
        reason: "canary".to_string(),
    }
}

fn canary_manifest(entries: BTreeMap<String, XfailEntry>) -> XfailManifest {
    XfailManifest {
        schema_version: 1,
        unimplemented_properties: BTreeMap::new(),
        entries,
    }
}

#[test]
#[should_panic(expected = "XPASS")]
fn canary_xfail_ratchet_must_panic_on_xpass() {
    // The case passes, but its id is (incorrectly) listed in entries:
    // the XPASS ratchet must panic until the entry is removed.
    let mut entries = BTreeMap::new();
    entries.insert("canary-valid".to_string(), canary_entry());
    let manifest = canary_manifest(entries);
    let case = WptCase {
        id: "canary-valid".to_string(),
        kind: "valid".to_string(),
        property: "opacity".to_string(),
        tier: Some("implemented".to_string()),
        value: Some("0.5".to_string()),
        expected: Some(vec!["0.5".to_string()]),
        initial: None,
    };
    let report = xfail::run_cases(std::iter::once((case, None)), &manifest);
    xfail::assert_clean(&report);
}

#[test]
#[should_panic(expected = "STALE_XFAIL")]
fn canary_xfail_ratchet_must_panic_on_stale_entry() {
    // The entry's id is never hit by any case: stale ratchet must panic.
    let mut entries = BTreeMap::new();
    entries.insert("canary-no-such-case".to_string(), canary_entry());
    let manifest = canary_manifest(entries);
    let report = xfail::run_cases(std::iter::empty(), &manifest);
    xfail::assert_clean(&report);
}

#[test]
#[should_panic(expected = "PROMOTE_ROADMAP_PROPERTY")]
fn canary_roadmap_ratchet_must_panic_when_implemented_property_listed_unimplemented() {
    // `opacity` IS in KNOWN_CSS_PROPERTIES, so listing it as a roadmap
    // (unimplemented) property must trigger PROMOTE_ROADMAP_PROPERTY.
    let mut unimplemented = BTreeMap::new();
    unimplemented.insert("opacity".to_string(), "canary roadmap entry".to_string());
    let manifest = XfailManifest {
        schema_version: 1,
        unimplemented_properties: unimplemented,
        entries: BTreeMap::new(),
    };
    let report = xfail::run_cases(std::iter::empty(), &manifest);
    xfail::assert_clean(&report);
}
