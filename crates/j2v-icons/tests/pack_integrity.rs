use j2v_icons::{count, get, names, resolve_set, resolve_variant, search, sets, suggest, svg, total_aliases, total_icons};

#[test]
fn pack_integrity_counts() {
    assert!(total_icons() >= 100, "expected >=100 icons, got {}", total_icons());
    assert_eq!(sets().len(), 4);
    for s in sets() {
        assert!(count(s.id, None) > 0, "empty set {}", s.id);
    }
}

#[test]
fn lookup_canonical_and_aliases() {
    // canonical
    let icon = get("lucide", "terminal", None).expect("lucide terminal");
    assert_eq!(icon.set, "lucide");
    assert_eq!(icon.name, "terminal");
    // underscore / space / case-insensitive
    let a = get("lucide", "arrow_left", None).expect("arrow_left");
    let b = get("lucide", "ArrowLeft", None).expect("ArrowLeft");
    let c = get("lucide", "arrow left", None).expect("arrow left");
    assert_eq!(a.name, b.name);
    assert_eq!(b.name, c.name);
    // set:name shorthand
    let d = get("lucide", "lucide:terminal", None).expect("shorthand");
    assert_eq!(d.name, "terminal");
    // material variants
    let o = get("material", "terminal", Some("outlined")).expect("outlined");
    let r = get("material", "terminal", Some("rounded")).expect("rounded");
    let s = get("material", "terminal", Some("sharp")).expect("sharp");
    assert_eq!(o.view_box, "0 -960 960 960");
    assert_eq!(r.variant, "rounded");
    assert_eq!(s.variant, "sharp");
    // variant aliases
    let m = resolve_set("md").expect("md alias");
    assert_eq!(m.id, "material");
    let vm = resolve_variant(m, Some("round")).expect("round alias");
    assert_eq!(vm, "rounded");
}

#[test]
fn svg_snapshot_deterministic() {
    let icon = get("lucide", "terminal", None).unwrap();
    let a = svg(&icon, "#22D3EE", Some(2.0));
    let b = svg(&icon, "#22D3EE", Some(2.0));
    assert_eq!(a, b);
    assert!(a.contains("viewBox=\"0 0 24 24\""));
    assert!(a.contains("stroke=\"#22D3EE\""));
    let fill = get("simple", "github", None).unwrap();
    assert_eq!(fill.brand_hex, Some("#181717"));
    let f = svg(&fill, "#181717", None);
    assert!(f.contains("fill=\"#181717\""));
}

#[test]
fn search_and_suggest() {
    let hits = search("terminal", None, None, 10, 0);
    assert!(!hits.is_empty());
    assert!(hits.iter().take(3).any(|h| h.icon.name == "terminal"));
    let gh = search("github", Some("simple"), None, 10, 0);
    assert!(gh.iter().any(|h| h.icon.name == "github"));
    let arrow = search("arrow left", None, None, 10, 0);
    assert!(arrow.iter().any(|h| h.icon.name == "arrow-left"));
    let sug = suggest("lucide", "termnal", 3);
    assert!(sug.iter().any(|s| s == "terminal"), "suggest got {sug:?}");
}

#[test]
fn unknown_gives_suggestions() {
    let err = get("lucide", "termnal", None).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("terminal"), "error should suggest terminal: {msg}");
    let err2 = get("nope", "x", None).unwrap_err();
    assert!(err2.to_string().contains("unknown icon set"));
}

#[test]
fn names_sorted_and_variant_filtered() {
    let all = names("material", None).unwrap();
    assert!(all.windows(2).all(|w| w[0] <= w[1]), "names sorted");
    let outlined = names("material", Some("outlined")).unwrap();
    let rounded = names("material", Some("rounded")).unwrap();
    assert!(!outlined.is_empty() && !rounded.is_empty());
    let _ = total_aliases();
}
