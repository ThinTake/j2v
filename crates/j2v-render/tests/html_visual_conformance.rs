//! HTML Phase 5 visual regression checks: deterministic pixel-verified
//! Skia rendering of the semantic HTML tags promoted in Phases 1-4
//! (sectioning/block text, inline semantics + IFC, UI chrome/disclosure,
//! static form controls) plus the CSS-audit `column-rule` regressions.
//!
//! Assertions are geometric (bounding boxes / region pixel predicates and
//! buffer-equality against explicitly-authored equivalents) rather than
//! golden images, so they stay stable across hosts while still failing
//! if a tag's UA default, marker, or painter stops working.

use j2v_render::{
    render_project_frame, FontRegistry, ImageCache, LottieCache, MathCache, QrMatrixCache,
    RenderContext, SvgCache, VideoCache,
};
use j2v_timeline::resolve_project;
use j2v_types::parse_project_json;

const W: usize = 400;
const H: usize = 300;

fn render_at(nodes: &str, styles: &[&str], time: f64) -> Vec<u8> {
    let styles_json = styles
        .iter()
        .map(|s| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect::<Vec<_>>()
        .join(",");
    let json = format!(
        r##"{{
        "version": "1.0",
        "meta": {{"title": "html visual conformance", "width": {W}, "height": {H}, "fps": 30, "background": "#000000"}},
        "styles": [{styles_json}],
        "scenes": [{{"id": "s1", "duration": "3s", "nodes": [{nodes}]}}]
    }}"##
    );
    let project = parse_project_json(&json).expect("parse project");
    let resolved = resolve_project(&project).expect("resolve project");
    let mut ctx = RenderContext::new(W as i32, H as i32).expect("render context");
    let fonts = FontRegistry::new();
    let images = ImageCache::new();
    let videos = VideoCache::new();
    let lotties = LottieCache::new();
    let svgs = SvgCache::new();
    let qrs = QrMatrixCache::new();
    let maths = MathCache::new();
    let audios = j2v_audio::AudioCache::new();
    render_project_frame(
        &resolved,
        time,
        &mut ctx,
        &fonts,
        &images,
        &videos,
        &lotties,
        &svgs,
        &qrs,
        &audios,
        &maths,
    );
    let info = skia_safe::ImageInfo::new(
        (W as i32, H as i32),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Premul,
        None,
    );
    let mut buffer = vec![0u8; W * H * 4];
    assert!(ctx.surface.read_pixels(&info, &mut buffer, W * 4, (0, 0)));
    buffer
}

fn render(nodes: &str) -> Vec<u8> {
    render_at(nodes, &[], 0.0)
}

fn pixel(buffer: &[u8], x: usize, y: usize) -> (u8, u8, u8) {
    let o = (y * W + x) * 4;
    (buffer[o], buffer[o + 1], buffer[o + 2])
}

fn is_white(p: (u8, u8, u8)) -> bool {
    p.0 > 200 && p.1 > 200 && p.2 > 200
}

fn is_red(p: (u8, u8, u8)) -> bool {
    p.0 > 180 && p.1 < 90 && p.2 < 90
}

fn is_blue(p: (u8, u8, u8)) -> bool {
    p.2 > 180 && p.0 < 90 && p.1 < 90
}

fn is_green(p: (u8, u8, u8)) -> bool {
    p.1 > 180 && p.0 < 90 && p.2 < 90
}

/// Inclusive bbox `(min_x, min_y, max_x, max_y)` + pixel count for matching
/// pixels (whole canvas, or the given sub-region when `region` is passed).
fn bbox_where<F: Fn((u8, u8, u8)) -> bool>(
    buffer: &[u8],
    region: Option<(usize, usize, usize, usize)>,
    pred: F,
) -> Option<(usize, usize, usize, usize, usize)> {
    let (x0, y0, x1, y1) = region.unwrap_or((0, 0, W - 1, H - 1));
    let (mut min_x, mut min_y) = (usize::MAX, usize::MAX);
    let (mut max_x, mut max_y, mut count) = (0usize, 0usize, 0usize);
    for y in y0..=y1.min(H - 1) {
        for x in x0..=x1.min(W - 1) {
            if pred(pixel(buffer, x, y)) {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                count += 1;
            }
        }
    }
    (count > 0).then_some((min_x, min_y, max_x, max_y, count))
}

fn count_where<F: Fn((u8, u8, u8)) -> bool>(
    buffer: &[u8],
    region: Option<(usize, usize, usize, usize)>,
    pred: F,
) -> usize {
    bbox_where(buffer, region, pred).map_or(0, |b| b.4)
}

#[test]
fn pre_blockquote_dd_indentation_and_hr_rule() {
    // <pre> preserves whitespace: the second line keeps its 4-space indent
    // (monospace UA font), unlike a collapsing <p>.
    let pre = r##"{"tag": "pre", "content": "AB\n    CD", "style": {"position": "absolute", "left": 10, "top": 10, "width": 180, "fontSize": "20px", "color": "#ffffff"}}"##;
    let buf = render(pre);
    let first = bbox_where(&buf, Some((0, 10, 199, 33)), is_white).expect("pre line 1 paints");
    let second = bbox_where(&buf, Some((0, 34, 199, 99)), is_white).expect("pre line 2 paints");
    assert!(
        second.0 as i32 - first.0 as i32 >= 24,
        "<pre> second line must keep its indent: first {first:?}, second {second:?}"
    );
    let para = r##"{"tag": "p", "content": "AB\n    CD", "style": {"position": "absolute", "left": 10, "top": 10, "width": 180, "fontSize": "20px", "color": "#ffffff"}}"##;
    let collapsed = bbox_where(&render(para), Some((0, 34, 199, 99)), is_white);
    assert!(
        collapsed.map_or(true, |c| c.0 < second.0),
        "<p> must collapse the indent that <pre> preserves (pre second line {second:?}, p {collapsed:?})"
    );

    // <blockquote> / <dd> UA sheet: 40px inline-start margin when unset.
    let bq = r##"{"tag": "blockquote", "content": "HELLO", "style": {"position": "absolute", "left": 10, "top": 70, "width": 180, "fontSize": "16px", "color": "#ffffff"}}"##;
    let bq_ink = bbox_where(&render(bq), Some((0, 60, 399, 120)), is_white).expect("blockquote text paints");
    assert!(bq_ink.0 >= 46, "blockquote 40px UA margin indents text, got {bq_ink:?}");
    let plain = r##"{"tag": "div", "content": "HELLO", "style": {"position": "absolute", "left": 10, "top": 70, "width": 180, "fontSize": "16px", "color": "#ffffff"}}"##;
    let plain_ink = bbox_where(&render(plain), Some((0, 60, 399, 120)), is_white).expect("plain text paints");
    assert!(plain_ink.0 < 30, "plain div has no UA indent, got {plain_ink:?}");

    let dd_doc = r##"{"tag": "div", "style": {"position": "absolute", "left": 10, "top": 110, "width": 180}, "children": [{"tag": "dd", "content": "HELLO", "style": {"fontSize": "16px", "color": "#ffffff"}}]}"##;
    let dd_ink = bbox_where(&render(dd_doc), Some((0, 100, 399, 160)), is_white).expect("dd text paints");
    assert!(dd_ink.0 >= 46, "dd 40px UA margin-start indents text, got {dd_ink:?}");

    // Bare <hr>: UA 100% x 1px rule painted in the authored `color`.
    let hr = r##"{"tag": "hr", "style": {"position": "absolute", "left": 10, "top": 150, "width": 180, "color": "#ff0000"}}"##;
    let rule = bbox_where(&render(hr), Some((0, 140, 399, 200)), is_red).expect("hr paints a red rule");
    assert!(rule.2 - rule.0 > 150, "hr rule spans the box width, got {rule:?}");
    assert!(rule.3 - rule.1 <= 2, "hr rule is ~1px tall, got {rule:?}");
}

#[test]
fn ol_reversed_start_type_and_li_value_markers() {
    let list = |attrs: &str, lis: &str, extra: &str| {
        format!(
            r##"{{"tag": "ol", "attrs": {{{attrs}}}, "style": {{"position": "absolute", "left": 10, "top": 10, "width": 180, "color": "#ffffff", "fontSize": "16px"{extra}}},
                "children": [{lis}]}}"##
        )
    };
    let items = |n: usize| {
        (0..n)
            .map(|_| r##"{"tag": "li", "content": "Item"}"##.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let literal = |texts: &[&str]| {
        texts
            .iter()
            .map(|t| format!(r##"{{"tag": "li", "content": "{t} Item"}}"##))
            .collect::<Vec<_>>()
            .join(",")
    };
    let none = ", \"listStyleType\": \"none\"";

    // reversed: 3 items number 3, 2, 1 â€” pixel-identical to literal text.
    assert_eq!(
        render(&list(r#""reversed": true"#, &items(3), "")),
        render(&list("", &literal(&["3.", "2.", "1."]), none)),
        "reversed <ol> must number 3/2/1"
    );
    // start="5": numbers 5, 6, 7.
    assert_eq!(
        render(&list(r#""start": 5"#, &items(3), "")),
        render(&list("", &literal(&["5.", "6.", "7."]), none)),
        "start=5 must seed the counter at 5"
    );
    // type="A": upper-alpha markers A, B, C.
    assert_eq!(
        render(&list(r#""type": "A""#, &items(3), "")),
        render(&list("", &literal(&["A.", "B.", "C."]), none)),
        "type=A must use upper-alpha markers"
    );
    // <li value="10"> resets the counter; following items step from it.
    let valued = r##"{"tag": "li", "content": "Item"},{"tag": "li", "attrs": {"value": 10}, "content": "Item"},{"tag": "li", "content": "Item"}"##;
    assert_eq!(
        render(&list("", valued, "")),
        render(&list("", &literal(&["1.", "10.", "11."]), none)),
        "li value=10 must show 10. and step to 11."
    );
}

#[test]
fn inline_semantics_flow_in_one_ifc_paragraph() {
    let semantic = r##"{"tag": "p", "style": {"position": "absolute", "left": 10, "top": 10, "width": 380, "fontSize": "14px", "color": "#ffffff"}, "children": [
        {"tag": "b", "content": "BOLD "},
        {"tag": "i", "content": "ital "},
        {"tag": "u", "content": "under "},
        {"tag": "s", "content": "strike "},
        {"tag": "code", "content": "code "},
        {"tag": "mark", "content": "mark "},
        {"tag": "sub", "content": "2"},
        {"tag": "sup", "content": "2 "},
        {"tag": "q", "content": "quote "},
        {"tag": "bdo", "attrs": {"dir": "rtl"}, "content": "abc "},
        {"tag": "del", "content": "del "},
        {"tag": "ins", "content": "ins"},
        {"tag": "br"},
        {"tag": "span", "content": "next line"}
    ]}"##;
    let buf = render(semantic);

    // <mark> UA highlight paints behind its run inside the shared paragraph.
    let yellow = count_where(&buf, None, |p| p.0 > 200 && p.1 > 200 && p.2 < 90);
    assert!(yellow > 20, "<mark> must paint its yellow UA background in IFC, got {yellow} px");

    // <br> breaks the paragraph: "next line" ink lands on a second line at
    // the left edge, well below the first line.
    let first = bbox_where(&buf, Some((0, 10, 399, 34)), is_white).expect("first IFC line paints");
    let second = bbox_where(&buf, Some((0, 35, 399, 120)), is_white).expect("line after <br> paints");
    assert!(second.0 < 40, "text after <br> restarts at the left edge, got second line {second:?} (first {first:?})");

    // The same words as plain spans (no semantics, no <br>) must rasterize
    // differently: bold/italic/decorations/quotes/shifts all contribute ink.
    let plain = r##"{"tag": "p", "style": {"position": "absolute", "left": 10, "top": 10, "width": 380, "fontSize": "14px", "color": "#ffffff"}, "children": [
        {"tag": "span", "content": "BOLD ital under strike code mark 22quote abc del ins next line"}
    ]}"##;
    let plain_buf = render(plain);
    assert_ne!(buf, plain_buf, "semantic inline tags must change the raster vs plain spans");
    // The demarcating edits (<u>/<s>/<del>/<ins>) contribute their own
    // decoration pixels: swapping just those four tags for plain spans
    // (keeping <b>/<i>/<code>/<mark>/<q>/<bdo>/<br>) still changes the raster.
    let undecorated = r##"{"tag": "p", "style": {"position": "absolute", "left": 10, "top": 10, "width": 380, "fontSize": "14px", "color": "#ffffff"}, "children": [
        {"tag": "b", "content": "BOLD "},
        {"tag": "i", "content": "ital "},
        {"tag": "span", "content": "under "},
        {"tag": "span", "content": "strike "},
        {"tag": "code", "content": "code "},
        {"tag": "mark", "content": "mark "},
        {"tag": "sub", "content": "2"},
        {"tag": "sup", "content": "2 "},
        {"tag": "q", "content": "quote "},
        {"tag": "bdo", "attrs": {"dir": "rtl"}, "content": "abc "},
        {"tag": "span", "content": "del "},
        {"tag": "span", "content": "ins"},
        {"tag": "br"},
        {"tag": "span", "content": "next line"}
    ]}"##;
    assert_ne!(buf, render(undecorated), "<u>/<s>/<del>/<ins> UA decorations must paint pixels");
}

#[test]
fn button_fieldset_legend_cutout_and_meter_bands() {
    // <button> UA chrome: #efefef fill + 1px border only when unstyled;
    // disabled dims the whole box to half opacity over the black canvas.
    let button = |attrs: &str| {
        format!(
            r##"{{"tag": "button", "attrs": {{{attrs}}}, "content": "Go", "style": {{"position": "absolute", "left": 10, "top": 10, "width": 120, "height": 36, "fontSize": "16px", "color": "#000000"}}}}"##
        )
    };
    let enabled = render(&button(""));
    let p = pixel(&enabled, 16, 28);
    assert!(p.0 > 200 && p.1 > 200 && p.2 > 200, "button UA fill at left padding, got {p:?}");
    let disabled = render(&button(r#""disabled": true"#));
    let d = pixel(&disabled, 16, 28);
    assert!(d.0 + 40 < p.0, "disabled button must dim: enabled {p:?}, disabled {d:?}");

    // <fieldset> + <legend>: the top border is cut behind the legend box.
    let fs = r##"{"tag": "fieldset", "style": {"position": "absolute", "left": 10, "top": 40, "width": 180, "height": 80, "fontSize": "16px", "color": "#ffffff"}, "children": [
        {"tag": "legend", "content": "Legend"},
        {"tag": "p", "content": "Body"}
    ]}"##;
    let buf = render(fs);
    // The UA border is #c0c0c0 (all channels ~192). Compare against the
    // same fieldset without a <legend>: its top border row is a solid grey
    // run. With a legend, the border must survive on both ends of that row
    // but be cut (bar glyph antialiasing) behind the legend span.
    let is_border_grey = |p: (u8, u8, u8)| {
        (150..=220).contains(&p.0) && (p.0 as i32 - p.1 as i32).abs() <= 12 && (p.1 as i32 - p.2 as i32).abs() <= 12
    };
    let fs_no_legend = r##"{"tag": "fieldset", "style": {"position": "absolute", "left": 10, "top": 40, "width": 180, "height": 80, "fontSize": "16px", "color": "#ffffff"}, "children": [
        {"tag": "p", "content": "Body"}
    ]}"##;
    let plain = render(fs_no_legend);
    let top_row = (30..60usize)
        .max_by_key(|&y| count_where(&plain, Some((0, y, 399, y)), is_border_grey))
        .expect("border row search");
    let plain_grey = count_where(&plain, Some((0, top_row, 399, top_row)), is_border_grey);
    assert!(plain_grey > 100, "legend-less fieldset top border is a solid run, got {plain_grey} px at y={top_row}");
    let left_seg = count_where(&buf, Some((0, top_row, 24, top_row)), is_border_grey);
    let right_seg = count_where(&buf, Some((195, top_row, 399, top_row)), is_border_grey);
    assert!(left_seg > 3, "top border left of the legend must survive, got {left_seg} px");
    assert!(right_seg > 3, "top border right of the legend must survive, got {right_seg} px");
    let mid_with = count_where(&buf, Some((30, top_row, 95, top_row)), is_border_grey);
    let mid_without = count_where(&plain, Some((30, top_row, 95, top_row)), is_border_grey);
    assert!(
        mid_without > mid_with + 20,
        "top border behind the legend must be cut: without={mid_without} grey px, with={mid_with} (row y={top_row})"
    );

    // <meter>: optimum band green, one band away amber, two bands red.
    let meter = |attrs: &str, top: u32| {
        format!(
            r##"{{"tag": "meter", "attrs": {{{attrs}}}, "style": {{"position": "absolute", "left": 10, "top": {top}, "width": 140, "height": 16}}}}"##
        )
    };
    let green = render(&meter(r#""value": 0.5"#, 120));
    let p = pixel(&green, 40, 128);
    assert!(p.1 > 150 && p.0 < 120 && p.2 < 120, "meter optimum band is green, got {p:?}");
    let amber = render(&meter(r#""value": 0.5, "low": 0.2, "high": 0.8, "optimum": 0.1"#, 120));
    let p = pixel(&amber, 40, 128);
    assert!(p.0 > 180 && p.1 > 100 && p.2 < 100, "meter one band away is amber, got {p:?}");
    let red = render(&meter(r#""value": 0.9, "low": 0.2, "high": 0.8, "optimum": 0.1"#, 120));
    let p = pixel(&red, 40, 128);
    assert!(p.0 > 180 && p.1 < 110 && p.2 < 110, "meter two bands away is red, got {p:?}");
}

#[test]
fn details_and_dialog_open_vs_closed() {
    let details = |attrs: &str| {
        format!(
            r##"{{"tag": "details", "attrs": {{{attrs}}}, "style": {{"position": "absolute", "left": 10, "top": 10, "width": 180, "fontSize": "16px", "color": "#ffffff"}}, "children": [
                {{"tag": "summary", "content": "More"}},
                {{"tag": "p", "content": "HiddenBody"}}
            ]}}"##
        )
    };
    let closed = render(&details(""));
    let open = render(&details(r#""open": true"#));
    assert!(count_where(&closed, Some((0, 10, 199, 40)), is_white) > 10, "closed details still shows <summary>");
    // Everything below the closed box's ink is the revealed body region.
    let closed_ink = bbox_where(&closed, None, is_white).expect("closed details shows summary ink");
    let below = Some((0, closed_ink.3 + 3, 399, 150));
    assert_eq!(count_where(&closed, below, is_white), 0, "closed details hides non-summary children");
    assert!(
        count_where(&open, below, is_white) > 30,
        "open details reveals its body below the summary (closed ink {closed_ink:?})"
    );
    assert_ne!(closed, open);

    let dialog = |attrs: &str| {
        format!(
            r##"{{"tag": "dialog", "attrs": {{{attrs}}}, "content": "Modal", "style": {{"position": "absolute", "left": 10, "top": 160, "width": 180, "fontSize": "16px", "color": "#000000"}}}}"##
        )
    };
    let closed = render(&dialog(""));
    assert_eq!(
        count_where(&closed, Some((0, 155, 399, 260)), is_white),
        0,
        "closed dialog paints nothing (display:none semantics)"
    );
    let open = render(&dialog(r#""open": true"#));
    let p = pixel(&open, 180, 176);
    assert!(p.0 > 240 && p.1 > 240 && p.2 > 240, "open dialog paints its white UA box, got {p:?}");
    assert!(
        count_where(&open, Some((10, 160, 190, 230)), |q| q.0 < 60 && q.1 < 60 && q.2 < 60) > 10,
        "open dialog paints its text inside the box"
    );
}

#[test]
fn static_form_controls_paint_from_attrs() {
    let input = |attrs: &str, extra: &str| {
        format!(
            r##"{{"tag": "input", "attrs": {{{attrs}}}, "style": {{"position": "absolute", "left": 10, "top": 10, "width": 180, "height": 32{extra}}}}}"##
        )
    };
    // type=text: white fill box with dark value ink inside.
    let text = render(&input(r#""type": "text", "value": "Hello""#, ""));
    let p = pixel(&text, 185, 26);
    assert!(p.0 > 240 && p.1 > 240 && p.2 > 240, "text input fill is white, got {p:?}");
    assert!(
        count_where(&text, Some((10, 10, 190, 42)), |q| q.0 < 80 && q.1 < 80 && q.2 < 80) > 20,
        "text input paints its value"
    );
    // type=password: value is bullet-masked, so the raster differs from the
    // same value typed in plain text (and still paints ink).
    let password = render(&input(r#""type": "password", "value": "Hello""#, ""));
    assert_ne!(password, text, "password masking must change the raster");
    assert!(
        count_where(&password, Some((10, 10, 190, 42)), |q| q.0 < 80 && q.1 < 80 && q.2 < 80) > 5,
        "password input paints masked bullets"
    );

    // checkbox / radio: checked paints the accent (#2563eb), unchecked not.
    let is_accent = |q: (u8, u8, u8)| q.2 > 180 && q.0 < 120 && (60..170).contains(&q.1);
    let checked_box = r##"{"tag": "input", "attrs": {"type": "checkbox", "checked": true}, "style": {"position": "absolute", "left": 10, "top": 60, "width": 16, "height": 16}}"##;
    assert!(count_where(&render(checked_box), Some((0, 50, 60, 90)), is_accent) > 5, "checked checkbox paints accent tick");
    let unchecked_box = r##"{"tag": "input", "attrs": {"type": "checkbox"}, "style": {"position": "absolute", "left": 10, "top": 60, "width": 16, "height": 16}}"##;
    assert_eq!(count_where(&render(unchecked_box), Some((0, 50, 60, 90)), is_accent), 0, "unchecked checkbox has no accent");

    let checked_radio = r##"{"tag": "input", "attrs": {"type": "radio", "checked": true}, "style": {"position": "absolute", "left": 10, "top": 90, "width": 16, "height": 16}}"##;
    assert!(count_where(&render(checked_radio), Some((0, 80, 60, 120)), is_accent) > 3, "checked radio paints accent dot");
    let unchecked_radio = r##"{"tag": "input", "attrs": {"type": "radio"}, "style": {"position": "absolute", "left": 10, "top": 90, "width": 16, "height": 16}}"##;
    assert_eq!(count_where(&render(unchecked_radio), Some((0, 80, 60, 120)), is_accent), 0, "unchecked radio has no accent");

    // type=range: the filled (accent) portion grows with value.
    let range = |value: u32| {
        render(&format!(
            r##"{{"tag": "input", "attrs": {{"type": "range", "value": {value}}}, "style": {{"position": "absolute", "left": 10, "top": 120, "width": 140, "height": 20}}}}"##
        ))
    };
    let low = bbox_where(&range(25), Some((0, 110, 399, 150)), is_accent).expect("range accent paints");
    let high = bbox_where(&range(75), Some((0, 110, 399, 150)), is_accent).expect("range accent paints");
    assert!(high.2 > low.2 + 30, "range fill must grow with value: low {low:?}, high {high:?}");

    // type=color: the swatch takes the parsed value color.
    let color = r##"{"tag": "input", "attrs": {"type": "color", "value": "#ff0000"}, "style": {"position": "absolute", "left": 10, "top": 150, "width": 44, "height": 24}}"##;
    let p = pixel(&render(color), 32, 162);
    assert!(is_red(p), "color input swatch is the value color, got {p:?}");

    // <textarea>: white box + dark text ink.
    let ta = r##"{"tag": "textarea", "content": "Hello", "style": {"position": "absolute", "left": 10, "top": 185, "width": 180, "height": 64, "fontSize": "16px"}}"##;
    let buf = render(ta);
    let p = pixel(&buf, 185, 240);
    assert!(p.0 > 240 && p.1 > 240 && p.2 > 240, "textarea fill is white, got {p:?}");
    assert!(
        count_where(&buf, Some((10, 185, 190, 249)), |q| q.0 < 80 && q.1 < 80 && q.2 < 80) > 20,
        "textarea paints its content"
    );

    // <select>: <option selected> inside <optgroup> wins over first option.
    let select = |children: &str| {
        format!(
            r##"{{"tag": "select", "style": {{"position": "absolute", "left": 10, "top": 260, "width": 180, "height": 32, "fontSize": "16px"}}, "children": [{children}]}}"##
        )
    };
    let grouped = r##"{"tag": "option", "content": "Apple"},{"tag": "optgroup", "attrs": {"label": "Fruit"}, "children": [{"tag": "option", "attrs": {"selected": true}, "content": "Banana"}]}"##;
    let picked = render(&select(grouped));
    let first_is_banana = r##"{"tag": "option", "attrs": {"selected": true}, "content": "Banana"},{"tag": "option", "content": "Apple"}"##;
    assert_eq!(picked, render(&select(first_is_banana)), "select must display the option marked selected (inside optgroup)");

    // <output>: inline-level result text (attrs.value) joins the paragraph.
    let with_output = r##"{"tag": "p", "style": {"position": "absolute", "left": 10, "top": 10, "width": 380, "fontSize": "16px", "color": "#ffffff"}, "children": [
        {"tag": "span", "content": "Val "},
        {"tag": "output", "attrs": {"value": "42"}}
    ]}"##;
    let without = r##"{"tag": "p", "style": {"position": "absolute", "left": 10, "top": 10, "width": 380, "fontSize": "16px", "color": "#ffffff"}, "children": [
        {"tag": "span", "content": "Val "}
    ]}"##;
    let a = bbox_where(&render(with_output), None, is_white).expect("output paints");
    let b = bbox_where(&render(without), None, is_white).expect("label paints");
    assert!(a.2 > b.2 + 8, "output value extends the line: with {a:?}, without {b:?}");
}

#[test]
fn column_rule_keyframes_and_span_rule_clipping() {
    // @keyframes animating ONLY column-rule-color/width must visibly move
    // pixels in the gap between columns.
    let styles = [
        ".cols { column-count: 2; column-gap: 20px; column-rule-style: solid; animation: rulepulse 2s linear both; } \
         @keyframes rulepulse { from { column-rule-color: #ff0000; column-rule-width: 1px; } to { column-rule-color: #0000ff; column-rule-width: 5px; } }",
    ];
    let node = r##"{"tag": "div", "attrs": {"class": "cols"}, "style": {"position": "absolute", "left": 10, "top": 10, "width": 180, "height": 80},
        "children": [
            {"tag": "div", "style": {"height": "30px", "backgroundColor": "#ffffff"}},
            {"tag": "div", "style": {"height": "30px", "backgroundColor": "#0000ff"}}
        ]}"##;
    let at_start = render_at(node, &styles, 0.0);
    let at_end = render_at(node, &styles, 2.0);
    // A 1px rule centred in the gap antialiases to ~50% on each scanline,
    // so the predicates accept red/blue-dominant pixels, not just pure ones.
    let red_soft = |p: (u8, u8, u8)| p.0 > 90 && p.0 > p.1 + 40 && p.0 > p.2 + 40;
    let blue_soft = |p: (u8, u8, u8)| p.2 > 90 && p.2 > p.0 + 40 && p.2 > p.1 + 40;
    let gap = Some((92, 10, 108, 89));
    let p = pixel(&at_start, 100, 50);
    assert!(red_soft(p), "column-rule starts red at t=0, got {p:?}");
    let p = pixel(&at_end, 100, 50);
    assert!(blue_soft(p), "column-rule ends blue at t=2, got {p:?}");
    let start_red = count_where(&at_start, gap, red_soft);
    let end_blue = count_where(&at_end, gap, blue_soft);
    assert!(start_red > 30, "rule paints at t=0, got {start_red} red px");
    assert!(end_blue > start_red * 2, "5px rule at t=2 must be wider than 1px at t=0: start={start_red}, end={end_blue}");
    assert_ne!(at_start, at_end);

    // column-span: all breaks the vertical rule segments around the spanner.
    let spanner = r##"{"tag": "div", "style": {"position": "absolute", "left": 10, "top": 10, "width": 180, "height": 90, "columnCount": "2", "columnGap": "20px", "columnRuleWidth": "2px", "columnRuleStyle": "solid", "columnRuleColor": "#ff0000"},
        "children": [
            {"tag": "div", "style": {"height": "30px", "backgroundColor": "#ffffff"}},
            {"tag": "div", "style": {"height": "20px", "backgroundColor": "#00ff00", "columnSpan": "all"}},
            {"tag": "div", "style": {"height": "30px", "backgroundColor": "#0000ff"}}
        ]}"##;
    let buf = render(spanner);
    let green = bbox_where(&buf, None, is_green).expect("spanner paints");
    let through = count_where(&buf, Some((97, green.1 + 2, 103, green.3.saturating_sub(2))), red_soft);
    assert_eq!(through, 0, "column-rule must not paint through the spanner band (spanner {green:?})");
    let above = count_where(&buf, Some((97, 10, 103, green.1.saturating_sub(2))), red_soft);
    let below = count_where(&buf, Some((97, green.3 + 2, 103, 99)), red_soft);
    assert!(above > 3, "rule paints above the spanner, got {above} px (spanner {green:?})");
    assert!(below > 3, "rule paints below the spanner, got {below} px (spanner {green:?})");
}
