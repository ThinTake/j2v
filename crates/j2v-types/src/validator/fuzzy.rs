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
pub const KNOWN_CSS_PROPERTIES: &[&str] = &[
    "alignContent",
    "alignItems",
    "alignSelf",
    "aspectRatio",
    "backdropFilter",
    "backfaceVisibility",
    "background",
    "backgroundColor",
    "backgroundImage",
    "backgroundPosition",
    "backgroundRepeat",
    "backgroundSize",
    "border",
    "borderBottom",
    "borderBottomColor",
    "borderBottomLeftRadius",
    "borderBottomRightRadius",
    "borderBottomStyle",
    "borderBottomWidth",
    "borderColor",
    "borderLeft",
    "borderLeftColor",
    "borderLeftStyle",
    "borderLeftWidth",
    "borderRadius",
    "borderRight",
    "borderRightColor",
    "borderRightStyle",
    "borderRightWidth",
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
    "color",
    "columnGap",
    "direction",
    "display",
    "filter",
    "flex",
    "flexBasis",
    "flexDirection",
    "flexGrow",
    "flexShrink",
    "flexWrap",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "gap",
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
    "gridTemplateAreas",
    "gridTemplateColumns",
    "gridTemplateRows",
    "height",
    "justifyContent",
    "justifyItems",
    "justifySelf",
    "left",
    "letterSpacing",
    "lineHeight",
    "margin",
    "marginBottom",
    "marginLeft",
    "marginRight",
    "marginTop",
    "maxHeight",
    "maxWidth",
    "minHeight",
    "minWidth",
    "objectFit",
    "objectPosition",
    "opacity",
    "order",
    "outline",
    "outlineColor",
    "outlineOffset",
    "outlineStyle",
    "outlineWidth",
    "overflow",
    "overflowX",
    "overflowY",
    "padding",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "perspective",
    "perspectiveOrigin",
    "pointerEvents",
    "position",
    "right",
    "rowGap",
    "textAlign",
    "textDecoration",
    "textOverflow",
    "textShadow",
    "textTransform",
    "top",
    "transform",
    "transformOrigin",
    "transformStyle",
    "userSelect",
    "verticalAlign",
    "visibility",
    "whiteSpace",
    "width",
    "wordBreak",
    "wordSpacing",
    "zIndex",
];

/// Known node tags supported across the J2V engine.
pub const KNOWN_TAGS: &[&str] = &[
    // Typography
    "h1", "h2", "h3", "h4", "h5", "h6", "p", "span", "text",
    // Containers & Layout
    "div", "flex", "row", "col", "grid",
    // Media & Rich Content
    "video", "img", "audio", "waveform", "chart", "kpi",
    // Code & Syntax
    "rich-code", "terminal",
    // Data & Graphics
    "counter", "progress", "qrcode", "math", "typst", "3d", "lottie", "svg", "shape", "particles",
    // Tables
    "table", "tr", "th", "td",
    // Specialized
    "camera", "cursor", "narrator", "ticker", "callout", "compare", "captions",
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
    "pageTurn",
    "zoomIn",
    "zoomOut",
];

/// Known easing curve names.
pub const KNOWN_EASINGS: &[&str] = &[
    "linear",
    "ease",
    "easeIn",
    "easeOut",
    "easeInOut",
    "easeInCubic",
    "easeOutCubic",
    "easeInOutCubic",
    "easeInBack",
    "easeOutBack",
    "easeInOutBack",
    "easeInElastic",
    "easeOutElastic",
    "easeInOutElastic",
    "easeInBounce",
    "easeOutBounce",
    "easeInOutBounce",
    "spring",
];
