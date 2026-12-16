/// Calculates the Levenshtein edit distance between two lowercase strings.
pub fn levenshtein_distance(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();

    let a_len = a_chars.len();
    let b_len = b_chars.len();

    if a_len == 0 {
        return b_len;
    }
    if b_len == 0 {
        return a_len;
    }

    let mut prev_row: Vec<usize> = (0..=b_len).collect();
    let mut curr_row: Vec<usize> = vec![0; b_len + 1];

    for i in 0..a_len {
        curr_row[0] = i + 1;
        for j in 0..b_len {
            let cost = if a_chars[i] == b_chars[j] { 0 } else { 1 };
            curr_row[j + 1] = std::cmp::min(
                std::cmp::min(curr_row[j] + 1, prev_row[j + 1] + 1),
                prev_row[j] + cost,
            );
        }
        prev_row.copy_from_slice(&curr_row);
    }

    prev_row[b_len]
}

/// Finds the best matching candidate string within max_distance edit operations.
pub fn find_best_match<'a>(
    target: &str,
    candidates: &[&'a str],
    max_distance: usize,
) -> Option<&'a str> {
    let target_lower = target.to_lowercase();
    let mut best_match = None;
    let mut min_dist = max_distance + 1;

    for candidate in candidates {
        let cand_lower = candidate.to_lowercase();
        // Exact match case-insensitive
        if target_lower == cand_lower {
            return Some(*candidate);
        }

        let dist = levenshtein_distance(&target_lower, &cand_lower);
        if dist < min_dist {
            min_dist = dist;
            best_match = Some(*candidate);
        }
    }

    if min_dist <= max_distance {
        best_match
    } else {
        None
    }
}

/// Converts kebab-case ("font-size", "background-color") to camelCase ("fontSize", "backgroundColor").
pub fn kebab_to_camel(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut capitalize_next = false;

    for c in s.chars() {
        if c == '-' || c == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            result.extend(c.to_uppercase());
            capitalize_next = false;
        } else {
            result.push(c);
        }
    }

    result
}

/// Standard known CSS style properties in J2V (camelCase).
/// Exactly matches the supported properties on [`crate::Style`].
pub const KNOWN_CSS_PROPERTIES: &[&str] = &[
    "alignContent",
    "alignItems",
    "alignSelf",
    "all",
    "animation",
    "animationComposition",
    "animationDelay",
    "animationDirection",
    "animationDuration",
    "animationFillMode",
    "animationIterationCount",
    "animationName",
    "animationPlayState",
    "animationTimingFunction",
    "aspectRatio",
    "backdropFilter",
    "backfaceVisibility",
    "background",
    "backgroundBlendMode",
    "backgroundClip",
    "backgroundColor",
    "backgroundImage",
    "backgroundOrigin",
    "backgroundPosition",
    "backgroundPositionX",
    "backgroundPositionY",
    "backgroundRepeat",
    "backgroundSize",
    "baselineShift",
    "blockSize",
    "border",
    "borderBlock",
    "borderBlockColor",
    "borderBlockEnd",
    "borderBlockEndColor",
    "borderBlockEndStyle",
    "borderBlockEndWidth",
    "borderBlockStart",
    "borderBlockStartColor",
    "borderBlockStartStyle",
    "borderBlockStartWidth",
    "borderBlockStyle",
    "borderBlockWidth",
    "borderBottom",
    "borderBottomColor",
    "borderBottomLeftRadius",
    "borderBottomRightRadius",
    "borderBottomStyle",
    "borderBottomWidth",
    "borderCollapse",
    "borderColor",
    "borderImage",
    "borderImageOutset",
    "borderImageRepeat",
    "borderImageSlice",
    "borderImageSource",
    "borderImageWidth",
    "borderEndEndRadius",
    "borderEndStartRadius",
    "borderInline",
    "borderInlineColor",
    "borderInlineEnd",
    "borderInlineEndColor",
    "borderInlineEndStyle",
    "borderInlineEndWidth",
    "borderInlineStart",
    "borderInlineStartColor",
    "borderInlineStartStyle",
    "borderInlineStartWidth",
    "borderInlineStyle",
    "borderInlineWidth",
    "borderLeft",
    "borderLeftColor",
    "borderLeftStyle",
    "borderLeftWidth",
    "borderRadius",
    "borderRight",
    "borderRightColor",
    "borderRightStyle",
    "borderRightWidth",
    "borderSpacing",
    "borderStartEndRadius",
    "borderStartStartRadius",
    "borderStyle",
    "borderTop",
    "borderTopColor",
    "borderTopLeftRadius",
    "borderTopRightRadius",
    "borderTopStyle",
    "borderTopWidth",
    "borderWidth",
    "bottom",
    "boxShadow",
    "boxSizing",
    "captionSide",
    "clipPath",
    "color",
    "columnGap",
    "columnCount",
    "columnRule",
    "columnRuleColor",
    "columnRuleStyle",
    "columnRuleWidth",
    "columnSpan",
    "columnWidth",
    "columns",
    "container",
    "containerName",
    "containerType",
    "content",
    "counterIncrement",
    "counterReset",
    "counterSet",
    "direction",
    "display",
    "emptyCells",
    "filter",
    "flex",
    "flexBasis",
    "flexDirection",
    "flexFlow",
    "flexGrow",
    "flexShrink",
    "flexWrap",
    "font",
    "fontFamily",
    "fontFeatureSettings",
    "fontKerning",
    "fontSize",
    "fontStretch",
    "fontStyle",
    "fontVariant",
    "fontVariantCaps",
    "fontVariantLigatures",
    "fontVariantNumeric",
    "fontVariationSettings",
    "fontWeight",
    "fontWidth",
    "gap",
    "grid",
    "gridArea",
    "gridAutoColumns",
    "gridAutoFlow",
    "gridAutoRows",
    "gridColumn",
    "gridColumnEnd",
    "gridColumnGap",
    "gridColumnStart",
    "gridGap",
    "gridRow",
    "gridRowEnd",
    "gridRowGap",
    "gridRowStart",
    "gridTemplate",
    "gridTemplateAreas",
    "gridTemplateColumns",
    "gridTemplateRows",
    "height",
    "imageRendering",
    "inlineSize",
    "inset",
    "insetBlock",
    "insetBlockEnd",
    "insetBlockStart",
    "insetInline",
    "insetInlineEnd",
    "insetInlineStart",
    "isolation",
    "justifyContent",
    "justifyItems",
    "justifySelf",
    "left",
    "letterSpacing",
    "lineClamp",
    "lineHeight",
    "listStyle",
    "listStyleImage",
    "listStylePosition",
    "listStyleType",
    "margin",
    "marginBlock",
    "marginBlockEnd",
    "marginBlockStart",
    "marginBottom",
    "marginInline",
    "marginInlineEnd",
    "marginInlineStart",
    "marginLeft",
    "marginRight",
    "marginTop",
    "mask",
    "maskClip",
    "maskComposite",
    "maskImage",
    "maskMode",
    "maskOrigin",
    "maskPosition",
    "maskRepeat",
    "maskSize",
    "maskType",
    "maxBlockSize",
    "maxHeight",
    "maxInlineSize",
    "maxLines",
    "maxWidth",
    "minBlockSize",
    "minHeight",
    "minInlineSize",
    "minWidth",
    "mixBlendMode",
    "objectFit",
    "objectPosition",
    "offset",
    "offsetAnchor",
    "offsetDistance",
    "offsetPath",
    "offsetPosition",
    "offsetRotate",
    "opacity",
    "order",
    "outline",
    "outlineColor",
    "outlineOffset",
    "outlineStyle",
    "outlineWidth",
    "overflow",
    "overflowBlock",
    "overflowInline",
    "overflowWrap",
    "overflowX",
    "overflowY",
    "padding",
    "paddingBlock",
    "paddingBlockEnd",
    "paddingBlockStart",
    "paddingBottom",
    "paddingInline",
    "paddingInlineEnd",
    "paddingInlineStart",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "perspective",
    "perspectiveOrigin",
    "placeContent",
    "placeItems",
    "placeSelf",
    "position",
    "right",
    "rotate",
    "rowGap",
    "scale",
    "tabSize",
    "tableLayout",
    "textAlign",
    "textAlignLast",
    "textDecoration",
    "textDecorationColor",
    "textDecorationLine",
    "textDecorationSkipInk",
    "textDecorationStyle",
    "textDecorationThickness",
    "textIndent",
    "textOverflow",
    "textShadow",
    "textStroke",
    "textStrokeColor",
    "textStrokeWidth",
    "textTransform",
    "textUnderlineOffset",
    "textUnderlinePosition",
    "textWrap",
    "textWrapMode",
    "textWrapStyle",
    "top",
    "transform",
    "transformBox",
    "transformOrigin",
    "transformStyle",
    "translate",
    "verticalAlign",
    "visibility",
    "WebkitTextFillColor",
    "whiteSpace",
    "whiteSpaceCollapse",
    "width",
    "wordBreak",
    "wordSpacing",
    "wordWrap",
    "x",
    "y",
    "zIndex",
];

/// Known node tags supported across the J2V engine.
pub const KNOWN_TAGS: &[&str] = &[
    // Typography & Text
    "h1", "h2", "h3", "h4", "h5", "h6", "p", "span", "text", "strong", "em",
    // Containers & Layout
    "div", "flex", "row", "grid", "hr", "ul", "ol", "li",
    // Sectioning Landmarks (HTML §0)
    "body", "header", "footer", "main", "section", "article", "aside", "nav", "hgroup",
    "search", "address",
    // Block Text Content (HTML §1)
    "blockquote", "figure", "figcaption", "dl", "dt", "dd", "pre", "menu",
    // Inline Text Semantics & Demarcating Edits (HTML §2/§6)
    "a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "data", "dfn", "i", "kbd", "mark", "q",
    "s", "samp", "small", "sub", "sup", "time", "u", "var", "wbr", "del", "ins",
    // Static UI Chrome, Disclosure, Dialog & Gauges (HTML §8/§9, Phase 3)
    "label", "button", "fieldset", "legend", "form", "meter", "details", "summary", "dialog",
    // Static Form-Control Visual Mockups (HTML §8, Phase 4)
    "input", "textarea", "select", "option", "optgroup", "output",
    // Media & Rich Content
    "video", "img", "audio", "waveform", "chart", "kpi",
    // Code & Syntax
    "rich-code", "terminal",
    // Data & Graphics
    "counter", "progress", "qrcode", "math", "typst", "3d", "lottie", "svg", "shape", "particles",
    "icon", "shader", "diagram", "flow",
    // Tables
    "table", "thead", "tbody", "tfoot", "caption", "colgroup", "col", "tr", "th", "td",
    // Specialized
    "camera", "cursor", "narrator", "ticker", "callout", "compare", "captions", "presenter",
];

/// Known animation presets.
pub const KNOWN_ANIMATION_PRESETS: &[&str] = &[
    "fadeIn",
    "fadeOut",
    "fade",
    "fadeInUp",
    "fadeOutUp",
    "slideInUp",
    "slideOutUp",
    "slideUp",
    "fadeInDown",
    "fadeOutDown",
    "slideInDown",
    "slideOutDown",
    "slideDown",
    "fadeInLeft",
    "fadeOutLeft",
    "slideInLeft",
    "slideOutLeft",
    "slideLeft",
    "fadeInRight",
    "fadeOutRight",
    "slideInRight",
    "slideOutRight",
    "slideRight",
    "scaleIn",
    "scaleOut",
    "scale",
    "scaleInX",
    "scaleOutX",
    "scaleInY",
    "scaleOutY",
    "zoomIn",
    "zoomOut",
    "zoom",
    "popIn",
    "popOut",
    "pop",
    "dropIn",
    "dropOut",
    "drop",
    "wipeInLeft",
    "wipeInRight",
    "wipeInUp",
    "wipeInDown",
    "wipeOutLeft",
    "wipeOutRight",
    "wipeOutUp",
    "wipeOutDown",
    "wipeIn",
    "wipeOut",
    "wipeLeft",
    "wipeRight",
    "wipeUp",
    "wipeDown",
    "wipe",
    "circleIn",
    "circleOut",
    "circle",
    "bounce",
    "bounceIn",
    "bounceOut",
    "rotateIn",
    "rotateOut",
    "spin",
    "flip",
    "flipX",
    "flipY",
    "blur",
    "blurIn",
    "blurOut",
    "typing",
    "typewriter",
];

/// Known transition presets.
pub const KNOWN_TRANSITION_PRESETS: &[&str] = &[
    "cut",
    "fade",
    "crossfade",
    "dissolve",
    "fadeToBlack",
    "slideLeft",
    "slideRight",
    "slideUp",
    "slideDown",
    "wipeLeft",
    "wipeRight",
    "wipeUp",
    "wipeDown",
    "diagonalWipe",
    "wipeDiagonal",
    "blinds",
    "pixelate",
    "paintBrush",
    "liquidStreaks",
    "liquidDrops",
    "glitch",
    "glitchReveal",
    "inkDrop",
    "blockReveal",
    "pageTurn",
    "morph",
    "zoomIn",
    "zoomOut",
    "shader",
];

/// Known curated bundled GL-Transitions supported natively by J2V (25 canonical presets + aliases).
/// Runtime lookup (`get_bundled_gl_transition`) accepts canonical names as well as
/// short aliases like `"circle"` (for `"circlecrop"`) and `"doom"` (for `"doomScreen"`).
pub const KNOWN_BUNDLED_GL_TRANSITIONS: &[&str] = &[
    // 25 Canonical Bundled GL-Transitions
    "ripple",
    "burn",
    "dreamy",
    "crosszoom",
    "swirl",
    "morph",
    "wind",
    "circlecrop",
    "hexagonalize",
    "doomScreen",
    "waterdrop",
    "directionalwarp",
    "kaleidoscope",
    "pixelize",
    "cube",
    "luma",
    "glitchMemories",
    "directionalwipe",
    "angular",
    "fadeColor",
    "crossHatch",
    "pinwheel",
    "polar",
    "stereo",
    "wipe",
    // Runtime-accepted aliases
    "circle",
    "doom",
];

/// Known easing curve names (single source of truth lives in `crate::easing`).
pub use crate::easing::KNOWN_EASINGS;
