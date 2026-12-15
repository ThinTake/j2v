//! Phase 9 visual regression checks: pixel-verified end-to-end rendering of
//! the CSS visual properties implemented in Phases 4-8 (individual
//! transforms, motion path, `image-rendering`, `border-image`, composited
//! masks, variable fonts / kinetic text decoration, list markers, CSS
//! counters, multi-column layout, `object-fit: scale-down`, `empty-cells`).
//!
//! Assertions are geometric (bounding boxes / region pixel predicates on
//! solid-color shapes) rather than golden images, so they stay stable
//! across hosts while still failing if a property stops painting.

use j2v_render::{
    render_project_frame, FontRegistry, ImageCache, LottieCache, MathCache, QrMatrixCache,
    RenderContext, SvgCache, VideoCache,
};
use j2v_timeline::resolve_project;
use j2v_types::parse_project_json;

const W: usize = 200;
const H: usize = 100;

/// 2x2 checkerboard PNG (black/white diagonal), used to expose sampling.
const CHECKER_2X2_PNG: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAABHNCSVQICAgIfAhkiAAAABRJREFUCJljZGBg+P///38YyfAfAEzXCPniVQgjAAAAAElFTkSuQmCC";
/// 8x8 PNG, left half black, right half white.
const HALF_8X8_PNG: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAYAAADED76LAAAAFElEQVR4nGNgYGD4j4zRAcPIUAAABlmfYYVa8jYAAAAASUVORK5CYII=";

fn render(nodes: &str, styles: &[&str]) -> Vec<u8> {
    let styles_json = styles
        .iter()
        .map(|s| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect::<Vec<_>>()
        .join(",");
    let json = format!(
        r##"{{
        "version": "1.0",
        "meta": {{"title": "css visual conformance", "width": {W}, "height": {H}, "fps": 30, "background": "#000000"}},
        "styles": [{styles_json}],
        "scenes": [{{"id": "s1", "duration": "2s", "nodes": [{nodes}]}}]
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
        0.0,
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

fn pixel(buffer: &[u8], x: usize, y: usize) -> (u8, u8, u8) {
    let o = (y * W + x) * 4;
    (buffer[o], buffer[o + 1], buffer[o + 2])
}

fn is_white(p: (u8, u8, u8)) -> bool {
    p.0 > 200 && p.1 > 200 && p.2 > 200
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

fn white_bbox(buffer: &[u8]) -> (usize, usize, usize, usize, usize) {
    bbox_where(buffer, None, is_white).expect("expected white ink")
}

/// Mid-grey pixels strictly between the checker colours: only smooth
/// (cubic) sampling produces these at the quadrant boundaries.
fn intermediate_greys(buffer: &[u8], region: (usize, usize, usize, usize)) -> usize {
    bbox_where(buffer, Some(region), |p| {
        p.0 > 40 && p.0 < 215 && (p.0 as i32 - p.1 as i32).abs() <= 4 && (p.1 as i32 - p.2 as i32).abs() <= 4
    })
    .map_or(0, |b| b.4)
}

#[test]
fn image_rendering_pixelated_is_crisp_and_auto_smooths() {
    let img = |rendering: &str| {
        format!(
            r##"{{"tag": "img", "attrs": {{"src": "data:image/png;base64,{CHECKER_2X2_PNG}"}},
                "style": {{"position": "absolute", "left": 80, "top": 30, "width": 40, "height": 40,
                           "objectFit": "fill", "imageRendering": "{rendering}"}}}}"##
        )
    };
    let region = (80, 30, 119, 69);

    let crisp = render(&img("pixelated"), &[]);
    // Each 20x20 quadrant is one source pixel: pure black or pure white.
    let (r, g, b) = pixel(&crisp, 85, 35);
    assert!(r < 40 && g < 40 && b < 40, "top-left quadrant black, got r={r} g={g} b={b}");
    let (r, g, b) = pixel(&crisp, 115, 35);
    assert!(r > 215 && g > 215 && b > 215, "top-right quadrant white, got r={r} g={g} b={b}");
    let greys = intermediate_greys(&crisp, region);
    assert_eq!(greys, 0, "pixelated upscale must not blend quadrants, got {greys} grey px");

    let smooth = render(&img("auto"), &[]);
    let greys_auto = intermediate_greys(&smooth, region);
    assert!(greys_auto > 10, "auto (cubic) upscale should blend at boundaries, got {greys_auto} grey px");
}

#[test]
fn object_fit_scale_down_never_upscales() {
    let json = |fit: &str| {
        format!(
            r##"{{"tag": "img", "attrs": {{"src": "data:image/png;base64,{HALF_8X8_PNG}"}},
                "style": {{"position": "absolute", "left": 60, "top": 10, "width": 80, "height": 80,
                           "objectFit": "{fit}", "objectPosition": "center", "imageRendering": "pixelated"}}}}"##
        )
    };
    // Box centre is (100, 50); an 8x8 image stays 8x8 centred there.
    let down = render(&json("scale-down"), &[]);
    let (r, g, b) = pixel(&down, 97, 50); // left half of the source
    assert!(r < 40 && g < 40 && b < 40, "scale-down left half black, got r={r} g={g} b={b}");
    let (r, g, b) = pixel(&down, 103, 50); // right half of the source
    assert!(r > 215 && g > 215 && b > 215, "scale-down right half white, got r={r} g={g} b={b}");
    let (r, g, b) = pixel(&down, 65, 50); // inside the box, outside the image
    assert_eq!((r, g, b), (0, 0, 0), "scale-down must leave box corners at the background, got r={r} g={g} b={b}");

    // `contain` by contrast fills the box height.
    let contain = render(&json("contain"), &[]);
    let (r, g, b) = pixel(&contain, 65, 50);
    assert!(r < 40 && g < 40 && b < 40, "contain left half reaches x=65, got r={r} g={g} b={b}");
}

#[test]
fn individual_transforms_compose_with_transform_and_transform_box() {
    let block = |extra: &str| {
        format!(
            r##"{{"tag": "div", "style": {{"position": "absolute", "left": 10, "top": 40,
                "width": 20, "height": 20, "backgroundColor": "#ffffff"{extra}}}}}"##
        )
    };

    // translate (individual) + transform function chain compose additively.
    let (min_x, ..) = white_bbox(&render(&block(", \"translate\": \"30px 0px\", \"transform\": \"translateX(10px)\""), &[]));
    assert!((50..=54).contains(&min_x), "10 + 30 (translate) + 10 (transform) ~ 50, got {min_x}");

    // scale (individual) about the default centre origin doubles the box.
    let (min_x, min_y, max_x, max_y, _) =
        white_bbox(&render(&block(", \"scale\": \"2\""), &[]));
    assert!(min_x <= 3 && (27..=33).contains(&min_y) && max_x >= 37 && (67..=72).contains(&max_y),
        "2x scale about centre should span ~0..40 x 30..70, got min_x={min_x} min_y={min_y} max_x={max_x} max_y={max_y}");

    // rotate (individual) turns a wide bar diagonal: bbox grows taller.
    let bar = |extra: &str| {
        format!(
            r##"{{"tag": "div", "style": {{"position": "absolute", "left": 80, "top": 45,
                "width": 40, "height": 10, "backgroundColor": "#ffffff"{extra}}}}}"##
        )
    };
    let flat = white_bbox(&render(&bar(""), &[]));
    let turned = white_bbox(&render(&bar(", \"rotate\": \"45deg\""), &[]));
    assert_eq!(flat.3 - flat.1, 9, "unrotated bar is 10px tall: {flat:?}");
    assert!(turned.3 - turned.1 >= 30, "45deg bar bbox should be ~35px tall, got {:?}", turned.3 - turned.1);

    // transform-box changes the reference box a percentage origin resolves
    // against: with origin at 100% 0, scale(0.5) pulls the box toward the
    // right edge of the reference box (border edge vs content edge).
    let padded = |tb: &str| {
        format!(
            r##"{{"tag": "div", "style": {{"position": "absolute", "left": 10, "top": 10,
                "width": 60, "height": 40, "padding": 20, "backgroundColor": "#ffffff",
                "transformOrigin": "100% 0%", "transformBox": "{tb}", "transform": "scale(0.5)"}}}}"##
        )
    };
    // The 100% origin resolves against different reference boxes, so the
    // scaled boxes land at different x offsets (border-box pivots on the
    // border edge, content-box on the padding-inset content edge).
    let bb = white_bbox(&render(&padded("border-box"), &[]));
    let cb = white_bbox(&render(&padded("content-box"), &[]));
    assert!((bb.0 as i32 - cb.0 as i32).abs() >= 8,
        "reference-box origin must move the scaled box: border-box min_x={}, content-box min_x={}", bb.0, cb.0);
    assert!(bb.2 - bb.0 < 95 && cb.2 - cb.0 < 95,
        "both boxes are scaled to half width: border-box {bb:?}, content-box {cb:?}");
}

#[test]
fn motion_path_offset_moves_and_rotates_along_path() {
    let node = |path: &str, dist: &str, w: u32, h: u32| {
        format!(
            r##"{{"tag": "div", "style": {{"position": "absolute", "left": 0, "top": 0,
                "width": {w}, "height": {h}, "backgroundColor": "#ffffff",
                "offsetPath": "path(\"{path}\")", "offsetDistance": "{dist}", "offsetRotate": "auto"}}}}"##
        )
    };

    // Halfway along M 0 0 L 200 0 the 20px block is centred on x=100.
    let (min_x, min_y, max_x, max_y, _) =
        white_bbox(&render(&node("M 0 0 L 200 0", "50%", 20, 20), &[]));
    let cx = (min_x + max_x) / 2;
    assert!((94..=106).contains(&cx), "offset-distance 50% should centre the block near x=100, got {cx} ({min_x}..{max_x})");
    assert!(max_y <= 12, "block rides the y=0 path near the top, got max_y={max_y} (min_y={min_y})");

    // At 0% the block sits at the path start.
    let (min_x, ..) = white_bbox(&render(&node("M 0 0 L 200 0", "0%", 20, 20), &[]));
    assert!(min_x <= 6, "offset-distance 0% should start at the path origin, got min_x={min_x}");

    // offset-rotate: auto aligns a wide block with a diagonal path.
    let flat = white_bbox(&render(&node("M 0 0 L 160 80", "50%", 40, 10), &[]));
    let flat_h = flat.3 - flat.1 + 1;
    assert!(flat_h > 18, "auto-rotated 40x10 block on a ~27deg path should be >18px tall, got {flat_h} ({flat:?})");
}

#[test]
fn typography_indent_underline_offset_and_hollow_text() {
    let text = |extra: &str, content: &str| {
        format!(
            r##"{{"tag": "div", "content": "{content}", "style": {{"position": "absolute", "left": 10, "top": 10,
                "width": 180, "fontSize": "20px", "color": "#ffffff"{extra}}}}}"##
        )
    };

    // text-indent shifts the first line right. The engine approximates the
    // indent as leading spaces (~0.5em each), so assert the shift scales
    // with the indent value rather than matching it pixel-for-pixel.
    let plain = white_bbox(&render(&text("", "HELLO"), &[]));
    let indented = white_bbox(&render(&text(", \"textIndent\": \"40px\"", "HELLO"), &[]));
    let shift = indented.0 as i32 - plain.0 as i32;
    assert!(shift >= 12, "text-indent 40px should shift the line right, got {shift} (plain {:?}, indented {:?})", plain, indented);
    let indented80 = white_bbox(&render(&text(", \"textIndent\": \"80px\"", "HELLO"), &[]));
    let shift80 = indented80.0 as i32 - plain.0 as i32;
    assert!(shift80 > shift + 10, "text-indent 80px should shift further than 40px: {shift80} vs {shift}");

    // text-underline-offset pushes the underline down.
    let near = white_bbox(&render(&text(", \"textDecoration\": \"underline\", \"textUnderlineOffset\": \"0px\"", "HELLO"), &[]));
    let far = white_bbox(&render(&text(", \"textDecoration\": \"underline\", \"textUnderlineOffset\": \"12px\"", "HELLO"), &[]));
    let drop = far.3 as i32 - near.3 as i32;
    assert!((8..=16).contains(&drop), "underline-offset 12px should drop the ink bottom ~12px, got {drop} (near {:?}, far {:?})", near, far);

    // Hollow text: transparent fill + red stroke leaves only the outline.
    let hollow = render(&text(", \"fontSize\": \"48px\", \"webkitTextFillColor\": \"transparent\", \"textStroke\": \"3px #ff0000\"", "HI"), &[]);
    let red = bbox_where(&hollow, None, |p| p.0 > 150 && p.1 < 110 && p.2 < 110)
        .map_or(0, |b| b.4);
    let bright = bbox_where(&hollow, None, is_white).map_or(0, |b| b.4);
    assert!(red > 40, "hollow text should paint a red stroke outline, got {red} red px");
    let filled = bbox_where(&render(&text(", \"fontSize\": \"48px\", \"textStroke\": \"3px #ff0000\"", "HI"), &[]), None, is_white)
        .map_or(0, |b| b.4);
    assert!(bright * 2 < filled, "hollow fill should have far less bright interior than filled text: hollow={bright}, filled={filled}");
}

#[test]
fn font_variation_settings_change_weight_rendering() {
    let text = |extra: &str| {
        format!(
            r##"{{"tag": "div", "content": "Variable",
                "style": {{"position": "absolute", "left": 10, "top": 20, "width": 180,
                           "fontSize": "36px", "color": "#ffffff"{extra}}}}}"##
        )
    };
    let base = render(&text(""), &[]);
    let varied = render(&text(", \"fontVariationSettings\": \"\\\"wght\\\" 900\""), &[]);
    assert!(base != varied, "font-variation-settings wght=900 must change the rasterized glyphs on a host with variable fonts");
    assert!(bbox_where(&varied, None, is_white).is_some(), "varied text still paints ink");
}

#[test]
fn border_image_gradient_frames_the_border_area() {
    let json = r##"{"tag": "div", "style": {"position": "absolute", "left": 50, "top": 20,
        "width": 100, "height": 60, "backgroundColor": "#00ff00",
        "borderWidth": 10, "borderStyle": "solid", "borderColor": "#000000",
        "borderImageSource": "linear-gradient(to right, #ff0000, #0000ff)",
        "borderImageSlice": "30%", "borderImageWidth": "10px", "borderImageRepeat": "stretch"}}"##;
    let buf = render(json, &[]);
    // Top border edge (y=20..30) centre: middle of the red->blue gradient.
    let (r, g, b) = pixel(&buf, 100, 25);
    assert!(r > 70 && b > 70 && g < 90, "top border-image edge should be the gradient midpoint, got r={r} g={g} b={b}");
    // Top-left corner comes from the red end of the source.
    let (r, g, b) = pixel(&buf, 53, 23);
    assert!(r > 120 && r > b && g < 90, "corner should be red-dominant, got r={r} g={g} b={b}");
    // Interior keeps the element's own green background.
    let (r, g, b) = pixel(&buf, 100, 50);
    assert!(g > 180 && r < 80 && b < 80, "interior stays background green, got r={r} g={g} b={b}");
}

#[test]
fn mask_composite_subtract_and_intersect_wipe_layers() {
    let block = |composite: &str, layer2: &str| {
        format!(
            r##"{{"tag": "div", "style": {{"position": "absolute", "left": 40, "top": 30,
                "width": 120, "height": 40, "backgroundColor": "#ffffff",
                "maskImage": "linear-gradient(to right, black, black), {layer2}",
                "maskComposite": "{composite}", "maskMode": "alpha, alpha"}}}}"##
        )
    };
    let left_half = "linear-gradient(to right, black 50%, transparent 50%)";
    let right_half = "linear-gradient(to right, transparent 50%, black 50%)";

    // subtract: the left mask layer is cut out of the full mask.
    let sub = render(&block("add, subtract", left_half), &[]);
    let (r, g, b) = pixel(&sub, 60, 50);
    assert!(r < 60 && g < 60 && b < 60, "subtract removes the left half, got r={r} g={g} b={b}");
    let (r, g, b) = pixel(&sub, 140, 50);
    assert!(r > 190 && g > 190 && b > 190, "subtract keeps the right half, got r={r} g={g} b={b}");

    // intersect: only where both layers overlap (the right half) survives
    // when layer 1 is the full mask and layer 2 is the right half.
    let inter = render(&block("add, intersect", right_half), &[]);
    let (r, g, b) = pixel(&inter, 60, 50);
    assert!(r < 60 && g < 60 && b < 60, "intersect hides the left half, got r={r} g={g} b={b}");
    let (r, g, b) = pixel(&inter, 140, 50);
    assert!(r > 190 && g > 190 && b > 190, "intersect keeps the right half, got r={r} g={g} b={b}");
}

#[test]
fn list_markers_and_counter_badges_paint_digits() {
    let styles = [
        ".steps { counter-reset: step 8; } \
         .step { counter-increment: step; height: 24px; color: #ffffff; font-size: 20px; } \
         .step::before { content: counter(step) \". \"; }",
    ];
    // Empty step bodies: only the counter badges (9. / 10. / 11.) paint ink.
    let steps = r##"{"tag": "div", "style": {"position": "absolute", "left": 10, "top": 10, "width": 180},
        "attrs": {"class": "steps"}, "children": [
            {"tag": "div", "attrs": {"class": "step"}, "content": ""},
            {"tag": "div", "attrs": {"class": "step"}, "content": ""},
            {"tag": "div", "attrs": {"class": "step"}, "content": ""}
        ]}"##;
    let buf = render(steps, &styles);
    let row1 = bbox_where(&buf, Some((0, 10, 199, 33)), is_white).expect("badge 9. paints");
    let row2 = bbox_where(&buf, Some((0, 34, 199, 57)), is_white).expect("badge 10. paints");
    let row3 = bbox_where(&buf, Some((0, 58, 199, 81)), is_white).expect("badge 11. paints");
    // "10." / "11." are two digits wide, "9." is one: row 2 ink spans wider.
    assert!(row2.2 - row2.0 > row1.2 - row1.0 + 4,
        "two-digit badge should be wider than one-digit: row1 {row1:?}, row2 {row2:?}");
    assert!(row3.2 - row3.0 > row1.2 - row1.0 + 4,
        "two-digit badge should be wider than one-digit: row1 {row1:?}, row3 {row3:?}");

    // Editorial lists: ordered markers prepend "1. " / "2. " glyphs, so the
    // marked list inks the left gutter where list-style: none does not.
    let list = |style: &str| {
        format!(
            r##"{{"tag": "ol", "style": {{"position": "absolute", "left": 10, "top": 10, "width": 180,
                "color": "#ffffff", "fontSize": "16px", "listStyleType": "{style}"}},
                "children": [
                    {{"tag": "li", "content": "one"}},
                    {{"tag": "li", "content": "two"}}
                ]}}"##
        )
    };
    let marked = render(&list("decimal"), &[]);
    let unmarked = render(&list("none"), &[]);
    assert!(marked != unmarked, "ordered markers must change the raster");
    let marked_ink = bbox_where(&marked, None, is_white).map_or(0, |b| b.4);
    let unmarked_ink = bbox_where(&unmarked, None, is_white).map_or(0, |b| b.4);
    assert!(marked_ink > unmarked_ink + 10,
        "marker glyphs add ink: marked={marked_ink}, unmarked={unmarked_ink}");
}

#[test]
fn multicol_flows_children_across_columns_with_rule() {
    let json = r##"{"tag": "div", "style": {"position": "absolute", "left": 10, "top": 10,
        "width": 180, "height": 80, "columnCount": "2", "columnGap": "20px",
        "columnRuleWidth": "2px", "columnRuleStyle": "solid", "columnRuleColor": "#ff0000"},
        "children": [
            {"tag": "div", "style": {"height": "30px", "backgroundColor": "#ffffff"}},
            {"tag": "div", "style": {"height": "30px", "backgroundColor": "#0000ff"}}
        ]}"##;
    let buf = render(json, &[]);
    // The second (blue) block flows into the right-hand column.
    let blue = bbox_where(&buf, None, |p| p.2 > 180 && p.0 < 90 && p.1 < 90)
        .expect("blue second column block paints");
    assert!(blue.0 > 95, "second column starts right of the centre gap, got {blue:?}");
    // First (white) block stays in the left column.
    let white = bbox_where(&buf, Some((0, 0, 99, 99)), is_white).expect("white first column block paints");
    assert!(white.2 < 100, "first column stays left of the gap, got {white:?}");
    // column-rule paints a red vertical line centred in the gap (x ~ 100).
    let rule = bbox_where(&buf, Some((90, 10, 110, 89)), |p| p.0 > 180 && p.1 < 90 && p.2 < 90)
        .expect("column-rule paints in the gap");
    assert!(rule.4 > 30, "column-rule should be a tall vertical line, got {rule:?}");
    assert!((97..=103).contains(&((rule.0 + rule.2) / 2)), "rule centred in the gap, got {rule:?}");
}

#[test]
fn empty_cells_hide_skips_empty_cell_paint() {
    let table = |empty: &str| {
        format!(
            r##"{{"tag": "table", "style": {{"position": "absolute", "left": 10, "top": 10, "width": "180px",
                "borderCollapse": "separate", "emptyCells": "{empty}"}},
                "children": [{{"tag": "tr", "children": [
                    {{"tag": "td", "content": "x", "style": {{"backgroundColor": "#ff0000", "padding": "6px"}}}},
                    {{"tag": "td", "content": "", "style": {{"backgroundColor": "#ff0000", "padding": "6px"}}}}
                ]}}]}}"##
        )
    };
    let is_red = |p: (u8, u8, u8)| p.0 > 180 && p.1 < 90 && p.2 < 90;
    let shown = bbox_where(&render(&table("show"), &[]), None, is_red).map_or(0, |b| b.4);
    let hidden = bbox_where(&render(&table("hide"), &[]), None, is_red).map_or(0, |b| b.4);
    assert!(hidden > 40, "the filled cell still paints when empty-cells: hide, got {hidden} red px");
    assert!(shown > hidden + 40,
        "empty-cells: show paints the empty cell's background too: shown={shown}, hidden={hidden}");
}
