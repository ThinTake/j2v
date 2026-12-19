//! Computed-style pass for CSS relative units.
//!
//! Lengths are parsed with their units intact (`em`, `rem`, viewport units,
//! etc.). This module resolves them to pixels once, at the resolved-project
//! boundary, so layout and rendering only ever see `Points`/`Percent`.

use crate::animation::PropertyAnimation;
use crate::node::Node;
use crate::style::{
    ua_font_size_for_tag, ua_text_defaults_for_node, BorderCollapse, BorderStyle, CaptionSide,
    CssWideKeyword, Direction, FontStyle, FontVariantNumeric, FontWeight, OverflowWrap,
    Perspective, RegisteredCustomProperty, Style, TextAlign, TextTransform, Visibility, WhiteSpace, WordBreak,
    DEFAULT_TEXT_FONT_SIZE,
};
use crate::values::{
    parse_length_token, BoxEdges, Color, LengthPercentage, LengthPercentageAuto, RelativeLength,
    RelativeUnit,
};

/// Root font size used when `meta.rootFontSize` is absent.
pub const DEFAULT_ROOT_FONT_SIZE: f32 = DEFAULT_TEXT_FONT_SIZE;

/// Viewport and root-font context used to resolve relative units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StyleContext {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub root_font_size: f32,
    /// Computed `color` of the root element. `meta.rootColor`, else white.
    pub root_color: Color,
    /// Root element's computed line-height in px (`rlh` basis); `None`
    /// defaults to `1.2 * root_font_size`.
    pub root_line_height_px: Option<f32>,
    /// Current node's computed line-height in px (`lh` basis); `None`
    /// defaults to `1.2 * em_base` at the resolution site.
    pub line_height_px: Option<f32>,
}

impl StyleContext {
    pub fn new(viewport_width: f32, viewport_height: f32, root_font_size: f32) -> Self {
        let root_font_size = if root_font_size.is_finite() && root_font_size > 0.0 {
            root_font_size
        } else {
            DEFAULT_ROOT_FONT_SIZE
        };
        Self {
            viewport_width,
            viewport_height,
            root_font_size,
            root_color: Color::WHITE,
            root_line_height_px: None,
            line_height_px: None,
        }
    }

    /// Sets the root computed color used by the cascade (`meta.rootColor`).
    pub fn with_root_color(mut self, color: Color) -> Self {
        self.root_color = color;
        self
    }

    pub fn with_root_line_height_px(mut self, value: Option<f32>) -> Self {
        self.root_line_height_px = value.filter(|v| v.is_finite() && *v >= 0.0);
        self
    }

    pub fn with_line_height_px(mut self, value: Option<f32>) -> Self {
        self.line_height_px = value.filter(|v| v.is_finite() && *v >= 0.0);
        self
    }

    pub(crate) fn with_line_heights(
        self,
        line_height_px: Option<f32>,
        root_line_height_px: Option<f32>,
    ) -> Self {
        self.with_line_height_px(line_height_px)
            .with_root_line_height_px(root_line_height_px)
    }

    fn viewport_base(&self, unit: RelativeUnit) -> f32 {
        match unit {
            RelativeUnit::Vh => self.viewport_height,
            RelativeUnit::Vw => self.viewport_width,
            RelativeUnit::Vmin => self.viewport_width.min(self.viewport_height),
            RelativeUnit::Vmax => self.viewport_width.max(self.viewport_height),
            RelativeUnit::Em
            | RelativeUnit::Rem
            | RelativeUnit::Ch
            | RelativeUnit::Ex
            | RelativeUnit::Lh
            | RelativeUnit::Rlh => 0.0,
        }
    }

    /// Resolves a relative length against an `em` base. `rem` also ignores the
    /// `em` base and uses the root font size. `lh`/`rlh` fall back to this
    /// context's line-height fields, then to `1.2 * em_base` /
    /// `1.2 * root_font_size`.
    pub(crate) fn resolve_relative(&self, rel: RelativeLength, em_base: f32) -> f32 {
        self.resolve_relative_with_line_height(
            rel,
            em_base,
            self.line_height_px,
            self.root_line_height_px,
        )
    }

    pub(crate) fn resolve_relative_with_line_height(
        &self,
        rel: RelativeLength,
        em_base: f32,
        own_line_height_px: Option<f32>,
        root_line_height_px: Option<f32>,
    ) -> f32 {
        let value = match rel.unit {
            RelativeUnit::Em => em_base * rel.value,
            RelativeUnit::Rem => self.root_font_size * rel.value,
            RelativeUnit::Vh
            | RelativeUnit::Vw
            | RelativeUnit::Vmin
            | RelativeUnit::Vmax => self.viewport_base(rel.unit) * rel.value / 100.0,
            RelativeUnit::Ch | RelativeUnit::Ex => 0.5 * em_base * rel.value,
            RelativeUnit::Lh => {
                own_line_height_px.unwrap_or(1.2 * em_base) * rel.value
            }
            RelativeUnit::Rlh => {
                root_line_height_px.unwrap_or(1.2 * self.root_font_size) * rel.value
            }
        };
        if value.is_finite() {
            value
        } else {
            0.0
        }
    }

    fn resolve_length(&self, length: LengthPercentage, em_base: f32) -> LengthPercentage {
        match length {
            LengthPercentage::Relative(rel) => {
                LengthPercentage::Points(self.resolve_relative(rel, em_base))
            }
            other => other,
        }
    }

    fn resolve_length_auto(
        &self,
        length: LengthPercentageAuto,
        em_base: f32,
    ) -> LengthPercentageAuto {
        match length {
            LengthPercentageAuto::Relative(rel) => {
                LengthPercentageAuto::Points(self.resolve_relative(rel, em_base))
            }
            other => other,
        }
    }

    /// Resolves a `fontSize`. Percentages and `em` are relative to the parent
    /// font size; `rem` is relative to the root.
    /// Resolves relative units (`em`, `rem`, `vw`, `vh`, `vmin`, `vmax`) in a
    /// free-form CSS value. Used for keyframe properties that bypass the
    /// normal computed-style pass (notably `transform`).
    ///
    /// `em` is resolved against `em_base`; keyframes use the project root font
    /// size because they are shared across nodes.
    pub fn resolve_css_relative_units(&self, input: &str, em_base: f32) -> String {
        let chars: Vec<char> = input.chars().collect();
        let mut out = String::with_capacity(input.len());
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            let starts_number = c.is_ascii_digit()
                || ((c == '-' || c == '+')
                    && chars
                        .get(i + 1)
                        .is_some_and(|n| n.is_ascii_digit() || *n == '.'))
                || (c == '.'
                    && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit()));
            if !starts_number {
                out.push(c);
                i += 1;
                continue;
            }

            let start = i;
            if c == '-' || c == '+' {
                i += 1;
            }
            let mut seen_dot = false;
            while i < chars.len() {
                if chars[i].is_ascii_digit() {
                    i += 1;
                } else if chars[i] == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let number_end = i;
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let unit: String = chars[number_end..i].iter().collect();
            let unit_lc = unit.to_ascii_lowercase();
            let number: String = chars[start..number_end].iter().collect();
            let px: Option<f32> = match number.parse::<f32>() {
                Ok(value) => {
                    if let Some(factor) = crate::values::absolute_unit_factor(&unit_lc) {
                        let v = value * factor;
                        if v.is_finite() { Some(v) } else { None }
                    } else {
                        let rel_unit = match unit_lc.as_str() {
                            "em" => Some(RelativeUnit::Em),
                            "rem" => Some(RelativeUnit::Rem),
                            "vw" => Some(RelativeUnit::Vw),
                            "vh" => Some(RelativeUnit::Vh),
                            "vmin" => Some(RelativeUnit::Vmin),
                            "vmax" => Some(RelativeUnit::Vmax),
                            "ch" => Some(RelativeUnit::Ch),
                            "ex" => Some(RelativeUnit::Ex),
                            "lh" => Some(RelativeUnit::Lh),
                            "rlh" => Some(RelativeUnit::Rlh),
                            _ => None,
                        };
                        rel_unit.map(|u| {
                            self.resolve_relative(RelativeLength { value, unit: u }, em_base)
                        })
                    }
                }
                Err(_) => None,
            };
            match px {
                Some(px) => {
                    let formatted = format!("{px:.4}");
                    out.push_str(formatted.trim_end_matches('0').trim_end_matches('.'));
                    out.push_str("px");
                }
                _ => out.extend(&chars[start..i]),
            }
        }
        out
    }

    /// Resolves relative units in keyframe style values that bypass the normal
    /// computed-style pass. `em` uses the project root font size because
    /// keyframe rules are shared across nodes.
    pub fn resolve_keyframe_style(&self, style: &mut Style) {
        let empty_vars = std::collections::BTreeMap::new();
        self.resolve_keyframe_style_with_vars(style, &empty_vars);
    }

    /// Like [`Self::resolve_keyframe_style`], but also substitutes `:root`
    /// custom properties (`var(--*)`) and evaluates math functions
    /// (`calc()`, `clamp()`, …) in keyframe declarations before resolving
    /// relative units. Load-time only; never runs on the render hot path.
    pub fn resolve_keyframe_style_with_vars(
        &self,
        style: &mut Style,
        root_vars: &std::collections::BTreeMap<String, String>,
    ) {
        let em_base = self.root_font_size;
        let raw_decls = std::mem::take(&mut style.raw_css_decls);
        let mut kept_runtime = std::collections::BTreeMap::new();
        for (prop, raw_val) in raw_decls {
            let sub = crate::css_math::resolve_css_vars_preserving_time(&raw_val, root_vars);
            if let Some(sub) = sub {
                if crate::runtime_ctx::contains_time_var(&sub)
                    || crate::runtime_ctx::contains_el_fn(&sub)
                {
                    kept_runtime.insert(prop, sub);
                    continue;
                }
                let evaluated = crate::css_math::eval_css_math_in_str(&sub, self, em_base);
                // Phase 7: clamp negative calc() results on the
                // border-image box lists before re-validation.
                let evaluated = if matches!(
                    crate::style_string::norm_key(&prop).as_str(),
                    "borderimageslice" | "borderimagewidth" | "borderimageoutset"
                ) {
                    clamp_border_image_list(&evaluated, true)
                } else {
                    evaluated
                };
                crate::style_string::apply_declaration(style, &prop, &evaluated);
            } else if crate::runtime_ctx::contains_time_var(&raw_val)
                || crate::runtime_ctx::contains_el_fn(&raw_val)
            {
                kept_runtime.insert(prop, raw_val);
            }
        }
        style.raw_css_decls.extend(kept_runtime);
        expand_style_shorthands(style);

        for field in [
            &mut style.transform,
            &mut style.filter,
            &mut style.backdrop_filter,
            &mut style.box_shadow,
            &mut style.text_shadow,
            &mut style.clip_path,
            &mut style.background,
            &mut style.background_position,
            &mut style.background_position_x,
            &mut style.background_position_y,
            &mut style.background_size,
            &mut style.border_image_slice,
            &mut style.border_image_width,
            &mut style.border_image_outset,
            &mut style.mask_position,
            &mut style.mask_size,
            &mut style.translate,
            &mut style.scale,
            &mut style.rotate,
            &mut style.offset,
            &mut style.offset_path,
            &mut style.offset_distance,
            &mut style.offset_rotate,
            &mut style.offset_anchor,
            &mut style.offset_position,
            &mut style.columns,
            &mut style.list_style_image,
            &mut style.column_rule_width,
            &mut style.counter_reset,
            &mut style.counter_increment,
            &mut style.counter_set,
        ]
        .into_iter()
        .flatten()
        {
            if let Some(sub) = crate::css_math::resolve_css_vars(field, root_vars) {
                *field = crate::css_math::eval_css_math_in_str(&sub, self, em_base);
            }
        }

        // Also resolve relative units on newly animatable length fields:
        let resolve_lp = |v: Option<LengthPercentage>| v.map(|l| self.resolve_length(l, em_base));
        style.border_top_width = resolve_lp(style.border_top_width.clone());
        style.border_right_width = resolve_lp(style.border_right_width.clone());
        style.border_bottom_width = resolve_lp(style.border_bottom_width.clone());
        style.border_left_width = resolve_lp(style.border_left_width.clone());
        style.word_spacing = resolve_lp(style.word_spacing.clone());
        style.text_stroke_width = resolve_lp(style.text_stroke_width.clone());
        style.text_decoration_thickness = resolve_lp(style.text_decoration_thickness.clone());
        if let Some(ti) = style.text_indent.as_mut() {
            ti.length = self.resolve_length(ti.length.clone(), em_base);
        }
        if let Some(crate::style::TextUnderlineOffset::Length(lp)) =
            style.text_underline_offset.as_mut()
        {
            *lp = self.resolve_length(lp.clone(), em_base);
        }
        if let Some(crate::style::TabSize::Length(lp)) = style.tab_size.as_mut() {
            *lp = self.resolve_length(lp.clone(), em_base);
        }

        // Run existing relative-unit pass on original fields.
        self.resolve_keyframe_style_units(style);
    }

    fn resolve_keyframe_style_units(&self, style: &mut Style) {
        let em_base = self.root_font_size;
        let resolve_length = |value: Option<LengthPercentage>| {
            value.map(|length| self.resolve_length(length, em_base))
        };

        style.border_radius = resolve_length(style.border_radius.clone());
        style.border_top_left_radius = resolve_length(style.border_top_left_radius.clone());
        style.border_top_right_radius = resolve_length(style.border_top_right_radius.clone());
        style.border_bottom_left_radius = resolve_length(style.border_bottom_left_radius.clone());
        style.border_bottom_right_radius = resolve_length(style.border_bottom_right_radius.clone());
        style.border_top_left_radius_y = resolve_length(style.border_top_left_radius_y.clone());
        style.border_top_right_radius_y = resolve_length(style.border_top_right_radius_y.clone());
        style.border_bottom_left_radius_y = resolve_length(style.border_bottom_left_radius_y.clone());
        style.border_bottom_right_radius_y = resolve_length(style.border_bottom_right_radius_y.clone());
        style.border_width = resolve_length(style.border_width.clone());
        style.letter_spacing = resolve_length(style.letter_spacing.clone());
        style.outline_width = resolve_length(style.outline_width.clone());
        style.outline_offset = resolve_length(style.outline_offset.clone());

        for value in [
            &mut style.transform,
            &mut style.filter,
            &mut style.backdrop_filter,
            &mut style.box_shadow,
            &mut style.text_shadow,
            &mut style.clip_path,
        ]
        .into_iter()
        .flatten()
        {
            *value = self.resolve_css_relative_units(value, em_base);
        }
    }

    fn resolve_font_size(&self, length: LengthPercentage, parent_font_size: f32) -> f32 {
        self.resolve_font_size_with_line_height(length, parent_font_size, None, None)
    }

    fn resolve_font_size_with_line_height(
        &self,
        length: LengthPercentage,
        parent_font_size: f32,
        parent_line_height_px: Option<f32>,
        root_line_height_px: Option<f32>,
    ) -> f32 {
        let value = match length {
            LengthPercentage::Points(px) => px,
            LengthPercentage::Percent(pct) => parent_font_size * pct,
            LengthPercentage::Calc(calc) => calc.evaluate(parent_font_size),
            LengthPercentage::Relative(rel) => match rel.unit {
                RelativeUnit::Em => parent_font_size * rel.value,
                RelativeUnit::Rem => self.root_font_size * rel.value,
                RelativeUnit::Vh
                | RelativeUnit::Vw
                | RelativeUnit::Vmin
                | RelativeUnit::Vmax => {
                    self.viewport_base(rel.unit) * rel.value / 100.0
                }
                RelativeUnit::Ch | RelativeUnit::Ex => 0.5 * parent_font_size * rel.value,
                RelativeUnit::Lh => {
                    parent_line_height_px.unwrap_or(1.2 * parent_font_size) * rel.value
                }
                RelativeUnit::Rlh => {
                    root_line_height_px.unwrap_or(1.2 * self.root_font_size) * rel.value
                }
            },
        };
        if value.is_finite() {
            value.max(0.0)
        } else {
            0.0
        }
    }

    /// `lineHeight` is passed to Skia as a multiplier, so relative units and
    /// pixel values (> 3.0) are converted to the equivalent multiplier.
    fn resolve_line_height(
        &self,
        length: LengthPercentage,
        own_font_size: f32,
    ) -> LengthPercentage {
        let multiplier = match length {
            LengthPercentage::Points(value) => {
                if value > 3.0 && own_font_size > 0.0 {
                    value / own_font_size
                } else {
                    value
                }
            }
            LengthPercentage::Percent(pct) => pct,
            LengthPercentage::Calc(calc) => {
                let px = calc.evaluate(own_font_size);
                if px > 3.0 && own_font_size > 0.0 {
                    px / own_font_size
                } else {
                    px
                }
            }
            LengthPercentage::Relative(rel) => match rel.unit {
                RelativeUnit::Em => rel.value,
                RelativeUnit::Rem => {
                    if own_font_size > 0.0 {
                        self.root_font_size * rel.value / own_font_size
                    } else {
                        0.0
                    }
                }
                RelativeUnit::Vh
                | RelativeUnit::Vw
                | RelativeUnit::Vmin
                | RelativeUnit::Vmax => {
                    if own_font_size > 0.0 {
                        self.viewport_base(rel.unit) * rel.value / 100.0 / own_font_size
                    } else {
                        0.0
                    }
                }
                RelativeUnit::Ch | RelativeUnit::Ex => 0.5 * rel.value,
                // `lh` in line-height itself resolves against the default
                // (`1.2 * own`), avoiding the circular own-value reference.
                RelativeUnit::Lh => 1.2 * rel.value,
                RelativeUnit::Rlh => {
                    if own_font_size > 0.0 {
                        self.root_line_height_px.unwrap_or(1.2 * self.root_font_size)
                            * rel.value
                            / own_font_size
                    } else {
                        0.0
                    }
                }
            },
        };
        LengthPercentage::Points(if multiplier.is_finite() {
            multiplier.max(0.0)
        } else {
            0.0
        })
    }
}

/// Computed text properties inherited down the tree (the CSS cascade).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedTextStyle {
    pub font_size: f32,
    pub font_family: String,
    pub font_weight: u16,
    pub font_style: Option<FontStyle>,
    pub color: Color,
    pub line_height: Option<LengthPercentage>,
    pub letter_spacing: Option<LengthPercentage>,
    pub word_spacing: Option<LengthPercentage>,
    pub text_align: Option<TextAlign>,
    pub direction: Option<Direction>,
    pub text_transform: Option<TextTransform>,
    pub font_variant_numeric: Option<FontVariantNumeric>,
    pub font_stretch: Option<crate::style::FontStretch>,
    pub font_kerning: Option<crate::style::FontKerning>,
    pub font_variant_caps: Option<crate::style::FontVariantCaps>,
    pub font_variant_ligatures: Option<crate::style::FontVariantLigatures>,
    pub font_variation_settings: Option<String>,
    pub text_indent: Option<crate::style::TextIndent>,
    pub text_align_last: Option<crate::style::TextAlignLast>,
    pub tab_size: Option<crate::style::TabSize>,
    pub text_underline_offset: Option<crate::style::TextUnderlineOffset>,
    pub text_underline_position: Option<crate::style::TextUnderlinePosition>,
    pub text_decoration_skip_ink: Option<crate::style::TextDecorationSkipInk>,
    pub text_wrap_mode: Option<crate::style::TextWrapMode>,
    pub text_wrap_style: Option<crate::style::TextWrapStyle>,
    pub white_space_collapse: Option<crate::style::WhiteSpaceCollapse>,
    pub webkit_text_fill_color: Option<Color>,
    pub text_wrap: Option<crate::style::TextWrap>,
    pub font_feature_settings: Option<String>,
    pub text_shadow: Option<String>,
    pub white_space: Option<WhiteSpace>,
    pub word_break: Option<WordBreak>,
    pub overflow_wrap: Option<OverflowWrap>,
    pub visibility: Option<Visibility>,
    pub image_rendering: Option<crate::style::ImageRendering>,
    pub empty_cells: Option<crate::style::EmptyCells>,
    pub list_style_type: Option<String>,
    pub list_style_position: Option<crate::style::ListStylePosition>,
    pub list_style_image: Option<String>,
    /// Root element's computed line-height in px, for `rlh` resolution in
    /// descendants; `None` until a root node actually sets a line-height.
    pub root_line_height_px: Option<f32>,
}

impl ComputedTextStyle {
    fn root(ctx: &StyleContext) -> Self {
        Self {
            font_size: ctx.root_font_size,
            font_family: "Google Sans".to_string(),
            font_weight: 400,
            font_style: None,
            color: ctx.root_color,
            line_height: None,
            letter_spacing: None,
            word_spacing: None,
            text_align: None,
            direction: None,
            text_transform: None,
            font_variant_numeric: None,
            font_stretch: None,
            font_kerning: None,
            font_variant_caps: None,
            font_variant_ligatures: None,
            font_variation_settings: None,
            text_indent: None,
            text_align_last: None,
            tab_size: None,
            text_underline_offset: None,
            text_underline_position: None,
            text_decoration_skip_ink: None,
            text_wrap_mode: None,
            text_wrap_style: None,
            white_space_collapse: None,
            webkit_text_fill_color: None,
            text_wrap: None,
            font_feature_settings: None,
            text_shadow: None,
            white_space: None,
            word_break: None,
            overflow_wrap: None,
            visibility: None,
            image_rendering: None,
            empty_cells: None,
            list_style_type: None,
            list_style_position: None,
            list_style_image: None,
            root_line_height_px: None,
        }
    }
}

/// Resolves relative units and computes inherited text styles for a tree of
/// nodes in place.
pub fn compute_node_styles(nodes: &mut [Node], ctx: &StyleContext) {
    compute_node_styles_with_theme(nodes, ctx, None);
}

/// Theme-aware computed-style pass.
///
/// Cascade: `UA defaults < theme.surfaces[node.surface] <
/// theme.roles[node.role] < CSS stylesheet < node.style`. Stylesheets are
/// already merged into `node.style` by the load-time cascade before this
/// runs, so theme application uses fill-missing semantics: explicit inline
/// (and sheet-provided) values always win over theme defaults.
pub fn compute_node_styles_with_theme(
    nodes: &mut [Node],
    ctx: &StyleContext,
    theme: Option<&crate::theme::Theme>,
) {
    let empty_props = std::collections::BTreeMap::new();
    compute_node_styles_with_theme_and_props(nodes, ctx, theme, &empty_props);
}

/// Like [`compute_node_styles_with_theme`], plus `@property`-registered
/// custom properties: `inherits: false` properties reset to their
/// `initial-value` on every element, `inherits: true` ones seed it at the
/// root, and values failing the registered `syntax` grammar are ignored.
pub fn compute_node_styles_with_theme_and_props(
    nodes: &mut [Node],
    ctx: &StyleContext,
    theme: Option<&crate::theme::Theme>,
    registered_props: &std::collections::BTreeMap<String, RegisteredCustomProperty>,
) {
    if let Some(t) = theme {
        apply_theme_to_nodes(nodes, t);
    }
    let root = ComputedTextStyle::root(ctx);
    let empty_vars = std::collections::BTreeMap::new();
    for node in nodes {
        compute_one_node(node, ctx, &root, &empty_vars, true, None, registered_props, true);
    }
}

/// Merges `theme.surfaces` then `theme.roles` into each node's style with
/// fill-missing semantics (inline always wins). Recurses into children.
pub fn apply_theme_to_nodes(nodes: &mut [Node], theme: &crate::theme::Theme) {
    for node in nodes {
        let mut combined = Style::default();
        let mut has_theme = false;
        if let Some(surface) = node.surface.as_deref() {
            if let Some(s) = theme.surface_style(surface.trim()) {
                overlay_theme_style(&mut combined, s);
                has_theme = true;
            }
        }
        if let Some(role) = node.role.as_deref() {
            if let Some(r) = theme.role_style(role.trim()) {
                overlay_theme_style(&mut combined, r);
                has_theme = true;
            }
        }
        if has_theme {
            match node.style.as_mut() {
                Some(existing) => fill_theme_missing(existing, &combined),
                None => {
                    if !combined.is_empty() {
                        node.style = Some(combined);
                    }
                }
            }
        }
        if !node.children.is_empty() {
            apply_theme_to_nodes(&mut node.children, theme);
        }
    }
}

/// `src` wins over `dst` (used to layer role over surface).
fn overlay_theme_style(dst: &mut Style, src: &Style) {
    dst.merge_overlay(src);
}

/// Fills only unset (`None`) slots in `dst` from theme `src`, so inline
/// styles always win.
pub fn fill_theme_missing(dst: &mut Style, src: &Style) {
    dst.fill_missing(src);
}

/// Tags that paint their own content rather than plain text, and therefore
/// define their own default typography (ticker 24, counter 32/700, math 32, …).
/// Inherited `fontSize`/`fontWeight` are not materialized for them so those
/// defaults survive; an explicit `fontSize`/`fontWeight` still wins.
///
/// `<table>` is deliberately absent: it inherits metrics so `table_node` can
/// cascade them to its cells.
fn is_special_node_tag(tag: &str) -> bool {
    matches!(
        tag,
        "chart"
            | "rich-code"
            | "lottie"
            | "skottie"
            | "kpi"
            | "qrcode"
            | "video"
            | "img"
            | "image"
            | "svg"
            | "shape"
            | "camera"
            | "narrator"
            | "progress"
            | "counter"
            | "ticker"
            | "callout"
            | "cursor"
            | "compare"
            | "waveform"
            | "captions"
            | "math"
            | "typst"
            | "3d"
            | "particles"
            | "terminal"
            | "icon"
    )
}

/// True for properties that inherit by default (CSS inherited properties,
/// normalized names). `unset` behaves as `inherit` for these, else `initial`.
pub fn is_inherited_css_property(norm_key: &str) -> bool {
    matches!(
        norm_key,
        "color"
            | "fontfamily"
            | "fontsize"
            | "fontweight"
            | "fontstyle"
            | "lineheight"
            | "letterspacing"
            | "wordspacing"
            | "textalign"
            | "direction"
            | "texttransform"
            | "fontvariantnumeric"
            | "fontstretch"
            | "fontkerning"
            | "fontvariantcaps"
            | "fontvariantligatures"
            | "fontvariationsettings"
            | "fontvariant"
            | "font"
            | "textindent"
            | "textalignlast"
            | "tabsize"
            | "textunderlineoffset"
            | "textunderlineposition"
            | "textdecorationskipink"
            | "textwrapmode"
            | "textwrapstyle"
            | "whitespacecollapse"
            | "webkittextfillcolor"
            | "fontfeaturesettings"
            | "textshadow"
            | "whitespace"
            | "wordbreak"
            | "overflowwrap"
            | "imagerendering"
            | "emptycells"
            | "liststyletype"
            | "liststyleposition"
            | "liststyleimage"
            | "liststyle"
            | "visibility"
            | "bordercollapse"
            | "borderspacing"
            | "captionside"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WideResolution {
    Initial,
    Inherit,
}

fn resolve_wide_keyword(kw: CssWideKeyword, norm_key: &str) -> WideResolution {
    match kw {
        CssWideKeyword::Initial => WideResolution::Initial,
        CssWideKeyword::Inherit => WideResolution::Inherit,
        // `revert` in the computed pass (inline origin, or a cascade
        // outcome that kept the keyword) rolls author values back to
        // the inherited/initial value — same split as `unset`.
        CssWideKeyword::Unset
        | CssWideKeyword::Revert
        | CssWideKeyword::RevertLayer => {
            if is_inherited_css_property(norm_key) {
                WideResolution::Inherit
            } else {
                WideResolution::Initial
            }
        }
    }
}

fn keyword_for(
    keywords: &std::collections::BTreeMap<String, CssWideKeyword>,
    norm_key: &str,
) -> Option<CssWideKeyword> {
    keywords
        .iter()
        .find(|(k, _)| crate::style_string::norm_key(k) == norm_key)
        .map(|(_, v)| *v)
}

/// Effective CSS-wide keyword for a property: a specific declaration wins;
/// `all` applies only when the property has no concrete value (and never
/// to `direction`, which `all` excludes by specification).
fn effective_wide_keyword(
    keywords: &std::collections::BTreeMap<String, CssWideKeyword>,
    norm_key: &str,
    typed_present: bool,
) -> Option<WideResolution> {
    if let Some(kw) = keyword_for(keywords, norm_key) {
        return Some(resolve_wide_keyword(kw, norm_key));
    }
    if typed_present || norm_key == "direction" {
        return None;
    }
    keyword_for(keywords, "all").map(|kw| resolve_wide_keyword(kw, norm_key))
}

/// Resolves `style.css_keywords` into concrete typed values and clears the
/// map. `parent_style` is the parent node's already-resolved style, so
/// `inherit` works for non-inherited properties too; inherited text
/// properties take their values from `parent` (`ComputedTextStyle`).
/// Returns the normalized names a keyword was applied to, so the
/// inheritance fill below does not overwrite keyword-resolved `None`s
/// (e.g. `line-height: initial`).
fn resolve_css_wide_keywords(
    style: &mut Style,
    ctx: &StyleContext,
    parent: &ComputedTextStyle,
    parent_style: Option<&Style>,
) -> std::collections::BTreeSet<String> {
    let mut applied = std::collections::BTreeSet::new();
    if style.css_keywords.is_empty() {
        return applied;
    }
    let keywords = std::mem::take(&mut style.css_keywords);
    // `text-decoration-color: inherit` of a parent-specified `currentcolor`
    // re-resolves against this node's own color: propagate the specified
    // marker (Stage C resolves it after wide-keyword resolution).
    if effective_wide_keyword(&keywords, "textdecorationcolor", style.text_decoration_color.is_some())
        == Some(WideResolution::Inherit)
    {
        if let Some(p) = parent_style {
            if let Some((k, v)) = p.raw_css_decls.iter().find(|(k, v)| {
                crate::style_string::norm_key(k) == "textdecorationcolor"
                    && crate::values::contains_currentcolor(v)
            }) {
                style.raw_css_decls.insert(k.clone(), v.clone());
            }
        }
    }
    // Capture effective resolutions for fields needing a concrete
    // post-pass value before the generic loop mutates them.
    let eff = |norm_key: &str, present: bool| effective_wide_keyword(&keywords, norm_key, present);
    let eff_color = eff("color", style.color.is_some());
    let eff_font_family = eff("fontfamily", style.font_family.is_some());
    let eff_font_weight = eff("fontweight", style.font_weight.is_some());
    let eff_font_style = eff("fontstyle", style.font_style.is_some());
    let eff_font_size = eff("fontsize", style.font_size.is_some());
    let eff_direction = eff("direction", style.direction.is_some());
    let eff_text_align = eff("textalign", style.text_align.is_some());
    let eff_opacity = eff("opacity", style.opacity.is_some());
    let eff_visibility = eff("visibility", style.visibility.is_some());
    let eff_border_collapse = eff("bordercollapse", style.border_collapse.is_some());
    let eff_border_spacing = eff("borderspacing", style.border_spacing.is_some());
    let eff_caption_side = eff("captionside", style.caption_side.is_some());
    let eff_image_rendering = eff("imagerendering", style.image_rendering.is_some());
    let eff_empty_cells = eff("emptycells", style.empty_cells.is_some());
    let eff_list_style_type = eff("liststyletype", style.list_style_type.is_some());
    let eff_list_style_position = eff("liststyleposition", style.list_style_position.is_some());
    let eff_list_style_image = eff("liststyleimage", style.list_style_image.is_some());
    let eff_text_wrap = eff("textwrap", style.text_wrap.is_some());
    let eff_line_height = eff("lineheight", style.line_height.is_some());

    macro_rules! resolve_field {
        ($field:ident) => {{
            let nk = stringify!($field).replace('_', "");
            let present = style.$field.is_some();
            if let Some(kind) = effective_wide_keyword(&keywords, &nk, present) {
                applied.insert(nk);
                match kind {
                    WideResolution::Inherit => {
                        style.$field =
                            parent_style.map(|p| p.$field.clone()).unwrap_or(None);
                    }
                    WideResolution::Initial => {
                        style.$field = None;
                    }
                }
            }
        }};
    }
    crate::for_each_style_field!(resolve_field);

    // Concrete initial/inherited values for inherited text properties
    // (the generic loop copied from `parent_style`, which may be absent
    // at the root or unmaterialized on special nodes).
    match eff_color {
        Some(WideResolution::Inherit) => style.color = Some(parent.color),
        Some(WideResolution::Initial) => style.color = Some(ctx.root_color),
        None => {}
    }
    match eff_font_family {
        Some(WideResolution::Inherit) => {
            style.font_family = Some(parent.font_family.clone());
        }
        Some(WideResolution::Initial) => {
            style.font_family = Some(ComputedTextStyle::root(ctx).font_family);
        }
        None => {}
    }
    match eff_font_weight {
        Some(WideResolution::Inherit) => {
            style.font_weight = Some(FontWeight::Numeric(parent.font_weight));
        }
        Some(WideResolution::Initial) => {
            style.font_weight = Some(FontWeight::Numeric(400));
        }
        None => {}
    }
    match eff_font_style {
        Some(WideResolution::Inherit) => {
            style.font_style = Some(parent.font_style.unwrap_or(FontStyle::Normal));
        }
        Some(WideResolution::Initial) => style.font_style = Some(FontStyle::Normal),
        None => {}
    }
    match eff_font_size {
        Some(WideResolution::Inherit) => {
            style.font_size = Some(LengthPercentage::Points(parent.font_size));
        }
        Some(WideResolution::Initial) => {
            style.font_size = Some(LengthPercentage::Points(ctx.root_font_size));
        }
        None => {}
    }
    match eff_direction {
        Some(WideResolution::Inherit) => {
            style.direction = Some(parent.direction.unwrap_or(Direction::Ltr));
        }
        Some(WideResolution::Initial) => style.direction = Some(Direction::Ltr),
        None => {}
    }
    let is_rtl = matches!(style.direction.or(parent.direction), Some(Direction::Rtl));
    match eff_text_align {
        Some(WideResolution::Inherit) => {
            style.text_align = Some(
                parent
                    .text_align
                    .unwrap_or(if is_rtl { TextAlign::Right } else { TextAlign::Left }),
            );
        }
        Some(WideResolution::Initial) => {
            style.text_align = Some(if is_rtl { TextAlign::Right } else { TextAlign::Left });
        }
        None => {}
    }
    match eff_opacity {
        Some(WideResolution::Initial) => style.opacity = Some(1.0),
        Some(WideResolution::Inherit) if style.opacity.is_none() => {
            style.opacity = Some(1.0);
        }
        _ => {}
    }
    match eff_visibility {
        Some(WideResolution::Inherit) => {
            style.visibility = Some(parent.visibility.unwrap_or(Visibility::Visible));
        }
        Some(WideResolution::Initial) => style.visibility = Some(Visibility::Visible),
        None => {}
    }
    if eff_border_collapse == Some(WideResolution::Initial) {
        style.border_collapse = Some(BorderCollapse::Separate);
    }
    if eff_border_spacing == Some(WideResolution::Initial) {
        style.border_spacing = Some(LengthPercentage::Points(0.0));
    }
    if eff_caption_side == Some(WideResolution::Initial) {
        style.caption_side = Some(CaptionSide::Top);
    }
    if eff_image_rendering == Some(WideResolution::Initial) {
        style.image_rendering = Some(crate::style::ImageRendering::Auto);
    }
    if eff_empty_cells == Some(WideResolution::Initial) {
        style.empty_cells = Some(crate::style::EmptyCells::Show);
    }
    // Phase 8 inherited list-style longhands: concrete initial/inherited
    // values (generic loop already copied `parent_style` when present).
    match eff_list_style_type {
        Some(WideResolution::Initial) => {
            style.list_style_type = Some("disc".to_string());
        }
        Some(WideResolution::Inherit) if style.list_style_type.is_none() => {
            style.list_style_type = parent
                .list_style_type
                .clone()
                .or_else(|| Some("disc".to_string()));
        }
        _ => {}
    }
    match eff_list_style_position {
        Some(WideResolution::Initial) => {
            style.list_style_position = Some(crate::style::ListStylePosition::Outside);
        }
        Some(WideResolution::Inherit) if style.list_style_position.is_none() => {
            style.list_style_position = Some(
                parent
                    .list_style_position
                    .unwrap_or(crate::style::ListStylePosition::Outside),
            );
        }
        _ => {}
    }
    match eff_list_style_image {
        Some(WideResolution::Initial) => {
            style.list_style_image = Some("none".to_string());
        }
        Some(WideResolution::Inherit) if style.list_style_image.is_none() => {
            style.list_style_image = parent
                .list_style_image
                .clone()
                .or_else(|| Some("none".to_string()));
        }
        _ => {}
    }
    // Shorthand CSS-wide keywords expand to their longhands (`container:
    // inherit`, `flex-flow: initial`, …); the generic field loop above
    // only handles typed fields.
    {
        let flexflow_present = style.flex_direction.is_some() || style.flex_wrap.is_some();
        match eff("flexflow", flexflow_present) {
            Some(WideResolution::Initial) => {
                style.flex_direction = Some(crate::style::FlexDirection::Row);
                style.flex_wrap = Some(crate::style::FlexWrap::Nowrap);
            }
            Some(WideResolution::Inherit) => {
                style.flex_direction = parent_style
                    .and_then(|p| p.flex_direction)
                    .or(Some(crate::style::FlexDirection::Row));
                style.flex_wrap = parent_style
                    .and_then(|p| p.flex_wrap)
                    .or(Some(crate::style::FlexWrap::Nowrap));
            }
            None => {}
        }
        let container_present = style.container_name.is_some() || style.container_type.is_some();
        match eff("container", container_present) {
            Some(WideResolution::Initial) => {
                style.container_name = None;
                style.container_type = Some("normal".to_string());
            }
            Some(WideResolution::Inherit) => {
                style.container_name =
                    parent_style.and_then(|p| p.container_name.clone());
                style.container_type = Some(
                    parent_style
                        .and_then(|p| p.container_type.clone())
                        .unwrap_or_else(|| "normal".to_string()),
                );
            }
            None => {}
        }
        let grid_present = style.grid_template_rows.is_some()
            || style.grid_template_columns.is_some()
            || style.grid_template_areas.is_some();
        match eff("gridtemplate", grid_present) {
            Some(WideResolution::Initial) => {
                style.grid_template_rows = Some("none".to_string());
                style.grid_template_columns = Some("none".to_string());
                style.grid_template_areas = None;
            }
            Some(WideResolution::Inherit) => {
                style.grid_template_rows = parent_style
                    .and_then(|p| p.grid_template_rows.clone())
                    .or_else(|| Some("none".to_string()));
                style.grid_template_columns = parent_style
                    .and_then(|p| p.grid_template_columns.clone())
                    .or_else(|| Some("none".to_string()));
                style.grid_template_areas =
                    parent_style.and_then(|p| p.grid_template_areas.clone());
            }
            None => {}
        }
        let grid_all_present = grid_present
            || style.grid_auto_rows.is_some()
            || style.grid_auto_columns.is_some()
            || style.grid_auto_flow.is_some();
        match eff("grid", grid_all_present) {
            Some(WideResolution::Initial) => {
                style.grid_template_rows = Some("none".to_string());
                style.grid_template_columns = Some("none".to_string());
                style.grid_template_areas = None;
                style.grid_auto_rows = None;
                style.grid_auto_columns = None;
                style.grid_auto_flow = None;
            }
            Some(WideResolution::Inherit) => {
                style.grid_template_rows = parent_style
                    .and_then(|p| p.grid_template_rows.clone())
                    .or_else(|| Some("none".to_string()));
                style.grid_template_columns = parent_style
                    .and_then(|p| p.grid_template_columns.clone())
                    .or_else(|| Some("none".to_string()));
                style.grid_template_areas =
                    parent_style.and_then(|p| p.grid_template_areas.clone());
                style.grid_auto_rows =
                    parent_style.and_then(|p| p.grid_auto_rows.clone());
                style.grid_auto_columns =
                    parent_style.and_then(|p| p.grid_auto_columns.clone());
                style.grid_auto_flow = parent_style.and_then(|p| p.grid_auto_flow);
            }
            None => {}
        }
        // `place-*` keywords: clear (initial) or copy longhands (inherit).
        macro_rules! place_kw {
            ($kw:expr, $align:ident, $justify:ident) => {
                match eff($kw, style.$align.is_some() || style.$justify.is_some()) {
                    Some(WideResolution::Initial) => {
                        style.$align = None;
                        style.$justify = None;
                    }
                    Some(WideResolution::Inherit) => {
                        if let Some(p) = parent_style {
                            style.$align = p.$align.clone();
                            style.$justify = p.$justify.clone();
                        }
                    }
                    None => {}
                }
            };
        }
        place_kw!("placecontent", align_content, justify_content);
        place_kw!("placeitems", align_items, justify_items);
        place_kw!("placeself", align_self, justify_self);
        // Phase 8 shorthand wide keywords expand to their longhands.
        let list_style_present = style.list_style_type.is_some()
            || style.list_style_position.is_some()
            || style.list_style_image.is_some();
        match eff("liststyle", list_style_present) {
            Some(WideResolution::Initial) => {
                style.list_style_type = Some("disc".to_string());
                style.list_style_position = Some(crate::style::ListStylePosition::Outside);
                style.list_style_image = Some("none".to_string());
                style.list_style = Some(
                    crate::style_string::serialize_list_style_parts(
                        "disc",
                        crate::style::ListStylePosition::Outside,
                        "none",
                    ),
                );
            }
            Some(WideResolution::Inherit) => {
                style.list_style_type = parent_style
                    .and_then(|p| p.list_style_type.clone())
                    .or_else(|| parent.list_style_type.clone())
                    .or_else(|| Some("disc".to_string()));
                style.list_style_position = Some(
                    parent_style
                        .and_then(|p| p.list_style_position)
                        .or(parent.list_style_position)
                        .unwrap_or(crate::style::ListStylePosition::Outside),
                );
                style.list_style_image = parent_style
                    .and_then(|p| p.list_style_image.clone())
                    .or_else(|| parent.list_style_image.clone())
                    .or_else(|| Some("none".to_string()));
                style.list_style = Some(crate::style_string::serialize_list_style_parts(
                    style.list_style_type.as_deref().unwrap_or("disc"),
                    style.list_style_position.unwrap_or_default(),
                    style.list_style_image.as_deref().unwrap_or("none"),
                ));
            }
            None => {}
        }
        let columns_present = style.column_width.is_some() || style.column_count.is_some();
        match eff("columns", columns_present) {
            Some(WideResolution::Initial) => {
                style.column_width = Some(LengthPercentageAuto::Auto);
                style.column_count = Some("auto".to_string());
                style.columns = Some("auto".to_string());
            }
            Some(WideResolution::Inherit) => {
                style.column_width =
                    parent_style.and_then(|p| p.column_width.clone()).or(Some(LengthPercentageAuto::Auto));
                style.column_count = parent_style
                    .and_then(|p| p.column_count.clone())
                    .or_else(|| Some("auto".to_string()));
                style.columns = parent_style
                    .and_then(|p| p.columns.clone())
                    .or_else(|| Some("auto".to_string()));
            }
            None => {}
        }
        let column_rule_present = style.column_rule_width.is_some()
            || style.column_rule_style.is_some()
            || style.column_rule_color.is_some();
        match eff("columnrule", column_rule_present) {
            Some(WideResolution::Initial) => {
                style.column_rule_width = Some("medium".to_string());
                style.column_rule_style = Some(crate::style::BorderStyle::None);
                style.column_rule_color = None;
                style.column_rule = Some("none".to_string());
            }
            Some(WideResolution::Inherit) => {
                style.column_rule_width = parent_style
                    .and_then(|p| p.column_rule_width.clone())
                    .or_else(|| Some("medium".to_string()));
                style.column_rule_style = Some(
                    parent_style
                        .and_then(|p| p.column_rule_style)
                        .unwrap_or(crate::style::BorderStyle::None),
                );
                style.column_rule_color = parent_style.and_then(|p| p.column_rule_color);
                style.column_rule = parent_style
                    .and_then(|p| p.column_rule.clone())
                    .or_else(|| Some("none".to_string()));
            }
            None => {}
        }
    }
    // Canonical initial materialization: `text-wrap: initial` is `wrap`,
    // `line-height: initial` is the raw `normal` keyword (no typed length).
    match eff_text_wrap {
        Some(WideResolution::Inherit) => {
            style.text_wrap = Some(parent.text_wrap.unwrap_or(crate::style::TextWrap::Wrap));
        }
        Some(WideResolution::Initial) => {
            style.text_wrap = Some(crate::style::TextWrap::Wrap);
        }
        None => {}
    }
    if eff_text_wrap.is_some() {
        style
            .raw_css_decls
            .retain(|k, _| crate::style_string::norm_key(k) != "textwrap");
    }
    // Phase 6 inherited typography: materialize concrete initial/inherited
    // values for the new longhands (the generic loop copied from
    // `parent_style`, which is absent at the root).
    {
        use crate::style::*;
        macro_rules! mat {
            ($norm:expr, $field:ident, $initial:expr) => {{
                let present = style.$field.is_some();
                match eff($norm, present) {
                    Some(WideResolution::Inherit) => {
                        if style.$field.is_none() {
                            style.$field = parent.$field.clone();
                        }
                        if style.$field.is_none() {
                            style.$field = $initial;
                        }
                    }
                    Some(WideResolution::Initial) => {
                        style.$field = $initial;
                    }
                    None => {}
                }
            }};
        }
        mat!(
            "fontstretch",
            font_stretch,
            Some(FontStretch::NORMAL)
        );
        mat!("fontkerning", font_kerning, Some(FontKerning::Auto));
        mat!(
            "fontvariantcaps",
            font_variant_caps,
            Some(FontVariantCaps::Normal)
        );
        mat!(
            "fontvariantligatures",
            font_variant_ligatures,
            Some(FontVariantLigatures::Normal)
        );
        mat!(
            "fontvariationsettings",
            font_variation_settings,
            Some("normal".to_string())
        );
        mat!(
            "textindent",
            text_indent,
            Some(TextIndent {
                length: LengthPercentage::Points(0.0),
                hanging: false,
                each_line: false,
            })
        );
        mat!(
            "textalignlast",
            text_align_last,
            Some(TextAlignLast::Auto)
        );
        mat!("tabsize", tab_size, Some(TabSize::INITIAL));
        mat!(
            "textunderlineoffset",
            text_underline_offset,
            Some(TextUnderlineOffset::Auto)
        );
        mat!(
            "textunderlineposition",
            text_underline_position,
            Some(TextUnderlinePosition::Auto)
        );
        mat!(
            "textdecorationskipink",
            text_decoration_skip_ink,
            Some(TextDecorationSkipInk::Auto)
        );
        mat!("textwrapmode", text_wrap_mode, Some(TextWrapMode::Wrap));
        mat!(
            "textwrapstyle",
            text_wrap_style,
            Some(TextWrapStyle::Auto)
        );
        mat!(
            "whitespacecollapse",
            white_space_collapse,
            Some(WhiteSpaceCollapse::Collapse)
        );
        // `font-variant: inherit|initial` expands to its longhands.
        let fv_present = style.font_variant_caps.is_some()
            || style.font_variant_ligatures.is_some()
            || style.font_variant_numeric.is_some();
        match eff("fontvariant", fv_present) {
            Some(WideResolution::Initial) => {
                style.font_variant_caps = Some(FontVariantCaps::Normal);
                style.font_variant_ligatures = Some(FontVariantLigatures::Normal);
                style.font_variant_numeric = Some(FontVariantNumeric::Normal);
            }
            Some(WideResolution::Inherit) => {
                if let Some(p) = parent_style {
                    if style.font_variant_caps.is_none() {
                        style.font_variant_caps = p.font_variant_caps;
                    }
                    if style.font_variant_ligatures.is_none() {
                        style.font_variant_ligatures = p.font_variant_ligatures;
                    }
                    if style.font_variant_numeric.is_none() {
                        style.font_variant_numeric = p.font_variant_numeric;
                    }
                }
                if style.font_variant_caps.is_none() {
                    style.font_variant_caps = Some(FontVariantCaps::Normal);
                }
                if style.font_variant_ligatures.is_none() {
                    style.font_variant_ligatures = Some(FontVariantLigatures::Normal);
                }
                if style.font_variant_numeric.is_none() {
                    style.font_variant_numeric = Some(FontVariantNumeric::Normal);
                }
            }
            None => {}
        }
        // `font: inherit|initial` expands to every font sub-property.
        let font_present = style.font_size.is_some()
            || style.font_family.is_some()
            || style.font_weight.is_some()
            || style.font_style.is_some()
            || style.font_stretch.is_some();
        match eff("font", font_present) {
            Some(WideResolution::Initial) => {
                style.font_style = Some(FontStyle::Normal);
                style.font_weight = Some(FontWeight::Numeric(400));
                style.font_stretch = Some(FontStretch::NORMAL);
                style.font_variant_caps = Some(FontVariantCaps::Normal);
                style.font_variant_ligatures = Some(FontVariantLigatures::Normal);
                style.font_variant_numeric = Some(FontVariantNumeric::Normal);
                style.font_kerning = Some(FontKerning::Normal);
                style.font_variation_settings = Some("normal".to_string());
                style.font_feature_settings = Some("normal".to_string());
                style.font_size = Some(LengthPercentage::Points(ctx.root_font_size));
                style.font_family = Some(ComputedTextStyle::root(ctx).font_family);
                style.line_height = None;
            }
            Some(WideResolution::Inherit) => {
                if let Some(p) = parent_style {
                    if style.font_style.is_none() {
                        style.font_style = p.font_style;
                    }
                    if style.font_weight.is_none() {
                        style.font_weight = p.font_weight;
                    }
                    if style.font_stretch.is_none() {
                        style.font_stretch = p.font_stretch.clone();
                    }
                    if style.font_size.is_none() {
                        style.font_size = p.font_size.clone();
                    }
                    if style.font_family.is_none() {
                        style.font_family = p.font_family.clone();
                    }
                    if style.line_height.is_none() {
                        style.line_height = p.line_height.clone();
                    }
                    if style.font_variant_caps.is_none() {
                        style.font_variant_caps = p.font_variant_caps;
                    }
                    if style.font_variant_ligatures.is_none() {
                        style.font_variant_ligatures = p.font_variant_ligatures;
                    }
                    if style.font_variant_numeric.is_none() {
                        style.font_variant_numeric = p.font_variant_numeric;
                    }
                    if style.font_kerning.is_none() {
                        style.font_kerning = p.font_kerning;
                    }
                    if style.font_variation_settings.is_none() {
                        style.font_variation_settings = p.font_variation_settings.clone();
                    }
                    if style.font_feature_settings.is_none() {
                        style.font_feature_settings = p.font_feature_settings.clone();
                    }
                }
                if style.font_stretch.is_none() {
                    style.font_stretch = Some(FontStretch::NORMAL);
                }
                if style.font_kerning.is_none() {
                    style.font_kerning = Some(FontKerning::Normal);
                }
                if style.font_variant_caps.is_none() {
                    style.font_variant_caps = Some(FontVariantCaps::Normal);
                }
                if style.font_variant_ligatures.is_none() {
                    style.font_variant_ligatures = Some(FontVariantLigatures::Normal);
                }
                if style.font_variant_numeric.is_none() {
                    style.font_variant_numeric = Some(FontVariantNumeric::Normal);
                }
                if style.font_variation_settings.is_none() {
                    style.font_variation_settings = Some("normal".to_string());
                }
                if style.font_feature_settings.is_none() {
                    style.font_feature_settings = Some("normal".to_string());
                }
            }
            None => {}
        }
        // Keep the single-line enum in sync after a wide-keyword line change.
        if eff(
            "textdecorationline",
            style.text_decoration_line.is_some(),
        )
        .is_some()
        {
            style.text_decoration =
                style.text_decoration_line.map(|l| l.to_text_decoration());
        }
        if eff("textdecoration", style.text_decoration.is_some()).is_some()
            && style.text_decoration_line.is_none()
        {
            style.text_decoration_line = style.text_decoration.map(|d| match d {
                crate::style::TextDecoration::Underline => TextDecorationLine {
                    bits: TextDecorationLine::UNDERLINE,
                },
                crate::style::TextDecoration::Overline => TextDecorationLine {
                    bits: TextDecorationLine::OVERLINE,
                },
                crate::style::TextDecoration::LineThrough => TextDecorationLine {
                    bits: TextDecorationLine::LINE_THROUGH,
                },
                crate::style::TextDecoration::None => TextDecorationLine::NoneAll,
            });
        }
    }
    match eff_line_height {
        Some(WideResolution::Inherit) => {
            style.line_height = parent.line_height.clone();
        }
        Some(WideResolution::Initial) => {
            style.line_height = None;
            style
                .raw_css_decls
                .insert("line-height".to_string(), "normal".to_string());
        }
        None => {}
    }
    // `border-radius: initial|inherit|…` is a shorthand over the four
    // corners: materialize the corners so the shorthand has a computed
    // value (initial corners are `0px`).
    let eff_radius = eff(
        "borderradius",
        style.border_radius.is_some()
            || style.border_top_left_radius.is_some()
            || style.border_top_right_radius.is_some()
            || style.border_bottom_left_radius.is_some()
            || style.border_bottom_right_radius.is_some(),
    );
    match eff_radius {
        Some(WideResolution::Initial) => {
            style.border_radius = Some(LengthPercentage::Points(0.0));
            style.border_top_left_radius = Some(LengthPercentage::Points(0.0));
            style.border_top_right_radius = Some(LengthPercentage::Points(0.0));
            style.border_bottom_right_radius = Some(LengthPercentage::Points(0.0));
            style.border_bottom_left_radius = Some(LengthPercentage::Points(0.0));
            style.border_top_left_radius_y = None;
            style.border_top_right_radius_y = None;
            style.border_bottom_right_radius_y = None;
            style.border_bottom_left_radius_y = None;
        }
        Some(WideResolution::Inherit) => {
            fn copy(
                dst: &mut Option<LengthPercentage>,
                src: &Option<LengthPercentage>,
            ) {
                *dst = Some(
                    src.clone()
                        .unwrap_or(LengthPercentage::Points(0.0)),
                );
            }
            if let Some(p) = parent_style {
                copy(&mut style.border_top_left_radius, &p.border_top_left_radius);
                copy(&mut style.border_top_right_radius, &p.border_top_right_radius);
                copy(&mut style.border_bottom_right_radius, &p.border_bottom_right_radius);
                copy(&mut style.border_bottom_left_radius, &p.border_bottom_left_radius);
                style.border_top_left_radius_y = p.border_top_left_radius_y.clone();
                style.border_top_right_radius_y = p.border_top_right_radius_y.clone();
                style.border_bottom_right_radius_y = p.border_bottom_right_radius_y.clone();
                style.border_bottom_left_radius_y = p.border_bottom_left_radius_y.clone();
            } else {
                copy(&mut style.border_top_left_radius, &None);
                copy(&mut style.border_top_right_radius, &None);
                copy(&mut style.border_bottom_right_radius, &None);
                copy(&mut style.border_bottom_left_radius, &None);
            }
            style.border_radius = style.border_top_left_radius.clone();
        }
        None => {}
    }
    expand_style_shorthands(style);
    applied
}

/// HTML Phase 3 boolean-attribute truthiness: present and not `false`/`"false"`.
pub fn attr_is_truthy(attrs: &std::collections::HashMap<String, serde_json::Value>, key: &str) -> bool {
    match attrs.get(key) {
        None | Some(serde_json::Value::Null) => false,
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::String(s)) => !s.trim().eq_ignore_ascii_case("false"),
        Some(_) => true,
    }
}

/// `inherit_text` is false inside `<table>` subtrees: cell-level inheritance is
/// owned by `table_node` (which keeps the UA `th`/`caption` defaults), so we
/// resolve units there but do not inject the outer cascade.
fn compute_one_node(
    node: &mut Node,
    ctx: &StyleContext,
    parent: &ComputedTextStyle,
    parent_vars: &std::collections::BTreeMap<String, String>,
    inherit_text: bool,
    parent_style: Option<&Style>,
    registered_props: &std::collections::BTreeMap<String, RegisteredCustomProperty>,
    is_root: bool,
) {
    let tag = node.tag.to_ascii_lowercase();
    // HTML Phase 2: `<abbr title>` only gets its dotted UA underline when
    // the attribute is present.
    let abbr_has_title = tag == "abbr" && node.attrs.contains_key("title");
    let ua = ua_text_defaults_for_node(&tag, abbr_has_title);
    // HTML Phase 2: `<bdo dir>` maps onto `direction` (lowest layer; the
    // author style below still wins when set).
    let bdo_dir = if tag == "bdo" {
        node.attrs
            .get("dir")
            .and_then(|v| v.as_str())
            .and_then(|d| match d.trim().to_ascii_lowercase().as_str() {
                "rtl" => Some(Direction::Rtl),
                "ltr" => Some(Direction::Ltr),
                _ => None,
            })
    } else {
        None
    };
    let is_special_node = is_special_node_tag(&tag);

    // Custom properties: own vars overlay inherited; resolve each own value
    // against the merged map (recursive refs and cycles handled there).
    let mut own_vars = parent_vars.clone();
    // `@property` registration: non-inheriting properties never copy the
    // parent value (they reset to `initial-value`); inheriting ones seed
    // `initial-value` wherever no propagated value exists yet (the root).
    for (name, reg) in registered_props {
        if !reg.inherits {
            own_vars.remove(name);
        }
        if !own_vars.contains_key(name) {
            if let Some(init) = reg.initial_value.as_deref() {
                if reg.is_valid_value(init) {
                    own_vars.insert(name.clone(), init.to_string());
                }
            }
        }
    }
    let base_vars = own_vars.clone();
    if let Some(style) = node.style.as_mut() {
        if !style.custom_properties.is_empty() {
            let raw_customs = std::mem::take(&mut style.custom_properties);
            for (k, v) in &raw_customs {
                own_vars.insert(k.clone(), v.clone());
            }
            for (k, raw) in &raw_customs {
                if let Some(resolved) =
                    crate::css_math::resolve_css_vars_preserving_time(raw, &own_vars)
                {
                    let is_runtime = crate::runtime_ctx::contains_time_var(&resolved)
                        || crate::runtime_ctx::contains_el_fn(&resolved);
                    // A value failing the registered syntax is invalid at
                    // computed-value time: fall back to inherited/initial.
                    let invalid = !is_runtime
                        && registered_props
                            .get(k)
                            .is_some_and(|reg| !reg.is_valid_value(&resolved));
                    if invalid {
                        match base_vars.get(k) {
                            Some(v) => {
                                own_vars.insert(k.clone(), v.clone());
                            }
                            None => {
                                own_vars.remove(k);
                            }
                        }
                    } else {
                        own_vars.insert(k.clone(), resolved);
                    }
                }
            }
        }
        // Stage A: font-size first, so `em` units elsewhere on this node use
        // the resolved size (em base = parent size for font-size itself).
        let font_key = style
            .raw_css_decls
            .keys()
            .find(|k| crate::style_string::norm_key(k) == "fontsize")
            .cloned();
        if let Some(fk) = font_key {
            if let Some(raw) = style.raw_css_decls.remove(&fk) {
                if let Some(sub) =
                    crate::css_math::resolve_css_vars_preserving_time(&raw, &own_vars)
                {
                    if crate::runtime_ctx::contains_time_var(&sub)
                        || crate::runtime_ctx::contains_el_fn(&sub)
                    {
                        style.raw_css_decls.insert(fk, sub);
                    } else {
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, parent.font_size);
                        // Evaluated `calc()` may go negative (literal negatives
                        // were rejected on the authored text); clamp to 0.
                        let num_part = evaluated
                            .trim()
                            .trim_end_matches("px")
                            .trim_end_matches('%');
                        let evaluated = match num_part.parse::<f32>() {
                            Ok(n) if n < 0.0 => "0px".to_string(),
                            _ => evaluated,
                        };
                        crate::style_string::apply_declaration(style, "font-size", &evaluated);
                    }
                } else if crate::runtime_ctx::contains_time_var(&raw)
                    || crate::runtime_ctx::contains_el_fn(&raw)
                {
                    style.raw_css_decls.insert(fk, raw);
                }
            }
        }
    }

    // CSS font-size cascade: own value > UA declaration > inherited > root.
    // A CSS-wide keyword (`font-size: inherit|initial|unset`, incl. via
    // `all`) outranks the UA declaration.
    let font_size_keyword = node.style.as_ref().and_then(|s| {
        effective_wide_keyword(&s.css_keywords, "fontsize", s.font_size.is_some())
    });
    let parent_line_height_px = match parent.line_height {
        Some(LengthPercentage::Points(m)) if m.is_finite() => Some(m * parent.font_size),
        _ => None,
    };
    let own_font_size = match font_size_keyword {
        Some(WideResolution::Inherit) => parent.font_size,
        Some(WideResolution::Initial) => ctx.root_font_size,
        None => match node.style.as_ref().and_then(|s| s.font_size.clone()) {
            Some(font_size) => ctx.resolve_font_size_with_line_height(
                font_size,
                parent.font_size,
                parent_line_height_px,
                if is_root {
                    parent_line_height_px
                } else {
                    parent.root_line_height_px
                },
            ),
            None => ua_font_size_for_tag(&tag, parent.font_size).unwrap_or(parent.font_size),
        },
    };
    let had_own_font_size = font_size_keyword.is_some()
        || node.style.as_ref().is_some_and(|s| s.font_size.is_some());

    // `lh`/`rlh` bases for this node: own computed line-height (explicit,
    // else inherited multiplier), and the root's (this node's own at the
    // root, the propagated value below it).
    let own_line_height_px = node
        .style
        .as_ref()
        .and_then(|s| s.line_height.clone())
        .and_then(|lh| match ctx.resolve_line_height(lh, own_font_size) {
            LengthPercentage::Points(m) if m.is_finite() => Some(m * own_font_size),
            _ => None,
        })
        .or(parent_line_height_px);
    let root_line_height_px = if is_root {
        own_line_height_px
    } else {
        parent.root_line_height_px
    };
    let node_ctx = ctx.with_line_heights(own_line_height_px, root_line_height_px);

    if let Some(style) = node.style.as_mut() {
        // Resolve `lh`/`rlh`/`ch`/`ex` inside calc()/free-form strings
        // against this node's derived line-height context.
        let ctx = &node_ctx;
        // Stage B: remaining deferred decls against own vars, then free-form
        // string fields that were typed-parsed with var()/math inside.
        // `direction` first (it may itself be deferred via var()): logical
        // properties and `text-align: start|end` resolve against it.
        let dir_key = style
            .raw_css_decls
            .keys()
            .find(|k| crate::style_string::norm_key(k) == "direction")
            .cloned();
        if let Some(dk) = dir_key {
            if let Some(raw) = style.raw_css_decls.remove(&dk) {
                if let Some(sub) =
                    crate::css_math::resolve_css_vars_preserving_time(&raw, &own_vars)
                {
                    if crate::runtime_ctx::contains_time_var(&sub)
                        || crate::runtime_ctx::contains_el_fn(&sub)
                    {
                        style.raw_css_decls.insert(dk, sub);
                    } else {
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                        crate::style_string::apply_declaration(style, "direction", &evaluated);
                    }
                } else if crate::runtime_ctx::contains_time_var(&raw)
                    || crate::runtime_ctx::contains_el_fn(&raw)
                {
                    style.raw_css_decls.insert(dk, raw);
                }
            }
        }
        let is_rtl = matches!(style.direction.or(parent.direction), Some(Direction::Rtl));
        if !style.raw_css_decls.is_empty() {
            let raw_decls = std::mem::take(&mut style.raw_css_decls);
            let mut kept_runtime = std::collections::BTreeMap::new();
            for (prop, raw_val) in &raw_decls {
                let sub =
                    crate::css_math::resolve_css_vars_preserving_time(raw_val, &own_vars);
                let Some(sub) = sub else {
                    if crate::runtime_ctx::contains_time_var(raw_val)
                        || crate::runtime_ctx::contains_el_fn(raw_val)
                    {
                        kept_runtime.insert(prop.clone(), raw_val.clone());
                    }
                    continue;
                };
                if crate::runtime_ctx::contains_time_var(&sub)
                    || crate::runtime_ctx::contains_el_fn(&sub)
                {
                    kept_runtime.insert(prop.clone(), sub);
                    continue;
                }
                if crate::style_string::norm_key(prop) == "fontsize" {
                    continue;
                }
                {
                    // `z-index` integer math needs `clamp(none, …)` bound
                    // handling the generic evaluator cannot express;
                    // invalid forms drop to no value.
                    // Deferred `flex` math (`calc(10px - 0.5em)`) evaluates
                    // to signed plain tokens; canonicalize (clamping
                    // negatives) instead of re-validating as fresh CSS.
                    if crate::style_string::norm_key(prop) == "lineheight" {
                        // Evaluated calc() may go negative; clamp to 0
                        // before validation (literal negatives rejected
                        // on the authored text).
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                        let num_part = evaluated
                            .trim()
                            .trim_end_matches("px")
                            .trim_end_matches('%');
                        let clamped = match num_part.parse::<f32>() {
                            Ok(n) if n < 0.0 => "0px".to_string(),
                            _ => evaluated,
                        };
                        crate::style_string::apply_declaration(style, prop, &clamped);
                        continue;
                    }
                    if crate::style_string::norm_key(prop) == "fontweight" {
                        // Evaluated `calc()`/`sign()` weights clamp to
                        // [1, 1000] (literal out-of-range weights were
                        // rejected on the authored text).
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                        let clamped = match evaluated.trim().parse::<f32>() {
                            Ok(n) if n.is_finite() => {
                                FontWeight::clamp_numeric(n).to_string()
                            }
                            _ => evaluated,
                        };
                        crate::style_string::apply_declaration(style, prop, &clamped);
                        continue;
                    }
                    if matches!(
                        crate::style_string::norm_key(prop).as_str(),
                        "fontstretch" | "fontvariationsettings"
                    ) {
                        // Font-relative units in font properties resolve
                        // against the *parent* font size.
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, parent.font_size);
                        let prop_nk = crate::style_string::norm_key(prop);
                        if prop_nk == "fontstretch" {
                            let num_part = evaluated.trim().trim_end_matches('%');
                            let clamped = match num_part.parse::<f32>() {
                                Ok(n) if n.is_finite() && n < 0.0 => "0%".to_string(),
                                _ => evaluated,
                            };
                            crate::style_string::apply_declaration(style, prop, &clamped);
                        } else {
                            crate::style_string::apply_declaration(style, prop, &evaluated);
                        }
                        continue;
                    }
                    if matches!(
                        crate::style_string::norm_key(prop).as_str(),
                        "columnwidth" | "columnrulewidth" | "columncount"
                    ) {
                        // Negative calc() results clamp to the minimum
                        // (0px / 0px / 1) before validation; literal
                        // negatives were rejected on the authored text.
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                        let num = evaluated.trim().trim_end_matches("px");
                        let clamped = match num.parse::<f32>() {
                            Ok(n) if n < 0.0 => {
                                if crate::style_string::norm_key(prop) == "columncount" {
                                    "1".to_string()
                                } else {
                                    "0px".to_string()
                                }
                            }
                            _ => evaluated,
                        };
                        crate::style_string::apply_declaration(style, prop, &clamped);
                        continue;
                    }
                    if crate::style_string::norm_key(prop) == "tabsize" {
                        // Negative calc() results clamp to 0 at computed
                        // time (literal negatives were rejected on the
                        // authored text).
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                        let clamped = if evaluated.trim().starts_with('-')
                            && evaluated.trim()[1..].trim_start().chars().next().is_some_and(|c| {
                                c.is_ascii_digit() || c == '.'
                            }) {
                            if evaluated.trim().ends_with('%') {
                                evaluated.clone()
                            } else if evaluated.trim().chars().any(|c| c.is_ascii_alphabetic()) {
                                "0px".to_string()
                            } else {
                                "0".to_string()
                            }
                        } else {
                            evaluated
                        };
                        crate::style_string::apply_declaration(style, prop, &clamped);
                        continue;
                    }
                    if crate::style_string::norm_key(prop) == "flex" {
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                        style.flex = Some(serde_json::Value::String(
                            canonicalize_flex_value(&evaluated),
                        ));
                        continue;
                    }
                    if crate::style_string::norm_key(prop) == "clippath" {
                        // Canonicalize (calc folding + radius clamping)
                        // before validation: evaluated `calc()` radii may
                        // go negative, which authored literals may not.
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                        let canonical = canonicalize_clip_path_shape(&evaluated);
                        crate::style_string::apply_declaration(style, prop, &canonical);
                        continue;
                    }
                    if matches!(
                        crate::style_string::norm_key(prop).as_str(),
                        "backgroundsize" | "masksize"
                    ) {
                        // Evaluated calc() sizes may go negative; clamp per
                        // layer before validation (literal negatives were
                        // already rejected on the authored text).
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                        let clamped = crate::values::split_top_level_commas(&evaluated)
                            .iter()
                            .map(|layer| clamp_size_layer_negatives(layer))
                            .collect::<Vec<String>>()
                            .join(", ");
                        crate::style_string::apply_declaration(style, prop, &clamped);
                        continue;
                    }
                    if matches!(
                        crate::style_string::norm_key(prop).as_str(),
                        "borderimageslice" | "borderimagewidth" | "borderimageoutset"
                    ) {
                        // Evaluated calc() results may go negative; clamp
                        // before validation (authored negatives rejected).
                        let evaluated =
                            crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                        let clamped = clamp_border_image_list(&evaluated, true);
                        crate::style_string::apply_declaration(style, prop, &clamped);
                        continue;
                    }
                    if crate::style_string::norm_key(prop) == "zindex" {
                        if sub.trim().eq_ignore_ascii_case("auto") {
                            crate::style_string::apply_declaration(style, prop, "auto");
                        } else if let Some(v) = eval_z_index_value(&sub, ctx, own_font_size) {
                            style.z_index = Some(v);
                        } else {
                            style.z_index = None;
                        }
                        continue;
                    }
                    let evaluated = crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);
                    // Logical properties deferred at parse time: rewrite to
                    // physical sides against the effective direction. Tokens
                    // come from `sub` (post-var) so mixed-unit calc() still
                    // reaches `apply_mixed_length_declaration` per physical side.
                    if let Some(expanded) = crate::style_string::expand_logical_declaration(
                        &crate::style_string::norm_key(prop),
                        &sub,
                        is_rtl,
                    ) {
                        for (phys, token) in expanded {
                            let ev = crate::css_math::eval_css_math_in_str(&token, ctx, own_font_size);
                            let handled = crate::css_math::contains_deferred_css_fn(&ev)
                                && apply_mixed_length_declaration(style, &phys, &token, ctx, own_font_size);
                            if !handled {
                                crate::style_string::apply_declaration(style, &phys, &ev);
                            }
                        }
                        continue;
                    }
                    // Mixed-unit math (`calc(100% - 48px)`, mixed `clamp(...)`)
                    // survives `eval_css_math_in_str` verbatim; store it as an
                    // affine `Calc` on layout length fields for Taffy to
                    // resolve against the containing block at layout time.
                    let handled = crate::css_math::contains_deferred_css_fn(&evaluated)
                        && apply_mixed_length_declaration(style, prop, &sub, ctx, own_font_size);
                    if !handled {
                        crate::style_string::apply_declaration(style, prop, &evaluated);
                    }
                }
            }
            style.raw_css_decls.extend(kept_runtime);
        }
        // `text-align: start|end` resolves against the effective direction
        // here so renderers only ever see left/right/center/justify.
        match style.text_align {
            Some(TextAlign::Start) => {
                style.text_align = Some(if is_rtl { TextAlign::Right } else { TextAlign::Left });
            }
            Some(TextAlign::End) => {
                style.text_align = Some(if is_rtl { TextAlign::Left } else { TextAlign::Right });
            }
            _ => {}
        }
        for slot in [
            &mut style.background,
            &mut style.background_image,
            &mut style.background_size,
            &mut style.mask_size,
            &mut style.box_shadow,
            &mut style.text_shadow,
            &mut style.transform,
            &mut style.filter,
            &mut style.backdrop_filter,
            &mut style.clip_path,
            &mut style.border,
            &mut style.outline,
            &mut style.border_top,
            &mut style.border_right,
            &mut style.border_bottom,
            &mut style.border_left,
        ] {
            if let Some(raw) = slot.clone() {
                if crate::css_math::contains_deferred_css_fn(&raw) {
                    if let Some(sub) = crate::css_math::resolve_css_vars(&raw, &own_vars) {
                        *slot = Some(crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size));
                    }
                }
            }
        }
        // Phase 8 computed values: counter lists materialize their default
        // step (reset/set 0, increment 1) and fold math tokens; `column-count`
        // folds math to an integer; `column-rule-width` folds math and clamps
        // negatives. `cqw` resolves against the immediate parent's definite
        // width (shortcut: nearest-ancestor container widths are not tracked).
        {
            let container_w = parent_style.and_then(|p| match p.width {
                Some(LengthPercentageAuto::Points(w)) if w > 0.0 => Some(w),
                _ => None,
            });
            let eval_num = |raw: &str| -> Option<String> {
                let substituted = substitute_cqw(raw, container_w);
                let evaluated =
                    crate::css_math::eval_css_math_in_str(&substituted, ctx, own_font_size);
                let num = evaluated
                    .trim()
                    .trim_end_matches("px")
                    .trim_end_matches('%')
                    .trim();
                num.parse::<f32>().ok().map(|n| format_number(n))
            };
            for (slot, allow_reversed, default) in [
                (&mut style.counter_reset, true, "0"),
                (&mut style.counter_increment, false, "1"),
                (&mut style.counter_set, false, "0"),
            ] {
                if let Some(raw) = slot.clone() {
                    let raw = crate::css_math::resolve_css_vars(&raw, &own_vars)
                        .unwrap_or(raw);
                    if let Some(items) =
                        crate::style_string::parse_counter_list(&raw, allow_reversed)
                    {
                        if items.is_empty() {
                            *slot = Some("none".to_string());
                        } else {
                            let mut out: Vec<String> = Vec::with_capacity(items.len());
                            for item in &items {
                                let name = if item.reversed {
                                    format!("reversed({})", item.name)
                                } else {
                                    item.name.clone()
                                };
                                match &item.value {
                                    None => {
                                        if item.reversed {
                                            out.push(name);
                                        } else {
                                            out.push(format!("{name} {default}"));
                                        }
                                    }
                                    Some(tok) => {
                                        let v = if crate::css_math::contains_deferred_css_fn(tok)
                                        {
                                            eval_num(tok).unwrap_or_else(|| tok.clone())
                                        } else {
                                            tok.clone()
                                        };
                                        out.push(format!("{name} {v}"));
                                    }
                                }
                            }
                            *slot = Some(out.join(" "));
                        }
                    }
                }
            }
            if let Some(raw) = style.column_count.clone() {
                if crate::css_math::contains_deferred_css_fn(&raw) {
                    let substituted = substitute_cqw(&raw, container_w);
                    let evaluated = crate::css_math::eval_css_math_in_str(
                        &substituted,
                        ctx,
                        own_font_size,
                    );
                    if let Ok(n) = evaluated.trim().parse::<f32>() {
                        style.column_count =
                            Some(format_number(n.round().max(1.0)));
                    }
                }
            }
            if let Some(raw) = style.column_rule_width.clone() {
                if crate::css_math::contains_deferred_css_fn(&raw) {
                    let substituted = substitute_cqw(&raw, container_w);
                    let evaluated = crate::css_math::eval_css_math_in_str(
                        &substituted,
                        ctx,
                        own_font_size,
                    );
                    let num = evaluated
                        .trim()
                        .trim_end_matches("px")
                        .trim();
                    if let Ok(n) = num.parse::<f32>() {
                        style.column_rule_width =
                            Some(format!("{}px", format_number(n.max(0.0))));
                    }
                }
            }
        }
        expand_style_shorthands(style);
        resolve_style_lengths(style, ctx, own_font_size);
    }

    resolve_animation_lengths(&mut node.animations, &node_ctx, own_font_size, parent.font_size);

    // CSS-wide keywords resolve against concrete typed values (lengths
    // already resolved above; inherited copies come from the parent's
    // resolved style, whose lengths are likewise resolved).
    let mut kw_applied = std::collections::BTreeSet::new();
    if let Some(style) = node.style.as_mut() {
        kw_applied = resolve_css_wide_keywords(style, ctx, parent, parent_style);
    }

    let mut next = parent.clone();
    next.font_size = own_font_size;
    next.root_line_height_px = root_line_height_px;

    if inherit_text {
        let style = node.style.get_or_insert_with(Style::default);

        let own_weight = style.font_weight;
        let font_weight = own_weight
            .map(|w| w.resolve_relative(parent.font_weight))
            .or(ua.font_weight)
            .unwrap_or(parent.font_weight);

        // Engine nodes (ticker, captions, counter, math, …) own their internal
        // typography. Only an explicit size/weight overrides it; inherited
        // metrics would otherwise replace their designed defaults.
        if !is_special_node || had_own_font_size {
            style.font_size = Some(LengthPercentage::Points(own_font_size));
        }
        if !is_special_node {
            style.font_weight = Some(FontWeight::Numeric(font_weight));
        }

        // HTML Phase 2 UA layer for `color` (`mark` black, `a` #0000ee):
        // own value > UA declaration > inherited.
        // HTML Phase 3: `<button>`/open `<dialog>` UA color is black;
        // `<meter>` keeps `color` unset when the author left it unset so
        // the painter's band color (or an explicit author color) wins.
        let author_color = style.color;
        let dialog_open_for_color =
            tag == "dialog" && attr_is_truthy(&node.attrs, "open");
        let color = if author_color.is_some() || kw_applied.contains("color") {
            author_color.unwrap_or(parent.color)
        } else if tag == "button" || dialog_open_for_color {
            Color::BLACK
        } else {
            ua.color.unwrap_or(parent.color)
        };
        // HTML Phase 5: static form controls (input/textarea/select) also
        // keep `color` unset when unauthored — the painter's defaults
        // (dark text #111111 on the white control fill, blue accent) must
        // win over the inherited root color, which is usually white and
        // would paint invisible white-on-white control text.
        let form_control_no_inherit = matches!(tag.as_str(), "input" | "textarea" | "select")
            && author_color.is_none()
            && !kw_applied.contains("color");
        if !form_control_no_inherit
            && !(tag == "meter" && author_color.is_none() && !kw_applied.contains("color"))
        {
            style.color = Some(color);
        }

        if style.font_family.is_none() && !kw_applied.contains("fontfamily") {
            // UA sheet: <pre>/<code>/<kbd>/<samp> default to monospace.
            style.font_family = Some(match ua.font_family {
                Some(family) => family.to_string(),
                None => parent.font_family.clone(),
            });
        }

        // HTML Phase 2 UA sheet (lowest layer — only when the author left
        // the corresponding property unset): `mark` highlight/background,
        // text-decoration line/style, and sub/sup baseline shift. None of
        // these inherit.
        if style.background_color.is_none() && !kw_applied.contains("backgroundcolor") {
            if let Some(bg) = ua.background_color {
                style.background_color = Some(bg);
            }
        }
        if style.text_decoration_line.is_none() && !kw_applied.contains("textdecorationline") {
            if let Some(line) = ua.text_decoration_line {
                style.text_decoration_line = Some(line);
            }
        }
        if style.text_decoration_style.is_none() && !kw_applied.contains("textdecorationstyle") {
            if let Some(ds) = ua.text_decoration_style {
                style.text_decoration_style = Some(ds);
            }
        }
        if style.baseline_shift.is_none() && !kw_applied.contains("baselineshift") {
            if let Some(shift_em) = ua.baseline_shift_em {
                style.baseline_shift =
                    Some(LengthPercentage::Points(shift_em * own_font_size));
            }
        }
        // HTML Phase 1 UA sheet (lowest layer — only when the author left
        // the corresponding margin unset): <blockquote>/<figure> get 40px
        // inline margins, <dd> a 40px inline-start margin. Logical sides
        // resolve against the effective direction.
        {
            let no_margin_kw = !kw_applied.iter().any(|k| k.starts_with("margin"));
            let can_left = style.margin.is_none() && style.margin_left.is_none() && no_margin_kw;
            let can_right =
                style.margin.is_none() && style.margin_right.is_none() && no_margin_kw;
            let m40 = || LengthPercentageAuto::Points(40.0);
            match tag.as_str() {
                "blockquote" | "figure" => {
                    if can_left {
                        style.margin_left = Some(m40());
                    }
                    if can_right {
                        style.margin_right = Some(m40());
                    }
                }
                "dd" => {
                    let rtl = matches!(
                        style.direction.or(parent.direction),
                        Some(Direction::Rtl)
                    );
                    if rtl {
                        if can_right {
                            style.margin_right = Some(m40());
                        }
                    } else if can_left {
                        style.margin_left = Some(m40());
                    }
                }
                _ => {}
            }
        }
        // HTML Phase 3 UA sheet (lowest layer — only when the author left
        // the corresponding property unset): button chrome, fieldset box,
        // open dialog box, summary disclosure indent, legend inline padding.
        {
            use crate::style::{AlignItems, Display, JustifyContent};
            let no_kw = |name: &str| !kw_applied.contains(name);
            let no_padding_kw = !kw_applied.iter().any(|k| k.starts_with("padding"));
            let can_padding = style.padding.is_none() && no_padding_kw;
            let pts = |v: f32| Some(LengthPercentage::Points(v));
            let fill_padding = |style: &mut Style, top: f32, right: f32, bottom: f32, left: f32| {
                if can_padding {
                    if style.padding_top.is_none() {
                        style.padding_top = pts(top);
                    }
                    if style.padding_right.is_none() {
                        style.padding_right = pts(right);
                    }
                    if style.padding_bottom.is_none() {
                        style.padding_bottom = pts(bottom);
                    }
                    if style.padding_left.is_none() {
                        style.padding_left = pts(left);
                    }
                }
            };
            let dialog_open = tag == "dialog" && attr_is_truthy(&node.attrs, "open");
            match tag.as_str() {
                "button" => {
                    if style.display.is_none() && no_kw("display") {
                        style.display = Some(Display::InlineFlex);
                    }
                    if style.align_items.is_none() && no_kw("alignitems") {
                        style.align_items = Some(AlignItems::Center);
                    }
                    if style.justify_content.is_none() && no_kw("justifycontent") {
                        style.justify_content = Some(JustifyContent::Center);
                    }
                    if style.text_align.is_none() && no_kw("textalign") {
                        style.text_align = Some(TextAlign::Center);
                    }
                    fill_padding(style, 6.0, 14.0, 6.0, 14.0);
                    if style.border.is_none() && no_kw("border") {
                        style.border = Some("1px solid #767676".to_string());
                    }
                    if style.border_radius.is_none() && no_kw("borderradius") {
                        style.border_radius = pts(4.0);
                    }
                    if style.background_color.is_none() && no_kw("backgroundcolor") {
                        style.background_color = Color::parse("#efefef");
                    }
                }
                "fieldset" => {
                    if style.display.is_none() && no_kw("display") {
                        style.display = Some(Display::Block);
                    }
                    if style.border.is_none() && no_kw("border") {
                        style.border = Some("1px solid #c0c0c0".to_string());
                    }
                    if style.border_radius.is_none() && no_kw("borderradius") {
                        style.border_radius = pts(2.0);
                    }
                    fill_padding(style, 10.0, 12.0, 12.0, 12.0);
                }
                "legend" => {
                    if style.display.is_none() && no_kw("display") {
                        style.display = Some(Display::Block);
                    }
                    if can_padding {
                        if style.padding_left.is_none() {
                            style.padding_left = pts(2.0);
                        }
                        if style.padding_right.is_none() {
                            style.padding_right = pts(2.0);
                        }
                    }
                }
                "summary" => {
                    if style.display.is_none() && no_kw("display") {
                        style.display = Some(Display::Block);
                    }
                    if can_padding && style.padding_left.is_none() {
                        style.padding_left = pts(18.0);
                    }
                }
                "form" | "details" => {
                    if style.display.is_none() && no_kw("display") {
                        style.display = Some(Display::Block);
                    }
                }
                "meter" => {
                    if style.border_radius.is_none() && no_kw("borderradius") {
                        style.border_radius = pts(8.0);
                    }
                }
                "dialog" if dialog_open => {
                    if style.display.is_none() && no_kw("display") {
                        style.display = Some(Display::Block);
                    }
                    if style.background_color.is_none() && no_kw("backgroundcolor") {
                        style.background_color = Some(Color::WHITE);
                    }
                    if style.border.is_none() && no_kw("border") {
                        style.border = Some("1px solid #000000".to_string());
                    }
                    if style.border_radius.is_none() && no_kw("borderradius") {
                        style.border_radius = pts(6.0);
                    }
                    if style.box_shadow.is_none() && no_kw("boxshadow") {
                        style.box_shadow =
                            Some("0 4px 16px rgba(0, 0, 0, 0.25)".to_string());
                    }
                    fill_padding(style, 16.0, 16.0, 16.0, 16.0);
                }
                _ => {}
            }
        }
        let font_style = style
            .font_style
            .or(ua.font_style)
            .or(parent.font_style);
        // Computed `oblique` angles clamp to [-90, 90]; `oblique 0deg`
        // computes to `normal`.
        let normalize_oblique = |fs: Option<FontStyle>| match fs {
            Some(FontStyle::Oblique(Some(a))) => {
                let a = a.clamp(-90.0, 90.0);
                if a.abs() < 1e-6 {
                    Some(FontStyle::Normal)
                } else {
                    Some(FontStyle::Oblique(Some(a)))
                }
            }
            other => other,
        };
        style.font_style = normalize_oblique(style.font_style);
        if style.font_style.is_none() && !kw_applied.contains("fontstyle") {
            style.font_style = normalize_oblique(font_style);
        }
        if style.line_height.is_none() && !kw_applied.contains("lineheight") {
            style.line_height = parent.line_height.clone();
        }
        if style.letter_spacing.is_none() && !kw_applied.contains("letterspacing") {
            style.letter_spacing = parent.letter_spacing.clone();
        }
        if style.word_spacing.is_none() && !kw_applied.contains("wordspacing") {
            style.word_spacing = parent.word_spacing.clone();
        }
        if style.text_align.is_none() && !kw_applied.contains("textalign") {
            style.text_align = ua.text_align.or(parent.text_align);
        }
        if style.direction.is_none() && !kw_applied.contains("direction") {
            style.direction = bdo_dir.or(parent.direction);
        }
        if style.text_transform.is_none() && !kw_applied.contains("texttransform") {
            style.text_transform = parent.text_transform;
        }
        if style.font_variant_numeric.is_none() && !kw_applied.contains("fontvariantnumeric") {
            style.font_variant_numeric = parent.font_variant_numeric;
        }
        if style.text_wrap.is_none() && !kw_applied.contains("textwrap") {
            style.text_wrap = parent.text_wrap;
        }
        if style.font_feature_settings.is_none() && !kw_applied.contains("fontfeaturesettings") {
            style.font_feature_settings = parent.font_feature_settings.clone();
        }
        if style.text_shadow.is_none() && !kw_applied.contains("textshadow") {
            style.text_shadow = parent.text_shadow.clone();
        }
        if style.white_space.is_none() && !kw_applied.contains("whitespace") {
            // HTML Phase 1 UA sheet: <pre> preserves whitespace (UA layer
            // beats inheritance but loses to any author value above).
            style.white_space = if tag == "pre" {
                Some(WhiteSpace::Pre)
            } else {
                parent.white_space
            };
            if tag == "pre" {
                style.white_space_collapse = Some(crate::style::WhiteSpaceCollapse::Preserve);
            }
        }
        if style.word_break.is_none() && !kw_applied.contains("wordbreak") {
            style.word_break = parent.word_break;
        }
        if style.overflow_wrap.is_none() && !kw_applied.contains("overflowwrap") {
            style.overflow_wrap = parent.overflow_wrap;
        }
        if style.visibility.is_none() && !kw_applied.contains("visibility") {
            style.visibility = parent.visibility;
        }
        if style.image_rendering.is_none() && !kw_applied.contains("imagerendering") {
            style.image_rendering = parent.image_rendering;
        }
        if style.empty_cells.is_none() && !kw_applied.contains("emptycells") {
            style.empty_cells = parent.empty_cells;
        }
        // Phase 6 inherited typography (`text-decoration-line` is NOT
        // inherited and is deliberately absent here).
        macro_rules! inherit_new {
            ($field:ident, $norm:expr) => {
                if style.$field.is_none() && !kw_applied.contains($norm) {
                    style.$field = parent.$field.clone();
                }
            };
        }
        inherit_new!(font_stretch, "fontstretch");
        inherit_new!(font_kerning, "fontkerning");
        inherit_new!(font_variant_caps, "fontvariantcaps");
        inherit_new!(font_variant_ligatures, "fontvariantligatures");
        inherit_new!(font_variation_settings, "fontvariationsettings");
        inherit_new!(text_indent, "textindent");
        inherit_new!(text_align_last, "textalignlast");
        inherit_new!(tab_size, "tabsize");
        inherit_new!(text_underline_offset, "textunderlineoffset");
        inherit_new!(text_underline_position, "textunderlineposition");
        inherit_new!(text_decoration_skip_ink, "textdecorationskipink");
        inherit_new!(text_wrap_mode, "textwrapmode");
        inherit_new!(text_wrap_style, "textwrapstyle");
        inherit_new!(white_space_collapse, "whitespacecollapse");
        inherit_new!(webkit_text_fill_color, "webkittextfillcolor");
        // Phase 8 inherited list-style longhands (counters/columns are NOT
        // inherited and stay absent here).
        inherit_new!(list_style_type, "liststyletype");
        inherit_new!(list_style_position, "liststyleposition");
        inherit_new!(list_style_image, "liststyleimage");
        // Bidirectional wrap/whitespace synchronization after inheritance:
        // derive whichever side is missing from the other.
        if style.text_wrap.is_none()
            && (style.text_wrap_mode.is_some() || style.text_wrap_style.is_some())
        {
            style.text_wrap = Some(match (style.text_wrap_mode, style.text_wrap_style) {
                (Some(crate::style::TextWrapMode::Nowrap), _) => crate::style::TextWrap::Nowrap,
                (_, Some(crate::style::TextWrapStyle::Balance)) => {
                    crate::style::TextWrap::Balance
                }
                (_, Some(crate::style::TextWrapStyle::Pretty)) => {
                    crate::style::TextWrap::Pretty
                }
                (_, Some(crate::style::TextWrapStyle::Stable)) => {
                    crate::style::TextWrap::Stable
                }
                _ => crate::style::TextWrap::Wrap,
            });
        }
        if style.text_wrap_mode.is_none() {
            if let Some(tw) = style.text_wrap {
                style.text_wrap_mode = Some(
                    if tw == crate::style::TextWrap::Nowrap {
                        crate::style::TextWrapMode::Nowrap
                    } else {
                        crate::style::TextWrapMode::Wrap
                    },
                );
            }
        }
        if style.white_space_collapse.is_none() {
            style.white_space_collapse = style.white_space.map(|ws| match ws {
                WhiteSpace::Normal | WhiteSpace::Nowrap => {
                    crate::style::WhiteSpaceCollapse::Collapse
                }
                WhiteSpace::Pre | WhiteSpace::PreWrap => {
                    crate::style::WhiteSpaceCollapse::Preserve
                }
                WhiteSpace::PreLine => crate::style::WhiteSpaceCollapse::PreserveBreaks,
            });
        }
        if style.white_space.is_none() {
            let nowrap = matches!(
                style.text_wrap_mode,
                Some(crate::style::TextWrapMode::Nowrap)
            ) || style.text_wrap == Some(crate::style::TextWrap::Nowrap);
            style.white_space = style.white_space_collapse.map(|c| match c {
                crate::style::WhiteSpaceCollapse::Collapse => {
                    if nowrap { WhiteSpace::Nowrap } else { WhiteSpace::Normal }
                }
                crate::style::WhiteSpaceCollapse::Preserve => {
                    if nowrap { WhiteSpace::Pre } else { WhiteSpace::PreWrap }
                }
                crate::style::WhiteSpaceCollapse::PreserveBreaks => WhiteSpace::PreLine,
                crate::style::WhiteSpaceCollapse::PreserveSpaces
                | crate::style::WhiteSpaceCollapse::BreakSpaces => WhiteSpace::PreWrap,
            });
        }

        next.font_family = style
            .font_family
            .clone()
            .unwrap_or_else(|| parent.font_family.clone());
        next.font_weight = if is_special_node && own_weight.is_none() {
            parent.font_weight
        } else {
            font_weight
        };
        next.font_style = style.font_style;
        next.color = color;
        next.line_height = style.line_height.clone();
        next.letter_spacing = style.letter_spacing.clone();
        next.word_spacing = style.word_spacing.clone();
        next.text_align = style.text_align;
        next.direction = style.direction;
        next.text_transform = style.text_transform;
        next.font_variant_numeric = style.font_variant_numeric;
        next.text_wrap = style.text_wrap;
        next.font_feature_settings = style.font_feature_settings.clone();
        next.text_shadow = style.text_shadow.clone();
        next.white_space = style.white_space;
        next.word_break = style.word_break;
        next.overflow_wrap = style.overflow_wrap;
        next.visibility = style.visibility;
        next.image_rendering = style.image_rendering;
        next.empty_cells = style.empty_cells;
        next.list_style_type = style.list_style_type.clone();
        next.list_style_position = style.list_style_position;
        next.list_style_image = style.list_style_image.clone();
        next.font_stretch = style.font_stretch.clone();
        next.font_kerning = style.font_kerning;
        next.font_variant_caps = style.font_variant_caps;
        next.font_variant_ligatures = style.font_variant_ligatures;
        next.font_variation_settings = style.font_variation_settings.clone();
        next.text_indent = style.text_indent.clone();
        next.text_align_last = style.text_align_last;
        next.tab_size = style.tab_size.clone();
        next.text_underline_offset = style.text_underline_offset.clone();
        next.text_underline_position = style.text_underline_position;
        next.text_decoration_skip_ink = style.text_decoration_skip_ink;
        next.text_wrap_mode = style.text_wrap_mode;
        next.text_wrap_style = style.text_wrap_style;
        next.white_space_collapse = style.white_space_collapse;
        next.webkit_text_fill_color = style.webkit_text_fill_color;
    } else if had_own_font_size {
        // Table internals keep their own explicit size, but inherit the rest
        // through `table_node`'s cascade.
        if let Some(style) = node.style.as_mut() {
            style.font_size = Some(LengthPercentage::Points(own_font_size));
        }
    }

    // Stage C: resolve deferred `currentcolor` declarations against this
    // node's computed color (own, else inherited). `color: currentcolor`
    // itself resolves to the inherited color.
    if let Some(style) = node.style.as_mut() {
        resolve_currentcolor_decls(style, parent.color);
    }

    // `<table>` is a cascade boundary: the table itself inherits, but its
    // internals keep table_node's own th/caption cascade.
    let child_inherit = inherit_text && tag != "table";
    // Snapshot the resolved parent style for explicit `inherit` on any
    // property (load-time clone; never on the render hot path).
    let parent_style_snapshot = node.style.clone();
    for child in &mut node.children {
        compute_one_node(
            child,
            ctx,
            &next,
            &own_vars,
            child_inherit,
            parent_style_snapshot.as_ref(),
            registered_props,
            false,
        );
    }
}

fn map_lp<F>(slot: &mut Option<LengthPercentage>, f: F)
where
    F: Fn(LengthPercentage) -> LengthPercentage,
{
    if let Some(value) = slot.as_ref() {
        *slot = Some(f(value.clone()));
    }
}

fn map_lpa<F>(slot: &mut Option<LengthPercentageAuto>, f: F)
where
    F: Fn(LengthPercentageAuto) -> LengthPercentageAuto,
{
    if let Some(value) = slot.as_ref() {
        *slot = Some(f(value.clone()));
    }
}

fn resolve_edges(edges: &mut BoxEdges, ctx: &StyleContext, em_base: f32) {
    edges.top = ctx.resolve_length(edges.top.clone(), em_base);
    edges.right = ctx.resolve_length(edges.right.clone(), em_base);
    edges.bottom = ctx.resolve_length(edges.bottom.clone(), em_base);
    edges.left = ctx.resolve_length(edges.left.clone(), em_base);
}

fn clamp_lp_non_negative(lp: LengthPercentage) -> LengthPercentage {
    match lp {
        LengthPercentage::Points(p) if p < 0.0 => LengthPercentage::Points(0.0),
        LengthPercentage::Percent(p) if p < 0.0 => LengthPercentage::Percent(0.0),
        other => other,
    }
}

fn clamp_lpa_non_negative(lp: LengthPercentageAuto) -> LengthPercentageAuto {
    match lp {
        LengthPercentageAuto::Points(p) if p < 0.0 => LengthPercentageAuto::Points(0.0),
        LengthPercentageAuto::Percent(p) if p < 0.0 => LengthPercentageAuto::Percent(0.0),
        other => other,
    }
}

fn resolve_style_lengths(style: &mut Style, ctx: &StyleContext, own_font_size: f32) {
    // `opacity` clamps to [0, 1] at computed-value time.
    if let Some(o) = style.opacity {
        style.opacity = Some(o.clamp(0.0, 1.0));
    }
    // Layout lengths that may legitimately remain percentages for Taffy.
    // Sizing properties are non-negative: negative `calc()` results clamp
    // to zero here (literal negatives were already rejected at parse time).
    map_lpa(&mut style.flex_basis, |v| clamp_lpa_non_negative(ctx.resolve_length_auto(v, own_font_size)));
    map_lpa(&mut style.width, |v| clamp_lpa_non_negative(ctx.resolve_length_auto(v, own_font_size)));
    map_lpa(&mut style.height, |v| clamp_lpa_non_negative(ctx.resolve_length_auto(v, own_font_size)));
    map_lpa(&mut style.min_width, |v| clamp_lpa_non_negative(ctx.resolve_length_auto(v, own_font_size)));
    map_lpa(&mut style.min_height, |v| clamp_lpa_non_negative(ctx.resolve_length_auto(v, own_font_size)));
    map_lpa(&mut style.max_width, |v| clamp_lpa_non_negative(ctx.resolve_length_auto(v, own_font_size)));
    map_lpa(&mut style.max_height, |v| clamp_lpa_non_negative(ctx.resolve_length_auto(v, own_font_size)));
    map_lpa(&mut style.margin, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.margin_top, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.margin_right, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.margin_bottom, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.margin_left, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.top, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.right, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.bottom, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.left, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.x, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.y, |v| ctx.resolve_length_auto(v, own_font_size));

    if let Some(edges) = style.padding.as_mut() {
        resolve_edges(edges, ctx, own_font_size);
        edges.top = clamp_lp_non_negative(edges.top.clone());
        edges.right = clamp_lp_non_negative(edges.right.clone());
        edges.bottom = clamp_lp_non_negative(edges.bottom.clone());
        edges.left = clamp_lp_non_negative(edges.left.clone());
    }
    for slot in [
        &mut style.padding_top,
        &mut style.padding_right,
        &mut style.padding_bottom,
        &mut style.padding_left,
        &mut style.gap,
        &mut style.row_gap,
        &mut style.column_gap,
        &mut style.grid_gap,
        &mut style.grid_row_gap,
        &mut style.grid_column_gap,
        &mut style.border_radius,
        &mut style.border_top_left_radius,
        &mut style.border_top_right_radius,
        &mut style.border_bottom_left_radius,
        &mut style.border_bottom_right_radius,
        &mut style.border_top_left_radius_y,
        &mut style.border_top_right_radius_y,
        &mut style.border_bottom_left_radius_y,
        &mut style.border_bottom_right_radius_y,
        &mut style.border_width,
        &mut style.border_top_width,
        &mut style.border_right_width,
        &mut style.border_bottom_width,
        &mut style.border_left_width,
        &mut style.outline_width,
        &mut style.text_stroke_width,
        &mut style.border_spacing,
        &mut style.text_decoration_thickness,
    ] {
        map_lp(slot, |v| clamp_lp_non_negative(ctx.resolve_length(v, own_font_size)));
    }
    for slot in [
        &mut style.letter_spacing,
        &mut style.word_spacing,
        &mut style.outline_offset,
        &mut style.baseline_shift,
    ] {
        map_lp(slot, |v| ctx.resolve_length(v, own_font_size));
    }
    // Phase 6 lengths: `text-indent`/`text-underline-offset` may be
    // negative; `tab-size` lengths clamp at zero.
    if let Some(ti) = style.text_indent.as_mut() {
        ti.length = ctx.resolve_length(ti.length.clone(), own_font_size);
    }
    if let Some(crate::style::TextUnderlineOffset::Length(lp)) =
        style.text_underline_offset.as_mut()
    {
        *lp = ctx.resolve_length(lp.clone(), own_font_size);
    }
    if let Some(crate::style::TabSize::Length(lp)) = style.tab_size.as_mut() {
        *lp = clamp_lp_non_negative(ctx.resolve_length(lp.clone(), own_font_size));
    }

    // `fontSize` was handled before this function ran.
    if let Some(line_height) = style.line_height.clone() {
        style.line_height = Some(ctx.resolve_line_height(line_height, own_font_size));
    }

    if let Some(Perspective::Length(raw)) = style.perspective.as_ref() {
        if let Ok(length) = parse_length_token(raw) {
            let resolved = match length {
                LengthPercentage::Points(px) => Some(px),
                LengthPercentage::Percent(pct) => {
                    Some(ctx.viewport_width.min(ctx.viewport_height) * pct)
                }
                LengthPercentage::Relative(rel) => {
                    Some(ctx.resolve_relative(rel, own_font_size))
                }
                LengthPercentage::Calc(calc) => {
                    Some(calc.evaluate(ctx.viewport_width.min(ctx.viewport_height)))
                }
            };
            if let Some(px) = resolved {
                style.perspective = Some(Perspective::Number(px));
            }
        }
    }

    // Phase 8: `column-width` calc() with no percentage component folds
    // against the element's own font size (percentages are invalid here).
    map_lpa(&mut style.column_width, |v| {
        match v {
            LengthPercentageAuto::Calc(calc) if calc.pct == 0.0 => {
                LengthPercentageAuto::Points(calc.evaluate(own_font_size).max(0.0))
            }
            other => clamp_lpa_non_negative(ctx.resolve_length_auto(other, own_font_size)),
        }
    });
    for slot in [
        &mut style.grid_template_columns,
        &mut style.grid_template_rows,
        &mut style.grid_auto_columns,
        &mut style.grid_auto_rows,
        &mut style.columns,
        &mut style.list_style_image,
        &mut style.column_rule_width,
        &mut style.border,
        &mut style.border_top,
        &mut style.border_right,
        &mut style.border_bottom,
        &mut style.border_left,
        &mut style.outline,
        &mut style.box_shadow,
        &mut style.text_shadow,
        &mut style.text_stroke,
        &mut style.object_position,
        &mut style.transform,
        &mut style.transform_origin,
        &mut style.perspective_origin,
        &mut style.clip_path,
        &mut style.filter,
        &mut style.backdrop_filter,
        &mut style.background,
        &mut style.background_image,
        &mut style.background_position,
        &mut style.background_position_x,
        &mut style.background_position_y,
        &mut style.background_size,
        &mut style.border_image,
        &mut style.border_image_source,
        &mut style.border_image_slice,
        &mut style.border_image_width,
        &mut style.border_image_outset,
        &mut style.mask,
        &mut style.mask_image,
        &mut style.mask_size,
        &mut style.mask_position,
        &mut style.translate,
        &mut style.scale,
        &mut style.rotate,
        &mut style.offset,
        &mut style.offset_path,
        &mut style.offset_distance,
        &mut style.offset_rotate,
        &mut style.offset_anchor,
        &mut style.offset_position,
    ] {
        if let Some(raw) = slot.as_ref() {
            *slot = Some(normalize_relative_units(raw, ctx, own_font_size));
        }
    }

    // `flex` is a JSON value that may be a string shorthand.
    if let Some(serde_json::Value::String(raw)) = style.flex.as_ref() {
        let normalized = normalize_relative_units(raw, ctx, own_font_size);
        let canonical = canonicalize_flex_value(&normalized);
        style.flex = Some(serde_json::Value::String(canonical));
    }

    // `<position>` longhands serialize canonically (keyword + offset forms
    // collapse to percentage/length pairs) at computed-value time.
    for slot in [
        &mut style.background_position,
        &mut style.object_position,
        &mut style.mask_position,
        &mut style.offset_anchor,
        &mut style.offset_position,
    ] {
        if let Some(raw) = slot.as_ref() {
            *slot = Some(canonicalize_position_value(raw));
        }
    }

    // Phase 7: single-axis `background-position-x`/`-y` canonicalize per
    // layer (axis keywords collapse to percentages; edge+offset pairs fold
    // via `position_with_offset`).
    if let Some(raw) = style.background_position_x.clone() {
        style.background_position_x = Some(canonicalize_position_axis_value(&raw, true));
    }
    if let Some(raw) = style.background_position_y.clone() {
        style.background_position_y = Some(canonicalize_position_axis_value(&raw, false));
    }

    // Phase 7: `border-image-slice`/`-width`/`-outset` clamp negative
    // calc() results to zero at computed-value time (authored negative
    // literals were already rejected at parse time).
    if let Some(raw) = style.border_image_slice.clone() {
        style.border_image_slice = Some(clamp_border_image_list(&raw, false));
    }
    if let Some(raw) = style.border_image_width.clone() {
        style.border_image_width = Some(clamp_border_image_list(&raw, true));
    }
    if let Some(raw) = style.border_image_outset.clone() {
        style.border_image_outset = Some(clamp_border_image_list(&raw, false));
    }

    let box_dims = resolve_origin_reference_box(style);
    if let Some(raw) = style.transform_origin.as_ref() {
        style.transform_origin = Some(canonicalize_origin_value(raw, box_dims, true));
    }
    if let Some(raw) = style.perspective_origin.as_ref() {
        style.perspective_origin = Some(canonicalize_origin_value(raw, box_dims, false));
    }

    if let Some(raw) = style.clip_path.as_ref() {
        style.clip_path = Some(canonicalize_clip_path_shape(raw));
    }

    // `background-size`/`mask-size` canonicalize per layer (`1px` →
    // `1px auto`, `auto auto` → `auto`); negative calc results clamp to 0.
    for slot in [&mut style.background_size, &mut style.mask_size] {
        if let Some(raw) = slot.as_ref() {
            let layers = crate::values::split_top_level_commas(raw);
            let canonical: Vec<String> = layers
                .iter()
                .map(|layer| {
                    crate::style_string::canonicalize_background_size_layer(
                        &clamp_size_layer_negatives(layer),
                    )
                })
                .collect();
            *slot = Some(canonical.join(", "));
        }
    }

    // Shadows serialize color-first with `inset` last; text-shadow blur
    // always materializes (including the `0px` initial).
    if let Some(raw) = style.box_shadow.clone() {
        style.box_shadow = Some(canonicalize_shadow_value(&raw, false));
    }
    if let Some(raw) = style.text_shadow.clone() {
        style.text_shadow = Some(canonicalize_shadow_value(&raw, true));
    }

    // Multi-layer list properties authored via JSON object form bypass the
    // declaration-string canonicalizers; normalize when parseable.
    if let Some(raw) = style.background_repeat.clone() {
        if let Some(c) = crate::style_string::canonicalize_repeat_list(&raw) {
            style.background_repeat = Some(c);
        }
    }
    if let Some(raw) = style.mask_repeat.clone() {
        if let Some(c) = crate::style_string::canonicalize_repeat_list(&raw) {
            style.mask_repeat = Some(c);
        }
    }
    if let Some(raw) = style.background_clip.clone() {
        if let Some(c) = crate::style_string::canonicalize_background_clip_list(&raw) {
            style.background_clip = Some(c);
        }
    }
    if let Some(raw) = style.background_origin.clone() {
        if let Some(c) = crate::style_string::canonicalize_background_origin_list(&raw) {
            style.background_origin = Some(c);
        }
    }
    if let Some(raw) = style.mask_clip.clone() {
        if let Some(c) = crate::style_string::canonicalize_mask_clip_list(&raw) {
            style.mask_clip = Some(c);
        }
    }
    if let Some(raw) = style.mask_origin.clone() {
        if let Some(c) = crate::style_string::canonicalize_mask_origin_list(&raw) {
            style.mask_origin = Some(c);
        }
    }
    if let Some(raw) = style.mask_mode.clone() {
        if let Some(c) = crate::style_string::canonicalize_mask_mode_list(&raw) {
            style.mask_mode = Some(c);
        }
    }
    if let Some(raw) = style.mask_composite.clone() {
        if let Some(c) = crate::style_string::canonicalize_mask_composite_list(&raw) {
            style.mask_composite = Some(c);
        }
    }
    if let Some(raw) = style.border_image_repeat.clone() {
        if let Some(c) = crate::style_string::canonicalize_border_image_repeat(&raw) {
            style.border_image_repeat = Some(c);
        }
    }
    if let Some(raw) = style.background_blend_mode.clone() {
        if let Some(c) = crate::style_string::canonicalize_blend_mode_list(&raw) {
            style.background_blend_mode = Some(c);
        }
    }

    // CSS Overflow 3: `visible` paired with `hidden`/`scroll`/`auto` on the
    // other axis computes to `auto`, whereas `clip` leaves `visible` intact.
    if style.overflow.is_none() && (style.overflow_x.is_some() || style.overflow_y.is_some()) {
        use crate::style::Overflow;
        let eff_x = style.overflow_x.unwrap_or(Overflow::Visible);
        let eff_y = style.overflow_y.unwrap_or(Overflow::Visible);
        if eff_x == Overflow::Visible
            && matches!(eff_y, Overflow::Hidden | Overflow::Scroll | Overflow::Auto)
        {
            style.overflow_x = Some(Overflow::Auto);
        }
        if eff_y == Overflow::Visible
            && matches!(eff_x, Overflow::Hidden | Overflow::Scroll | Overflow::Auto)
        {
            style.overflow_y = Some(Overflow::Auto);
        }
    }

    expand_style_shorthands(style);
}

fn resolve_origin_reference_box(style: &Style) -> Option<(f32, f32)> {
    let w = match style.width {
        Some(LengthPercentageAuto::Points(w)) if w.is_finite() => w,
        _ => return None,
    };
    let h = match style.height {
        Some(LengthPercentageAuto::Points(h)) if h.is_finite() => h,
        _ => return None,
    };
    let is_border_box = matches!(style.box_sizing, Some(crate::style::BoxSizing::BorderBox));
    if is_border_box {
        return Some((w.max(0.0), h.max(0.0)));
    }
    let lp_px = |v: &Option<LengthPercentage>| -> f32 {
        match v {
            Some(LengthPercentage::Points(p)) if p.is_finite() => *p,
            _ => 0.0,
        }
    };
    let (pt, pr, pb, pl) = if let Some(pad) = style.padding.as_ref() {
        (
            lp_px(&Some(pad.top.clone())),
            lp_px(&Some(pad.right.clone())),
            lp_px(&Some(pad.bottom.clone())),
            lp_px(&Some(pad.left.clone())),
        )
    } else {
        (
            lp_px(&style.padding_top),
            lp_px(&style.padding_right),
            lp_px(&style.padding_bottom),
            lp_px(&style.padding_left),
        )
    };
    let bw = lp_px(&style.border_width);
    let bt = style.border_top_width.as_ref().map(|v| lp_px(&Some(v.clone()))).unwrap_or(bw);
    let br = style.border_right_width.as_ref().map(|v| lp_px(&Some(v.clone()))).unwrap_or(bw);
    let bb = style.border_bottom_width.as_ref().map(|v| lp_px(&Some(v.clone()))).unwrap_or(bw);
    let bl = style.border_left_width.as_ref().map(|v| lp_px(&Some(v.clone()))).unwrap_or(bw);
    Some(((w + pl + pr + bl + br).max(0.0), (h + pt + pb + bt + bb).max(0.0)))
}

fn parse_affine_pct_px(token: &str) -> Option<(f32, f32)> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    if t == "0" || t == "+0" || t == "-0" {
        return Some((0.0, 0.0));
    }
    if let Some(pct) = t.strip_suffix('%') {
        let v = pct.trim().parse::<f32>().ok()?;
        return v.is_finite().then_some((v, 0.0));
    }
    if let Ok(LengthPercentage::Points(px)) = parse_length_token(t) {
        return px.is_finite().then_some((0.0, px));
    }
    let lower = t.to_ascii_lowercase();
    let inner = lower.strip_prefix("calc(")?.strip_suffix(')')?.trim();
    if inner.contains('(') || inner.contains('*') || inner.contains('/') {
        return None;
    }
    let mut pct_sum = 0.0f32;
    let mut px_sum = 0.0f32;
    let mut sign = 1.0f32;
    for part in inner.split_whitespace() {
        if part == "+" {
            sign = 1.0;
        } else if part == "-" {
            sign = -1.0;
        } else if let Some(p) = part.strip_suffix('%') {
            let v = p.parse::<f32>().ok()?;
            if !v.is_finite() {
                return None;
            }
            pct_sum += sign * v;
            sign = 1.0;
        } else if let Ok(LengthPercentage::Points(px)) = parse_length_token(part) {
            if !px.is_finite() {
                return None;
            }
            px_sum += sign * px;
            sign = 1.0;
        } else {
            return None;
        }
    }
    Some((pct_sum, px_sum))
}

fn resolve_origin_axis(axis: PositionAxis, dim_px: Option<f32>) -> String {
    if let Some(dim) = dim_px {
        match axis {
            PositionAxis::Percent(p) => return format_px(p / 100.0 * dim),
            PositionAxis::Token(ref tok) => {
                if let Some((pct, px)) = parse_affine_pct_px(tok) {
                    return format_px(pct / 100.0 * dim + px);
                }
            }
        }
    }
    axis.to_css()
}

fn canonicalize_origin_value(raw: &str, box_dims: Option<(f32, f32)>, allow_z: bool) -> String {
    let tokens = split_css_tokens(raw.trim());
    if allow_z
        && tokens.len() == 3
        && position_keyword(&tokens[2]).is_none()
        && !tokens[2].trim().ends_with('%')
    {
        if let Some((x, y)) = parse_position_tokens(&tokens[..2]) {
            let z_tok = tokens[2].trim();
            let z_str = if z_tok == "0" || z_tok == "+0" || z_tok == "-0" {
                "0px".to_string()
            } else {
                z_tok.to_string()
            };
            let xs = resolve_origin_axis(x, box_dims.map(|(w, _)| w));
            let ys = resolve_origin_axis(y, box_dims.map(|(_, h)| h));
            return format!("{xs} {ys} {z_str}");
        }
    }
    if let Some((x, y)) = parse_position_tokens(&tokens) {
        let xs = resolve_origin_axis(x, box_dims.map(|(w, _)| w));
        let ys = resolve_origin_axis(y, box_dims.map(|(_, h)| h));
        return format!("{xs} {ys}");
    }
    raw.trim().to_string()
}

fn fmt_affine_inset_edge(pct: f32, px: f32) -> String {
    let pct = if pct.abs() < 1e-4 { 0.0 } else { pct };
    let px = if px.abs() < 1e-4 { 0.0 } else { px };
    if pct == 0.0 {
        format_px(px)
    } else if px == 0.0 {
        format!("{}%", fmt_position_percent(pct))
    } else if px > 0.0 {
        format!("calc({}% + {})", fmt_position_percent(pct), format_px(px))
    } else {
        format!("calc({}% - {})", fmt_position_percent(pct), format_px(-px))
    }
}

fn collapse_inset_edges(edges: [String; 4]) -> String {
    let [t, r, b, l] = edges;
    if t == r && r == b && b == l {
        t
    } else if t == b && r == l {
        format!("{t} {r}")
    } else if r == l {
        format!("{t} {r} {b}")
    } else {
        format!("{t} {r} {b} {l}")
    }
}

/// Clamps negative px/% size tokens in one size layer to zero (computed
/// `calc()` results may go negative; literal negatives never reach here).
fn clamp_size_layer_negatives(layer: &str) -> String {
    split_css_tokens(layer.trim())
        .iter()
        .map(|tok| {
            let t = tok.trim();
            let num_str = t.strip_suffix("px").unwrap_or(t).trim();
            if t.ends_with("px") {
                if let Ok(v) = num_str.parse::<f32>() {
                    if v < 0.0 && v.is_finite() {
                        return "0px".to_string();
                    }
                }
            }
            tok.clone()
        })
        .collect::<Vec<String>>()
        .join(" ")
}

fn fmt_shadow_color(c: Color) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    if (c.a - 1.0).abs() < 0.001 {
        format!("rgb({r}, {g}, {b})")
    } else {
        format!("rgba({r}, {g}, {b}, {})", format_number(c.a.clamp(0.0, 1.0)))
    }
}

/// Re-emits a shadow list in CSSOM order: `[color] <lengths> [inset]` per
/// layer. Text-shadow blur always materializes (`0px` when absent).
fn canonicalize_shadow_value(raw: &str, is_text: bool) -> String {
    let t = raw.trim();
    if t.eq_ignore_ascii_case("none") || t.is_empty() {
        return t.to_string();
    }
    let layers = crate::values::split_top_level_commas(t);
    let mut out_layers = Vec::with_capacity(layers.len());
    for layer in layers {
        let tokens = split_css_tokens(layer.trim());
        let mut color_tok: Option<String> = None;
        let mut lengths: Vec<String> = Vec::new();
        let mut inset = false;
        for tok in &tokens {
            if tok.eq_ignore_ascii_case("inset") {
                inset = true;
            } else if let Some(c) = Color::parse(tok) {
                color_tok = Some(fmt_shadow_color(c));
            } else if crate::values::contains_currentcolor(tok) {
                // Stage C substitutes the resolved rgb() in place later.
                color_tok = Some(tok.clone());
            } else {
                lengths.push(tok.clone());
            }
        }
        if is_text && lengths.len() == 2 {
            lengths.push("0px".to_string());
        }
        let mut parts: Vec<String> = Vec::new();
        if let Some(c) = color_tok {
            parts.push(c);
        }
        parts.extend(lengths);
        if inset {
            parts.push("inset".to_string());
        }
        out_layers.push(parts.join(" "));
    }
    out_layers.join(", ")
}

/// Resolves deferred `currentcolor` raw declarations and string-valued
/// shorthand/shadow slots against the node's computed color. Declarations
/// are consumed (typed fields materialize); `text-decoration-color` keeps
/// its specified `currentcolor` marker so `inherit` on descendants
/// re-resolves against their own color (CSS Color 4).
fn resolve_currentcolor_decls(style: &mut Style, parent_color: Color) {
    let mut touched_shorthand = false;
    // `color: currentcolor` first so other properties see the final color.
    let color_key = style
        .raw_css_decls
        .keys()
        .find(|k| {
            crate::style_string::norm_key(k) == "color"
                && style
                    .raw_css_decls
                    .get(*k)
                    .is_some_and(|v| crate::values::contains_currentcolor(v))
        })
        .cloned();
    if let Some(key) = color_key {
        if let Some(raw) = style.raw_css_decls.remove(&key) {
            let resolved = crate::values::substitute_currentcolor(&raw, parent_color);
            crate::style_string::apply_declaration(style, "color", &resolved);
        }
    }
    let own_color = style.color.unwrap_or(parent_color);

    let pending: Vec<(String, String)> = style
        .raw_css_decls
        .iter()
        .filter(|(_, v)| crate::values::contains_currentcolor(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (prop, raw) in pending {
        let nk = crate::style_string::norm_key(&prop);
        let resolved = crate::values::substitute_currentcolor(&raw, own_color);
        style
            .raw_css_decls
            .retain(|k, _| crate::style_string::norm_key(k) != nk);
        crate::style_string::apply_declaration(style, &prop, &resolved);
        if nk == "textdecorationcolor" {
            style.raw_css_decls.insert(prop, raw);
        }
        touched_shorthand = true;
    }

    // String slots (shorthands and shadows) substitute the keyword token.
    for slot in [
        &mut style.background,
        &mut style.border_image,
        &mut style.border_image_source,
        &mut style.box_shadow,
        &mut style.text_shadow,
        &mut style.text_stroke,
        &mut style.border,
        &mut style.border_top,
        &mut style.border_right,
        &mut style.border_bottom,
        &mut style.border_left,
        &mut style.outline,
    ] {
        if let Some(raw) = slot.clone() {
            if crate::values::contains_currentcolor(&raw) {
                *slot = Some(crate::values::substitute_currentcolor(&raw, own_color));
                touched_shorthand = true;
            }
        }
    }
    if touched_shorthand {
        // Border/outline shorthand colors may only materialize now.
        expand_style_shorthands(style);
    }
}

/// Replaces `<number>cqw` container-width tokens with px against the given
/// container width (font-relative/container math in counter values).
fn substitute_cqw(raw: &str, container_w: Option<f32>) -> String {
    let Some(width) = container_w else {
        return raw.to_string();
    };
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < chars.len() {
        let starts_number = chars[i].is_ascii_digit()
            || (chars[i] == '.' && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()));
        if starts_number {
            let start = i;
            let mut seen_dot = false;
            while i < chars.len()
                && (chars[i].is_ascii_digit() || (chars[i] == '.' && !seen_dot))
            {
                if chars[i] == '.' {
                    seen_dot = true;
                }
                i += 1;
            }
            let num_str: String = chars[start..i].iter().collect();
            if chars[i..].starts_with(&['c', 'q', 'w'])
                && num_str.parse::<f32>().is_ok_and(|n| n.is_finite())
            {
                let n: f32 = num_str.parse().unwrap_or(0.0);
                out.push_str(&format_number(n * width / 100.0));
                out.push_str("px");
                i += 3;
                continue;
            }
            out.extend(&chars[start..i]);
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Folds `calc()` spans whose operands are all plain px/unitless numbers
/// (relative units were already resolved; percentages need a basis and
/// stay as `calc()`).
fn fold_px_calc_spans(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if lower[i..].starts_with("calc(") {
            let open = i + 4;
            if let Some(close) = matching_paren_at(s, open) {
                let inner = &s[open + 1..close];
                if let Some(v) = eval_px_calc_expr(inner) {
                    out.push_str(&format_px(v));
                    i = close + 1;
                    continue;
                }
            }
        }
        let ch_len = s[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        out.push_str(&s[i..i + ch_len]);
        i += ch_len;
    }
    out
}

fn matching_paren_at(s: &str, open: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut i = open;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'\'' || b == b'"' {
            quote = Some(b);
        } else if b == b'(' {
            depth += 1;
        } else if b == b')' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Evaluates a px-only calc body (`+ - * /`, parentheses, unary signs).
fn eval_px_calc_expr(expr: &str) -> Option<f32> {
    #[derive(Clone, Copy, PartialEq)]
    enum Tok {
        Num(f32),
        Plus,
        Minus,
        Star,
        Slash,
        LParen,
        RParen,
    }
    let bytes = expr.as_bytes();
    let mut toks: Vec<Tok> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b' ' | b'\t' | b'\n' | b'\r' => i += 1,
            b'+' => {
                toks.push(Tok::Plus);
                i += 1;
            }
            b'-' => {
                toks.push(Tok::Minus);
                i += 1;
            }
            b'*' => {
                toks.push(Tok::Star);
                i += 1;
            }
            b'/' => {
                toks.push(Tok::Slash);
                i += 1;
            }
            b'(' => {
                toks.push(Tok::LParen);
                i += 1;
            }
            b')' => {
                toks.push(Tok::RParen);
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    i += 1;
                }
                let num_str = &expr[start..i];
                if expr[i..].starts_with("px") {
                    i += 2;
                } else if i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    // Any other unit (including %) cannot fold without a basis.
                    return None;
                } else if i < bytes.len() && bytes[i] == b'%' {
                    return None;
                }
                let v: f32 = num_str.parse().ok()?;
                toks.push(Tok::Num(v));
            }
            _ => return None,
        }
    }
    fn parse_expr(toks: &[Tok], pos: &mut usize) -> Option<f32> {
        let mut lhs = parse_term(toks, pos)?;
        loop {
            match toks.get(*pos) {
                Some(Tok::Plus) => {
                    *pos += 1;
                    lhs += parse_term(toks, pos)?;
                }
                Some(Tok::Minus) => {
                    *pos += 1;
                    lhs -= parse_term(toks, pos)?;
                }
                _ => return Some(lhs),
            }
        }
    }
    fn parse_term(toks: &[Tok], pos: &mut usize) -> Option<f32> {
        let mut lhs = parse_factor(toks, pos)?;
        loop {
            match toks.get(*pos) {
                Some(Tok::Star) => {
                    *pos += 1;
                    lhs *= parse_factor(toks, pos)?;
                }
                Some(Tok::Slash) => {
                    *pos += 1;
                    let rhs = parse_factor(toks, pos)?;
                    if rhs == 0.0 {
                        return None;
                    }
                    lhs /= rhs;
                }
                _ => return Some(lhs),
            }
        }
    }
    fn parse_factor(toks: &[Tok], pos: &mut usize) -> Option<f32> {
        match toks.get(*pos) {
            Some(Tok::Num(v)) => {
                *pos += 1;
                Some(*v)
            }
            Some(Tok::Minus) => {
                *pos += 1;
                Some(-parse_factor(toks, pos)?)
            }
            Some(Tok::Plus) => {
                *pos += 1;
                parse_factor(toks, pos)
            }
            Some(Tok::LParen) => {
                *pos += 1;
                let v = parse_expr(toks, pos)?;
                if toks.get(*pos) != Some(&Tok::RParen) {
                    return None;
                }
                *pos += 1;
                Some(v)
            }
            _ => None,
        }
    }
    let mut pos = 0usize;
    let value = parse_expr(&toks, &mut pos)?;
    if pos != toks.len() || !value.is_finite() {
        return None;
    }
    Some(value)
}

/// Reserializes SVG path data as space-separated commands/numbers
/// (`M10,10h80…z` → `M 10 10 h 80 … Z`).
fn reserialize_svg_path_data(data: &str) -> String {
    let bytes = data.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_alphabetic() {
            if b == b'z' {
                out.push("Z".to_string());
            } else {
                out.push((b as char).to_string());
            }
            i += 1;
        } else if b.is_ascii_digit()
            || b == b'-'
            || b == b'+'
            || b == b'.'
        {
            let start = i;
            if bytes[i] == b'-' || bytes[i] == b'+' {
                i += 1;
            }
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
                let mut j = i + 1;
                if j < bytes.len() && (bytes[j] == b'-' || bytes[j] == b'+') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j].is_ascii_digit() {
                    i = j;
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let num_str = &data[start..i];
            match num_str.parse::<f32>() {
                Ok(v) if v.is_finite() => out.push(format_number(v)),
                _ => out.push(num_str.to_string()),
            }
        } else {
            i += 1;
        }
    }
    out.join(" ")
}

/// Canonicalizes `circle()`/`ellipse()` after calc folding: negative radii
/// clamp to `0px`, a lone `<length-percentage>` position gains its `50%`
/// counterpart, and `ellipse` gains the default `at 50% 50%` position
/// (the upstream CSS parser drops default positions on serialization).
fn canonicalize_circle_ellipse_shape(t: &str, is_ellipse: bool) -> String {
    let name = if is_ellipse { "ellipse" } else { "circle" };
    let Some(open) = t.find('(') else {
        return t.to_string();
    };
    let Some(close) = matching_paren_at(t, open) else {
        return t.to_string();
    };
    let inner = &t[open + 1..close];
    let suffix = t[close + 1..].trim();
    let tokens = split_css_tokens(inner.trim());
    let at_idx = tokens.iter().position(|x| x.eq_ignore_ascii_case("at"));
    let (radii_tokens, pos_tokens): (Vec<String>, Vec<String>) = match at_idx {
        Some(idx) => (tokens[..idx].to_vec(), tokens[idx + 1..].to_vec()),
        None => (tokens.clone(), Vec::new()),
    };
    let clamp_radius = |tok: &str| -> String {
        let trimmed = tok.trim();
        let num = trimmed.strip_suffix("px").unwrap_or(trimmed).trim();
        if let Ok(v) = num.parse::<f32>() {
            if v < 0.0 && v.is_finite() {
                let unit = if trimmed.ends_with("px") { "px" } else { "" };
                return format!("0{unit}");
            }
        }
        tok.to_string()
    };
    let radii: Vec<String> = radii_tokens.iter().map(|x| clamp_radius(x)).collect();
    let mut pos: Vec<String> = pos_tokens;
    if pos.len() == 1 {
        // A lone length/percentage position serializes with `50%` for y.
        let only = pos[0].clone();
        let is_keyword = matches!(
            only.to_ascii_lowercase().as_str(),
            "left" | "right" | "top" | "bottom" | "center"
        );
        if !is_keyword {
            pos.push("50%".to_string());
        }
    }
    if at_idx.is_none() && is_ellipse {
        pos = vec!["50%".to_string(), "50%".to_string()];
    }
    let mut body_parts: Vec<String> = Vec::new();
    if !radii.is_empty() {
        body_parts.push(radii.join(" "));
    }
    if !pos.is_empty() {
        body_parts.push(format!("at {}", pos.join(" ")));
    }
    let body = body_parts.join(" ");
    if suffix.is_empty() {
        format!("{name}({body})")
    } else {
        format!("{name}({body}) {suffix}")
    }
}

/// Reserializes a `path()` shape (fill rule + spaced path data, double
/// quotes), preserving any trailing `<geometry-box>`.
fn canonicalize_path_shape(t: &str) -> String {
    let Some(open) = t.find('(') else {
        return t.to_string();
    };
    let Some(close) = matching_paren_at(t, open) else {
        return t.to_string();
    };
    let inner = t[open + 1..close].trim();
    let suffix = t[close + 1..].trim();
    let parts = crate::values::split_top_level_commas(inner);
    let (fill_rule, path_raw) = match parts.as_slice() {
        [only] => (None, only.trim()),
        [rule, path] => (Some(rule.trim().to_ascii_lowercase()), path.trim()),
        _ => return t.to_string(),
    };
    // Strip surrounding quotes.
    let data = path_raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| path_raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(path_raw);
    let reserialized = reserialize_svg_path_data(data);
    let body = match fill_rule.as_deref() {
        Some("evenodd") => format!("evenodd, \"{reserialized}\""),
        _ => format!("\"{reserialized}\""),
    };
    if suffix.is_empty() {
        format!("path({body})")
    } else {
        format!("path({body}) {suffix}")
    }
}

fn canonicalize_clip_path_shape(raw: &str) -> String {
    let folded_owned = fold_px_calc_spans(raw.trim());
    let t = folded_owned.as_str();
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("circle(") {
        return canonicalize_circle_ellipse_shape(t, false);
    }
    if lower.starts_with("ellipse(") {
        return canonicalize_circle_ellipse_shape(t, true);
    }
    if lower.starts_with("path(") {
        return canonicalize_path_shape(t);
    }
    let (is_xywh, inner) = if lower.starts_with("xywh(") && t.ends_with(')') {
        (true, &t[5..t.len() - 1])
    } else if lower.starts_with("rect(") && t.ends_with(')') {
        (false, &t[5..t.len() - 1])
    } else {
        return t.to_string();
    };
    let mut expanded = String::with_capacity(inner.len() + 4);
    let mut depth = 0i32;
    for ch in inner.chars() {
        match ch {
            '(' => {
                depth += 1;
                expanded.push(ch);
            }
            ')' => {
                if depth > 0 {
                    depth -= 1;
                }
                expanded.push(ch);
            }
            '/' if depth == 0 => expanded.push_str(" / "),
            _ => expanded.push(ch),
        }
    }
    let tokens = split_css_tokens(&expanded);
    if tokens.len() < 4 {
        return t.to_string();
    }
    let (top, right, bottom, left) = if is_xywh {
        let (Some((xpct, xpx)), Some((ypct, ypx)), Some((wpct, wpx)), Some((hpct, hpx))) = (
            parse_affine_pct_px(&tokens[0]),
            parse_affine_pct_px(&tokens[1]),
            parse_affine_pct_px(&tokens[2]),
            parse_affine_pct_px(&tokens[3]),
        ) else {
            return t.to_string();
        };
        (
            fmt_affine_inset_edge(ypct, ypx),
            fmt_affine_inset_edge(100.0 - (xpct + wpct), -(xpx + wpx)),
            fmt_affine_inset_edge(100.0 - (ypct + hpct), -(ypx + hpx)),
            fmt_affine_inset_edge(xpct, xpx),
        )
    } else {
        let top = if tokens[0].eq_ignore_ascii_case("auto") {
            "0%".to_string()
        } else if let Some((pct, px)) = parse_affine_pct_px(&tokens[0]) {
            fmt_affine_inset_edge(pct, px)
        } else {
            return t.to_string();
        };
        let right = if tokens[1].eq_ignore_ascii_case("auto") {
            "0%".to_string()
        } else if let Some((pct, px)) = parse_affine_pct_px(&tokens[1]) {
            fmt_affine_inset_edge(100.0 - pct, -px)
        } else {
            return t.to_string();
        };
        let bottom = if tokens[2].eq_ignore_ascii_case("auto") {
            "0%".to_string()
        } else if let Some((pct, px)) = parse_affine_pct_px(&tokens[2]) {
            fmt_affine_inset_edge(100.0 - pct, -px)
        } else {
            return t.to_string();
        };
        let left = if tokens[3].eq_ignore_ascii_case("auto") {
            "0%".to_string()
        } else if let Some((pct, px)) = parse_affine_pct_px(&tokens[3]) {
            fmt_affine_inset_edge(pct, px)
        } else {
            return t.to_string();
        };
        (top, right, bottom, left)
    };
    let edges_str = collapse_inset_edges([top, right, bottom, left]);
    if tokens.len() <= 4 {
        return format!("inset({edges_str})");
    }
    if !tokens[4].eq_ignore_ascii_case("round") || tokens.len() == 5 {
        return t.to_string();
    }
    let norm_r = |tok: &str| -> String {
        if tok == "0" || tok == "+0" || tok == "-0" {
            "0px".to_string()
        } else {
            tok.to_string()
        }
    };
    let rest: Vec<String> = tokens[5..].iter().map(|s| norm_r(s)).collect();
    if let Some(slash_idx) = rest.iter().position(|s| s == "/") {
        let h = &rest[..slash_idx];
        let v = &rest[slash_idx + 1..];
        if h.iter().all(|x| x == "0px") && v.iter().all(|x| x == "0px") {
            format!("inset({edges_str})")
        } else {
            format!("inset({edges_str} round {} / {})", h.join(" "), v.join(" "))
        }
    } else if rest.iter().all(|x| x == "0px") {
        format!("inset({edges_str})")
    } else {
        format!("inset({edges_str} round {})", rest.join(" "))
    }
}

/// Formats a percentage number the way CSSOM serializes it (integers
/// without a fraction, otherwise trimmed).
fn fmt_position_percent(p: f32) -> String {
    let p = if p.is_finite() { p } else { 0.0 };
    if (p - p.round()).abs() < 1e-4 {
        format!("{}", p.round() as i64)
    } else {
        let text = format!("{p:.4}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[derive(Clone, Debug)]
enum PositionAxis {
    Percent(f32),
    Token(String),
}

impl PositionAxis {
    fn to_css(&self) -> String {
        match self {
            PositionAxis::Percent(p) => format!("{}%", fmt_position_percent(*p)),
            PositionAxis::Token(t) => t.clone(),
        }
    }
}

fn position_keyword(token: &str) -> Option<&'static str> {
    match token.to_ascii_lowercase().as_str() {
        "left" => Some("left"),
        "right" => Some("right"),
        "top" => Some("top"),
        "bottom" => Some("bottom"),
        "center" => Some("center"),
        _ => None,
    }
}

/// Base percentage for a side keyword (`left`/`top` = 0, `right`/`bottom` =
/// 100, `center` = 50) and its axis (`true` = x).
fn position_keyword_base(kw: &str) -> (bool, f32) {
    match kw {
        "left" => (true, 0.0),
        "right" => (true, 100.0),
        "top" => (false, 0.0),
        "bottom" => (false, 100.0),
        _ => (true, 50.0),
    }
}

fn position_value_token(token: &str) -> Option<PositionAxis> {
    let t = token.trim();
    if t == "0" || t == "+0" || t == "-0" {
        return Some(PositionAxis::Percent(0.0));
    }
    if let Some(pct) = t.strip_suffix('%') {
        return pct
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|p| p.is_finite())
            .map(|p| PositionAxis::Percent(p));
    }
    if t.to_ascii_lowercase().starts_with("calc(") && t.ends_with(')') {
        return Some(PositionAxis::Token(t.to_string()));
    }
    match parse_length_token(t) {
        Ok(LengthPercentage::Percent(p)) => Some(PositionAxis::Percent(p * 100.0)),
        Ok(_) => Some(PositionAxis::Token(t.to_string())),
        Err(_) => None,
    }
}

/// Applies a keyword-offset pair (`right 11%`, `left 10px`) to an axis value.
fn position_with_offset(base_percent: f32, offset: &str) -> Option<PositionAxis> {
    match position_value_token(offset)? {
        PositionAxis::Percent(p) => Some(PositionAxis::Percent(if base_percent >= 100.0 {
            100.0 - p
        } else {
            p
        })),
        PositionAxis::Token(tok) => Some(PositionAxis::Token(if base_percent >= 100.0 {
            if let Some(rest) = tok.strip_prefix('-') {
                format!("calc(100% + {rest})")
            } else {
                format!("calc(100% - {tok})")
            }
        } else {
            tok
        })),
    }
}

fn parse_position_layer(layer: &str) -> Option<(PositionAxis, PositionAxis)> {
    let tokens = split_css_tokens(layer.trim());
    parse_position_tokens(&tokens)
}

fn parse_position_tokens(tokens: &[String]) -> Option<(PositionAxis, PositionAxis)> {
    let kw = |i: usize| tokens.get(i).and_then(|t| position_keyword(t));
    let val = |i: usize| tokens.get(i).and_then(|t| position_value_token(t));
    match tokens.len() {
        1 => {
            if let Some(k) = kw(0) {
                let (is_x, base) = position_keyword_base(k);
                let center = || PositionAxis::Percent(50.0);
                return Some(if k == "center" {
                    (PositionAxis::Percent(50.0), center())
                } else if is_x {
                    (PositionAxis::Percent(base), center())
                } else {
                    (center(), PositionAxis::Percent(base))
                });
            }
            let v = val(0)?;
            Some((v, PositionAxis::Percent(50.0)))
        }
        2 => {
            let (k0, k1) = (kw(0), kw(1));
            let (v0, v1) = (val(0), val(1));
            match (k0, k1, v0, v1) {
                (Some(a), Some(b), _, _) => {
                    let (ax, bx) = (position_keyword_base(a), position_keyword_base(b));
                    if a == "center" && b == "center" {
                        Some((PositionAxis::Percent(50.0), PositionAxis::Percent(50.0)))
                    } else if ax.0 && a != "center" {
                        Some((PositionAxis::Percent(ax.1), PositionAxis::Percent(if b == "center" { 50.0 } else { bx.1 })))
                    } else if !ax.0 && a != "center" {
                        Some((PositionAxis::Percent(if b == "center" { 50.0 } else { bx.1 }), PositionAxis::Percent(ax.1)))
                    } else if bx.0 && b != "center" {
                        Some((PositionAxis::Percent(bx.1), PositionAxis::Percent(50.0)))
                    } else if !bx.0 && b != "center" {
                        Some((PositionAxis::Percent(50.0), PositionAxis::Percent(bx.1)))
                    } else {
                        None
                    }
                }
                (Some(a), None, _, Some(v)) => {
                    let (is_x, base) = position_keyword_base(a);
                    if a == "center" {
                        Some((PositionAxis::Percent(50.0), v))
                    } else if is_x {
                        Some((PositionAxis::Percent(base), v))
                    } else {
                        Some((v, PositionAxis::Percent(base)))
                    }
                }
                (None, Some(b), Some(v), _) => {
                    let (is_x, base) = position_keyword_base(b);
                    if b == "center" {
                        Some((v, PositionAxis::Percent(50.0)))
                    } else if is_x {
                        Some((PositionAxis::Percent(base), v))
                    } else {
                        Some((v, PositionAxis::Percent(base)))
                    }
                }
                (None, None, Some(x), Some(y)) => Some((x, y)),
                _ => None,
            }
        }
        3 => {
            // Keyword + offset on one axis, single keyword on the other.
            if let (Some(a), Some(off), Some(b)) = (kw(0), tokens.get(1), kw(2)) {
                if a != "center" {
                    let (a_is_x, a_base) = position_keyword_base(a);
                    let (b_is_x, b_base) = position_keyword_base(b);
                    if b == "center" || b_is_x != a_is_x {
                        let with_off = position_with_offset(a_base, off)?;
                        let other = PositionAxis::Percent(if b == "center" { 50.0 } else { b_base });
                        return Some(if a_is_x { (with_off, other) } else { (other, with_off) });
                    }
                }
            }
            if let (Some(a), Some(b), Some(off_tok)) = (kw(0), kw(1), tokens.get(2)) {
                if b != "center" {
                    let (a_is_x, a_base) = position_keyword_base(a);
                    let (b_is_x, b_base) = position_keyword_base(b);
                    if a == "center" || b_is_x != a_is_x {
                        let with_off = position_with_offset(b_base, off_tok)?;
                        let other = PositionAxis::Percent(if a == "center" { 50.0 } else { a_base });
                        return Some(if b_is_x { (with_off, other) } else { (other, with_off) });
                    }
                }
            }
            None
        }
        4 => {
            let (a, b) = (kw(0)?, kw(2)?);
            if a == "center" || b == "center" {
                return None;
            }
            let (a_is_x, a_base) = position_keyword_base(a);
            let (b_is_x, b_base) = position_keyword_base(b);
            if a_is_x == b_is_x {
                return None;
            }
            let va = position_with_offset(a_base, &tokens[1])?;
            let vb = position_with_offset(b_base, &tokens[3])?;
            Some(if a_is_x { (va, vb) } else { (vb, va) })
        }
        _ => None,
    }
}

/// Canonicalizes one `background-position-x`/`-y` layer list: axis keywords
/// (incl. `x-start`/`x-end`/`y-start`/`y-end`) collapse to percentages and
/// edge+offset pairs fold; lengths/`calc()` pass through.
fn canonicalize_position_axis_value(raw: &str, is_x: bool) -> String {
    let layers = crate::values::split_top_level_commas(raw);
    let mut out: Vec<String> = Vec::with_capacity(layers.len());
    for layer in layers {
        let tokens = split_css_tokens(layer.trim());
        let canonical = match tokens.as_slice() {
            [only] => {
                let lower = only.to_ascii_lowercase();
                // `x-start`/`x-end`/`y-start`/`y-end` serialize verbatim
                // (CSSOM keeps the logical keywords); wrong-axis keywords
                // also pass through below.
                let pct: Option<f32> = match lower.as_str() {
                    "left" | "top" => Some(0.0),
                    "right" | "bottom" => Some(100.0),
                    "center" => Some(50.0),
                    _ => None,
                };
                // A keyword for the wrong axis stays verbatim (parse-time
                // validation rejects it; JSON-authored values pass through).
                let wrong_axis = match lower.as_str() {
                    "left" | "right" | "x-start" | "x-end" => !is_x,
                    "top" | "bottom" | "y-start" | "y-end" => is_x,
                    _ => false,
                };
                if wrong_axis {
                    only.clone()
                } else if let Some(p) = pct {
                    PositionAxis::Percent(p).to_css()
                } else {
                    only.clone()
                }
            }
            [kw, off] => {
                let lower = kw.to_ascii_lowercase();
                let base: Option<f32> = match lower.as_str() {
                    "left" | "top" => Some(0.0),
                    "right" | "bottom" => Some(100.0),
                    _ => None,
                };
                match base.and_then(|b| position_with_offset(b, off)) {
                    Some(axis) => axis.to_css(),
                    None => format!("{} {}", kw, off),
                }
            }
            _ => layer.trim().to_string(),
        };
        out.push(canonical);
    }
    out.join(", ")
}

/// Clamps negative numeric tokens in a `border-image-*` list to zero
/// (unit preserved: `0`, `0px`, `0%`); `auto`/`fill`/`calc()` pass through.
fn clamp_border_image_list(raw: &str, _allow_auto: bool) -> String {
    split_css_tokens(raw.trim())
        .iter()
        .map(|tok| {
            let t = tok.trim();
            let lower = t.to_ascii_lowercase();
            if lower == "auto" || lower == "fill" || lower.starts_with("calc(") {
                return t.to_string();
            }
            let (num_part, unit) = if let Some(p) = t.strip_suffix('%') {
                (p, "%")
            } else if let Some(p) = t.strip_suffix("px") {
                (p, "px")
            } else {
                (t, "")
            };
            match num_part.trim().parse::<f32>() {
                Ok(v) if v < 0.0 => format!("0{unit}"),
                _ => t.to_string(),
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

/// Canonicalizes a `<position>` value (possibly a comma-separated layer
/// list) to `x y` pairs. Unrecognized shapes pass through unchanged.
fn canonicalize_position_value(raw: &str) -> String {
    let mut layers = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in raw.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                if depth > 0 {
                    depth -= 1;
                }
                cur.push(ch);
            }
            ',' if depth == 0 => layers.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    layers.push(cur);
    let canonical: Vec<String> = layers
        .iter()
        .map(|layer| match parse_position_layer(layer) {
            Some((x, y)) => format!("{} {}", x.to_css(), y.to_css()),
            None => layer.trim().to_string(),
        })
        .collect();
    canonical.join(", ")
}

fn split_css_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_s = false;
    let mut in_d = false;
    for ch in s.chars() {
        if ch == '\'' && !in_d {
            in_s = !in_s;
            cur.push(ch);
        } else if ch == '"' && !in_s {
            in_d = !in_d;
            cur.push(ch);
        } else if !in_s && !in_d {
            if ch == '(' {
                depth += 1;
                cur.push(ch);
            } else if ch == ')' && depth > 0 {
                depth -= 1;
                cur.push(ch);
            } else if ch.is_whitespace() && depth == 0 {
                if !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                    cur.clear();
                }
            } else {
                cur.push(ch);
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn split_border_shorthand(
    raw: &str,
) -> (
    Option<LengthPercentage>,
    Option<BorderStyle>,
    Option<Color>,
) {
    let mut width = None;
    let mut bstyle = None;
    let mut color = None;
    for tok in split_css_tokens(raw) {
        if width.is_none() {
            if let Ok(lp) = parse_length_token(&tok) {
                width = Some(lp);
                continue;
            }
            match tok.to_ascii_lowercase().as_str() {
                "thin" => {
                    width = Some(LengthPercentage::Points(1.0));
                    continue;
                }
                "medium" => {
                    width = Some(LengthPercentage::Points(3.0));
                    continue;
                }
                "thick" => {
                    width = Some(LengthPercentage::Points(5.0));
                    continue;
                }
                _ => {}
            }
        }
        if bstyle.is_none() {
            if let Some(st) = BorderStyle::from_str_loose(&tok) {
                bstyle = Some(st);
                continue;
            }
        }
        if color.is_none() {
            if let Some(c) = Color::parse(&tok) {
                color = Some(c);
            }
        }
    }
    (width, bstyle, color)
}

/// Automatically expands composite shorthands (`border: 2px solid #color`)
/// into `borderWidth`, `borderStyle`, and `borderColor` AST properties.
/// Evaluates a plain numeric CSS math expression (`calc(2 * 3)`,
/// `30`) to a float; anything carrying units or unresolved syntax
/// returns `None`.
fn eval_z_index_numeric(expr: &str, ctx: &StyleContext, em_base: f32) -> Option<f64> {
    let evaluated = crate::css_math::eval_css_math_in_str(expr.trim(), ctx, em_base);
    let v: f64 = evaluated.trim().parse().ok()?;
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

/// Evaluates a `z-index` integer-math value (`calc()`/`clamp()`/
/// `min()`/`max()`/`round()`…). `none` is legal only as a `clamp()`
/// bound, where it means unbounded on that side. Non-integer results
/// are invalid.
fn eval_z_index_value(raw: &str, ctx: &StyleContext, em_base: f32) -> Option<i32> {
    let mut s = raw.trim().to_string();
    for _ in 0..16 {
        let lower = s.to_ascii_lowercase();
        let Some(start) = lower.find("clamp(") else {
            break;
        };
        let open = start + "clamp(".len() - 1;
        let mut depth = 0i32;
        let mut close = None;
        for (idx, ch) in s[open..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + idx);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close?;
        let inner = &s[open + 1..close];
        let args: Vec<&str> = crate::values::split_top_level_commas(inner)
            .iter()
            .map(|a| a.trim())
            .collect();
        if args.len() != 3 {
            return None;
        }
        let bound = |a: &str| -> Option<f64> {
            if a.eq_ignore_ascii_case("none") {
                None
            } else {
                eval_z_index_numeric(a, ctx, em_base)
            }
        };
        let val = eval_z_index_numeric(args[1], ctx, em_base)?;
        let lo = if args[0].eq_ignore_ascii_case("none") {
            f64::NEG_INFINITY
        } else {
            bound(args[0])?
        };
        let hi = if args[2].eq_ignore_ascii_case("none") {
            f64::INFINITY
        } else {
            bound(args[2])?
        };
        let result = val.clamp(lo, hi);
        let replacement = if (result - result.round()).abs() < 1e-9 {
            format!("{}", result.round() as i64)
        } else {
            format!("{result}")
        };
        s = format!("{}{}{}", &s[..start], replacement, &s[close + 1..]);
    }
    if s.to_ascii_lowercase().contains('(') {
        // Remaining functions (`calc(…)`, `round(…)`) evaluate whole.
        let v = eval_z_index_numeric(&s, ctx, em_base)?;
        if (v - v.round()).abs() > 1e-4 {
            return None;
        }
        return i32::try_from(v.round() as i64).ok();
    }
    let v: f64 = s.trim().parse().ok()?;
    if !v.is_finite() || (v - v.round()).abs() > 1e-4 {
        return None;
    }
    i32::try_from(v.round() as i64).ok()
}

fn fmt_flex_number(v: f64) -> String {
    let rounded = (v * 10000.0).round() / 10000.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        format!("{}", rounded.round() as i64)
    } else {
        let s = format!("{rounded:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Canonicalizes a computed `flex` shorthand to `<grow> <shrink>
/// <basis>`: grow/shrink clamp at `0`, a negative basis clamps to
/// `0px`, and a simple mixed `calc()` basis serializes its percentage
/// term first (CSSOM order).
fn canonicalize_flex_value(raw: &str) -> String {
    let t = raw.trim();
    match t.to_ascii_lowercase().as_str() {
        "none" => return "0 0 auto".to_string(),
        "auto" => return "1 1 auto".to_string(),
        "initial" => return "0 1 auto".to_string(),
        _ => {}
    }
    let tokens = crate::style_string::split_css_tokens(t);
    if tokens.is_empty() || tokens.len() > 3 {
        return raw.to_string();
    }
    let is_number = |tok: &str| tok.parse::<f64>().is_ok();
    let mut grow: Option<String> = None;
    let mut shrink: Option<String> = None;
    let mut basis: Option<String> = None;
    for tok in &tokens {
        let lower = tok.to_ascii_lowercase();
        let base_like = !is_number(tok)
            && (tok.ends_with('%')
                || parse_length_token(tok).is_ok()
                || matches!(
                    lower.as_str(),
                    "auto" | "content" | "min-content" | "max-content" | "fit-content"
                )
                || lower.starts_with("fit-content(")
                || lower.starts_with("stretch(")
                || lower.starts_with("calc(")
                || lower.starts_with("min(")
                || lower.starts_with("max(")
                || lower.starts_with("clamp("));
        if tok.trim() == "0" && basis.is_none() && grow.is_some() && shrink.is_some() {
            basis = Some("0px".to_string());
        } else if is_number(tok) {
            let v: f64 = tok.parse().unwrap_or(0.0);
            let clamped = fmt_flex_number(v.max(0.0));
            if grow.is_none() {
                grow = Some(clamped);
            } else if shrink.is_none() {
                shrink = Some(clamped);
            } else {
                return raw.to_string();
            }
        } else if base_like && basis.is_none() {
            basis = Some(canonicalize_flex_basis(tok));
        } else {
            return raw.to_string();
        }
    }
    match (grow, shrink, basis) {
        (Some(g), Some(s), Some(b)) => format!("{g} {s} {b}"),
        (Some(g), Some(s), None) => format!("{g} {s} 0%"),
        (Some(g), None, Some(b)) => format!("{g} 1 {b}"),
        (Some(g), None, None) => format!("{g} 1 0%"),
        (None, None, Some(b)) => format!("1 1 {b}"),
        _ => raw.to_string(),
    }
}

fn canonicalize_flex_basis(tok: &str) -> String {
    let t = tok.trim();
    if t == "0" {
        return "0px".to_string();
    }
    if let Ok(LengthPercentage::Points(px)) = parse_length_token(t) {
        if px < 0.0 {
            return "0px".to_string();
        }
    }
    // `calc(<px> + <pct>)` serializes percentage-first in CSSOM.
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("calc(") && t.ends_with(')') {
        let inner = &t[5..t.len() - 1];
        let parts: Vec<&str> = inner.split('+').map(|p| p.trim()).collect();
        if parts.len() == 2 {
            let (a, b) = (parts[0], parts[1]);
            let a_pct = a.ends_with('%');
            let b_pct = b.ends_with('%');
            let a_px = parse_length_token(a).is_ok_and(|lp| matches!(lp, LengthPercentage::Points(_)));
            let b_px = parse_length_token(b).is_ok_and(|lp| matches!(lp, LengthPercentage::Points(_)));
            if a_px && b_pct {
                return format!("calc({b} + {a})");
            }
            let _ = (a_pct, b_px);
        }
    }
    t.to_string()
}

pub fn expand_style_shorthands(style: &mut Style) {
    // `font-width` is a CSS Fonts 4 alias of `font-stretch`.
    if let Some(w) = style.font_width.clone() {
        style.font_stretch = Some(w);
    }
    if let Some(border) = style.border.clone() {
        let (w, s, c) = split_border_shorthand(&border);
        if style.border_width.is_none() {
            style.border_width = w;
        }
        if style.border_style.is_none() {
            style.border_style = s;
        }
        if style.border_color.is_none() {
            style.border_color = c;
        }
    }
    let apply_dir = |raw: Option<String>,
                         w: &mut Option<LengthPercentage>,
                         c: &mut Option<Color>,
                         s: &mut Option<BorderStyle>| {
        if let Some(r) = raw {
            let (bw, bs, bc) = split_border_shorthand(&r);
            if w.is_none() {
                *w = bw;
            }
            if s.is_none() {
                *s = bs;
            }
            if c.is_none() {
                *c = bc;
            }
        }
    };
    let (bt, br, bb, bl) = (
        style.border_top.clone(),
        style.border_right.clone(),
        style.border_bottom.clone(),
        style.border_left.clone(),
    );
    apply_dir(bt, &mut style.border_top_width, &mut style.border_top_color, &mut style.border_top_style);
    apply_dir(br, &mut style.border_right_width, &mut style.border_right_color, &mut style.border_right_style);
    apply_dir(bb, &mut style.border_bottom_width, &mut style.border_bottom_color, &mut style.border_bottom_style);
    apply_dir(bl, &mut style.border_left_width, &mut style.border_left_color, &mut style.border_left_style);

    if let Some(outline) = style.outline.clone() {
        let (w, s, c) = split_border_shorthand(&outline);
        if style.outline_width.is_none() {
            style.outline_width = w;
        }
        if style.outline_style.is_none() {
            style.outline_style = s;
        }
        if style.outline_color.is_none() {
            style.outline_color = c;
        }
    }

    // Phase 7: `background-position` fills any missing X/Y longhands;
    // `border-image` decomposes into missing longhands (JSON-authored
    // shorthands bypass `apply_declaration`).
    if style.background_position_x.is_none() || style.background_position_y.is_none() {
        if let Some(pos) = style.background_position.clone() {
            if let Some((x, y)) = crate::style_string::background_position_axes(&pos) {
                if style.background_position_x.is_none() {
                    style.background_position_x = Some(x);
                }
                if style.background_position_y.is_none() {
                    style.background_position_y = Some(y);
                }
            }
        }
    }
    if let Some(bi) = style.border_image.clone() {
        if style.border_image_source.is_none()
            || style.border_image_slice.is_none()
            || style.border_image_width.is_none()
            || style.border_image_outset.is_none()
            || style.border_image_repeat.is_none()
        {
            if let Some(parts) = crate::style_string::parse_border_image_shorthand(&bi) {
                if style.border_image_source.is_none() {
                    style.border_image_source = parts.source.clone();
                }
                if style.border_image_slice.is_none() {
                    style.border_image_slice = parts.slice.clone();
                }
                if style.border_image_width.is_none() {
                    style.border_image_width = parts.width.clone();
                }
                if style.border_image_outset.is_none() {
                    style.border_image_outset = parts.outset.clone();
                }
                if style.border_image_repeat.is_none() {
                    style.border_image_repeat = parts.repeat.clone();
                }
            }
        }
    }

    // Phase 8: JSON-authored shorthands decompose into missing longhands.
    if let Some(ls) = style.list_style.clone() {
        if style.list_style_type.is_none()
            || style.list_style_position.is_none()
            || style.list_style_image.is_none()
        {
            if let Some(parts) = crate::style_string::parse_list_style_shorthand(&ls) {
                if style.list_style_type.is_none() {
                    style.list_style_type = Some(parts.style_type);
                }
                if style.list_style_position.is_none() {
                    style.list_style_position = Some(parts.position);
                }
                if style.list_style_image.is_none() {
                    style.list_style_image = Some(parts.image);
                }
            }
        }
    }
    if let Some(cols) = style.columns.clone() {
        if style.column_width.is_none() || style.column_count.is_none() {
            if let Some(parts) = crate::style_string::parse_columns_shorthand(&cols) {
                if style.column_width.is_none() {
                    style.column_width = parts.width;
                }
                if style.column_count.is_none() {
                    style.column_count = parts.count;
                }
            }
        }
    }
    if let Some(cr) = style.column_rule.clone() {
        if style.column_rule_width.is_none()
            || style.column_rule_style.is_none()
            || style.column_rule_color.is_none()
        {
            if let Some(parts) = crate::style_string::parse_column_rule_shorthand(&cr) {
                if style.column_rule_width.is_none() {
                    style.column_rule_width = parts.width;
                }
                if style.column_rule_style.is_none() {
                    style.column_rule_style = parts.style;
                }
                if style.column_rule_color.is_none() {
                    if let Some(color) = &parts.color {
                        style.column_rule_color = Color::parse(color);
                    }
                }
            }
        }
    }

    if let Some(offset) = style.offset.clone() {
        if let Some(parts) = crate::style_string::parse_offset_shorthand_value(&offset) {
            if style.offset_position.is_none() {
                style.offset_position = parts.position;
            }
            if style.offset_path.is_none() {
                style.offset_path = parts.path;
            }
            if style.offset_distance.is_none() {
                style.offset_distance = parts.distance;
            }
            if style.offset_rotate.is_none() {
                style.offset_rotate = parts.rotate;
            }
            if style.offset_anchor.is_none() {
                style.offset_anchor = parts.anchor;
            }
        }
    }
}

fn animation_property_key(prop: &str) -> String {
    let stripped = prop
        .strip_prefix("style.")
        .or_else(|| prop.strip_prefix("attrs."))
        .or_else(|| prop.strip_prefix("attr."))
        .unwrap_or(prop);
    stripped.to_lowercase().replace(['-', '_'], "")
}

/// Stores a mixed-unit math value as `Calc` on a layout length field.
/// Only takes over when the expression genuinely mixes percentages (or
/// carries bounds); pure px/percent results keep the normal typed path.
fn apply_mixed_length_declaration(
    style: &mut Style,
    prop: &str,
    sub: &str,
    ctx: &StyleContext,
    em_base: f32,
) -> bool {
    let Some(calc) = crate::css_math::eval_mixed_length_calc(sub, ctx, em_base) else {
        return false;
    };
    if calc.pct == 0.0 && calc.min_px.is_none() && calc.max_px.is_none() && !calc.is_general() {
        return false;
    }
    let lp = LengthPercentage::Calc(calc.clone());
    let auto = LengthPercentageAuto::Calc(calc);
    match crate::style_string::norm_key(prop).as_str() {
        "width" => style.width = Some(auto),
        "height" => style.height = Some(auto),
        "minwidth" => style.min_width = Some(auto),
        "minheight" => style.min_height = Some(auto),
        "maxwidth" => style.max_width = Some(auto),
        "maxheight" => style.max_height = Some(auto),
        "flexbasis" => style.flex_basis = Some(auto),
        "margin" => style.margin = Some(auto),
        "margintop" => style.margin_top = Some(auto),
        "marginright" => style.margin_right = Some(auto),
        "marginbottom" => style.margin_bottom = Some(auto),
        "marginleft" => style.margin_left = Some(auto),
        "top" => style.top = Some(auto),
        "right" => style.right = Some(auto),
        "bottom" => style.bottom = Some(auto),
        "left" => style.left = Some(auto),
        "x" => style.x = Some(auto),
        "y" => style.y = Some(auto),
        "padding" => {
            style.padding = Some(BoxEdges {
                top: lp.clone(),
                right: lp.clone(),
                bottom: lp.clone(),
                left: lp,
            });
        }
        "paddingtop" => style.padding_top = Some(lp),
        "paddingright" => style.padding_right = Some(lp),
        "paddingbottom" => style.padding_bottom = Some(lp),
        "paddingleft" => style.padding_left = Some(lp),
        "gap" => style.gap = Some(lp),
        "rowgap" => style.row_gap = Some(lp),
        "columngap" => style.column_gap = Some(lp),
        "gridgap" => style.grid_gap = Some(lp),
        "gridrowgap" => style.grid_row_gap = Some(lp),
        "gridcolumngap" => style.grid_column_gap = Some(lp),
        "borderwidth" => style.border_width = Some(lp),
        "bordertopwidth" => style.border_top_width = Some(lp),
        "borderrightwidth" => style.border_right_width = Some(lp),
        "borderbottomwidth" => style.border_bottom_width = Some(lp),
        "borderleftwidth" => style.border_left_width = Some(lp),
        "outlinewidth" => style.outline_width = Some(lp),
        _ => return false,
    }
    true
}

fn is_typed_length_property(key: &str) -> bool {
    matches!(
        key,
        "flexbasis"
            | "width"
            | "height"
            | "minwidth"
            | "minheight"
            | "maxwidth"
            | "maxheight"
            | "padding"
            | "paddingtop"
            | "paddingright"
            | "paddingbottom"
            | "paddingleft"
            | "margin"
            | "margintop"
            | "marginright"
            | "marginbottom"
            | "marginleft"
            | "gap"
            | "rowgap"
            | "columngap"
            | "gridgap"
            | "gridrowgap"
            | "gridcolumngap"
            | "top"
            | "right"
            | "bottom"
            | "left"
            | "x"
            | "y"
            | "fontsize"
            | "lineheight"
            | "letterspacing"
            | "wordspacing"
            | "borderradius"
            | "bordertopleftradius"
            | "bordertoprightradius"
            | "borderbottomleftradius"
            | "borderbottomrightradius"
            | "borderwidth"
            | "bordertopwidth"
            | "borderrightwidth"
            | "borderbottomwidth"
            | "borderleftwidth"
            | "outlinewidth"
            | "outlineoffset"
            | "textstrokewidth"
            | "textdecorationthickness"
            | "textindent"
            | "textunderlineoffset"
            | "tabsize"
            | "baselineshift"
            | "borderspacing"
            | "perspective"
    )
}

fn is_string_length_property(key: &str) -> bool {
    matches!(
        key,
        "flex"
            | "gridtemplatecolumns"
            | "gridtemplaterows"
            | "gridautocolumns"
            | "gridautorows"
            | "border"
            | "bordertop"
            | "borderright"
            | "borderbottom"
            | "borderleft"
            | "outline"
            | "boxshadow"
            | "textshadow"
            | "textstroke"
            | "objectposition"
            | "transform"
            | "transformorigin"
            | "perspectiveorigin"
            | "clippath"
            | "filter"
            | "backdropfilter"
            | "background"
            | "backgroundimage"
            | "backgroundposition"
            | "backgroundpositionx"
            | "backgroundpositiony"
            | "backgroundsize"
            | "borderimage"
            | "borderimageslice"
            | "borderimagewidth"
            | "borderimageoutset"
            | "mask"
            | "maskimage"
            | "masksize"
            | "maskposition"
    )
}

fn resolve_animation_lengths(
    animations: &mut [PropertyAnimation],
    ctx: &StyleContext,
    own_font_size: f32,
    parent_font_size: f32,
) {
    for animation in animations {
        for (prop, keyframe) in animation.properties.iter_mut() {
            let key = animation_property_key(prop);
            if let Some(from) = keyframe.from.as_ref() {
                if let Some(normalized) =
                    normalize_animation_value(&key, from, ctx, own_font_size, parent_font_size)
                {
                    keyframe.from = Some(normalized);
                }
            }
            if let Some(normalized) = normalize_animation_value(
                &key,
                &keyframe.to,
                ctx,
                own_font_size,
                parent_font_size,
            ) {
                keyframe.to = normalized;
            }
        }
    }
}

fn normalize_animation_value(
    key: &str,
    value: &serde_json::Value,
    ctx: &StyleContext,
    own_font_size: f32,
    parent_font_size: f32,
) -> Option<serde_json::Value> {
    let raw = value.as_str()?;
    if key == "fontsize" {
        let length = parse_length_token(raw).ok()?;
        let px = ctx.resolve_font_size(length, parent_font_size);
        return Some(serde_json::Value::String(format_px(px)));
    }
    if key == "lineheight" {
        let length = parse_length_token(raw).ok()?;
        let resolved = ctx.resolve_line_height(length, own_font_size);
        return Some(serde_json::Value::String(format_number(resolved.to_px())));
    }
    if is_typed_length_property(key) {
        let length = parse_length_token(raw).ok()?;
        let resolved = ctx.resolve_length(length, own_font_size);
        return match resolved {
            LengthPercentage::Points(px) => {
                Some(serde_json::Value::String(format_px(px)))
            }
            LengthPercentage::Percent(pct) => Some(serde_json::Value::String(format!(
                "{}%",
                pct * 100.0
            ))),
            LengthPercentage::Relative(_) => None,
            LengthPercentage::Calc(calc) => Some(serde_json::Value::String(calc.to_css_string())),
        };
    }
    if is_string_length_property(key) {
        return Some(serde_json::Value::String(normalize_relative_units(
            raw,
            ctx,
            own_font_size,
        )));
    }
    None
}

/// Rewrites relative-unit tokens inside a free-form CSS string using a
/// structured tokenizer (not regex). Percentages and absolute lengths pass
/// through. `url(...)` spans and quoted strings are preserved verbatim so
/// data URIs are never altered. Only `em|rem|vh|vw|vmin|vmax` dimensions
/// become `px`.
fn normalize_relative_units(raw: &str, ctx: &StyleContext, em_base: f32) -> String {
    if raw.is_empty() {
        return raw.to_string();
    }
    let lower = raw.to_ascii_lowercase();
    if !RESOLVABLE_FREE_FORM_UNITS
        .iter()
        .any(|m| lower.contains(m))
    {
        return raw.to_string();
    }
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < chars.len() {
        if matches_url_at(&chars, i) {
            let start = i;
            i += 4;
            let mut depth = 1;
            while i < chars.len() && depth > 0 {
                if chars[i] == '(' {
                    depth += 1;
                } else if chars[i] == ')' {
                    depth -= 1;
                }
                i += 1;
            }
            out.push_str(&chars[start..i].iter().collect::<String>());
            continue;
        }
        if chars[i] == '\'' || chars[i] == '"' {
            let q = chars[i];
            out.push(q);
            i += 1;
            while i < chars.len() {
                out.push(chars[i]);
                if chars[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if let Some((next, value, unit)) = parse_number_unit(&chars, i) {
            if let Some(px) = resolve_unit_token(value, &unit, ctx, em_base) {
                out.push_str(&format_px(px));
                i = next;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn matches_url_at(chars: &[char], i: usize) -> bool {
    if i + 4 > chars.len() {
        return false;
    }
    chars[i..i + 4].iter().collect::<String>().eq_ignore_ascii_case("url(")
}

fn parse_number_unit(chars: &[char], start: usize) -> Option<(usize, f32, String)> {
    let mut i = start;
    if i < chars.len() && (chars[i] == '-' || chars[i] == '+') {
        if i + 1 >= chars.len() || !(chars[i + 1].is_ascii_digit() || chars[i + 1] == '.') {
            return None;
        }
        i += 1;
    }
    let mut seen_digit = false;
    let mut seen_dot = false;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            seen_digit = true;
            i += 1;
        } else if chars[i] == '.' && !seen_dot {
            seen_dot = true;
            i += 1;
        } else {
            break;
        }
    }
    if !seen_digit {
        return None;
    }
    let num_str: String = chars[start..i].iter().collect();
    let value: f32 = num_str.parse().ok()?;
    let u_start = i;
    while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '%') {
        i += 1;
    }
    if u_start == i {
        return None;
    }
    let unit: String = chars[u_start..i].iter().collect();
    let lower = unit.to_ascii_lowercase();
    if !RESOLVABLE_FREE_FORM_UNITS.contains(&lower.as_str()) {
        return None;
    }
    if i < chars.len() && chars[i].is_ascii_alphabetic() {
        return None;
    }
    Some((i, value, lower))
}

const RESOLVABLE_FREE_FORM_UNITS: [&str; 19] = [
    "em", "rem", "vh", "vw", "vmin", "vmax", "ch", "ex", "lh", "rlh", "in", "cm", "mm", "q",
    "pt", "pc", "px", "%", "deg",
];

fn resolve_unit_token(value: f32, unit: &str, ctx: &StyleContext, em_base: f32) -> Option<f32> {
    use crate::values::{RelativeLength, RelativeUnit};
    if let Some(factor) = crate::values::absolute_unit_factor(unit) {
        let v = value * factor;
        return if v.is_finite() { Some(v) } else { None };
    }
    if unit == "px" || unit == "%" || unit == "deg" {
        return None;
    }
    let rel_unit = match unit {
        "em" => RelativeUnit::Em,
        "rem" => RelativeUnit::Rem,
        "vh" => RelativeUnit::Vh,
        "vw" => RelativeUnit::Vw,
        "vmin" => RelativeUnit::Vmin,
        "vmax" => RelativeUnit::Vmax,
        "ch" => RelativeUnit::Ch,
        "ex" => RelativeUnit::Ex,
        "lh" => RelativeUnit::Lh,
        "rlh" => RelativeUnit::Rlh,
        _ => return None,
    };
    Some(ctx.resolve_relative(RelativeLength::new(value, rel_unit), em_base))
}

fn format_number(value: f32) -> String {
    let value = if value.is_finite() { value } else { 0.0 };
    let rounded = (value * 1000.0).round() / 1000.0;
    if (rounded.fract()).abs() < 1e-4 {
        format!("{}", rounded.round() as i64)
    } else {
        let text = format!("{:.3}", rounded);
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn format_px(value: f32) -> String {
    format!("{}px", format_number(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Style;

    fn ctx() -> StyleContext {
        StyleContext::new(1000.0, 500.0, 16.0)
    }

    fn node(style: Style) -> Node {
        Node {
            tag: "div".to_string(),
            style: Some(style),
            ..Default::default()
        }
    }

    #[test]
    fn canonicalizes_position_keywords() {
        let mut nodes = vec![node(Style {
            background_position: Some("center".to_string()),
            object_position: Some("left 10px center".to_string()),
            transform_origin: Some("bottom".to_string()),
            perspective_origin: Some("right 11% bottom".to_string()),
            ..Default::default()
        })];
        compute_node_styles(&mut nodes, &ctx());
        let s = nodes[0].style.as_ref().unwrap();
        assert_eq!(s.background_position.as_deref(), Some("50% 50%"));
        assert_eq!(s.object_position.as_deref(), Some("10px 50%"));
        assert_eq!(s.transform_origin.as_deref(), Some("50% 100%"));
        assert_eq!(s.perspective_origin.as_deref(), Some("89% 100%"));
    }

    #[test]
    fn resolves_em_and_rem() {
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Rem))),
            padding: Some(BoxEdges {
                top: LengthPercentage::Relative(RelativeLength::new(1.0, RelativeUnit::Em)),
                right: LengthPercentage::Points(0.0),
                bottom: LengthPercentage::Points(0.0),
                left: LengthPercentage::Points(0.0),
            }),
            ..Default::default()
        })];
        nodes[0].children.push(Node {
            tag: "p".to_string(),
            style: Some(Style {
                padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                    0.5,
                    RelativeUnit::Em,
                ))),
                ..Default::default()
            }),
            ..Default::default()
        });

        compute_node_styles(&mut nodes, &ctx());

        let root = &nodes[0];
        assert_eq!(root.style.as_ref().unwrap().font_size, Some(LengthPercentage::Points(32.0)));
        assert_eq!(
            root.style.as_ref().unwrap().padding.clone().unwrap().top,
            LengthPercentage::Points(32.0)
        );
        assert_eq!(
            nodes[0].children[0].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(16.0)),
            "p inherits the 32px parent, so 0.5em is 16px"
        );
    }

    #[test]
    fn mixed_calc_declarations_become_calc_lengths() {
        let mut style = Style::default();
        style
            .raw_css_decls
            .insert("width".to_string(), "calc(100% - 48px)".to_string());
        style
            .raw_css_decls
            .insert("left".to_string(), "calc(50% - 100px)".to_string());
        style
            .raw_css_decls
            .insert("max-width".to_string(), "clamp(200px, 50% - 20px, 400px)".to_string());
        style
            .raw_css_decls
            .insert("padding-left".to_string(), "calc(10% + 8px)".to_string());
        let mut nodes = vec![node(style)];
        compute_node_styles(&mut nodes, &ctx());
        let s = nodes[0].style.as_ref().unwrap();
        assert_eq!(
            s.width,
            Some(LengthPercentageAuto::Calc(crate::values::MixedLengthCalc::new(1.0, -48.0)))
        );
        match &s.width {
            Some(LengthPercentageAuto::Calc(c)) => assert_eq!(c.evaluate(1000.0), 952.0),
            other => panic!("expected Calc width, got {other:?}"),
        }
        assert_eq!(
            s.left,
            Some(LengthPercentageAuto::Calc(crate::values::MixedLengthCalc::new(0.5, -100.0)))
        );
        let clamped = match &s.max_width {
            Some(LengthPercentageAuto::Calc(c)) => c,
            other => panic!("expected Calc max_width, got {other:?}"),
        };
        assert_eq!(clamped.evaluate(600.0), 280.0);
        assert_eq!(
            s.padding_left,
            Some(LengthPercentage::Calc(crate::values::MixedLengthCalc::new(0.1, 8.0)))
        );
    }

    #[test]
    fn resolves_values4_font_relative_units() {
        // Root: 20px font, 30px line-height => lh basis 30, rlh basis 30.
        // ch/ex = 0.5 * em_base (own font size).
        let mut nodes = vec![node_from_json(serde_json::json!({
            "tag": "div",
            "style": {
                "fontSize": "20px",
                "lineHeight": "30px",
                "paddingTop": "2lh",
                "paddingLeft": "10ch",
                "marginTop": "4ex",
                "width": "1in"
            },
            "children": [
                {
                    "tag": "p",
                    "style": {
                        "fontSize": "10px",
                        "lineHeight": "40px",
                        "paddingTop": "1lh",
                        "paddingLeft": "1rlh",
                        "paddingRight": "2ch"
                    }
                },
                {
                    "tag": "span",
                    "style": { "paddingTop": "1rlh" }
                }
            ]
        }))];
        compute_node_styles(&mut nodes, &ctx());
        let root = nodes[0].style.as_ref().unwrap();
        assert_eq!(root.padding_top, Some(LengthPercentage::Points(60.0)), "2lh of 30px");
        assert_eq!(root.padding_left, Some(LengthPercentage::Points(100.0)), "10ch of 20px em");
        assert_eq!(root.margin_top, Some(LengthPercentageAuto::Points(40.0)), "4ex of 20px em");
        assert_eq!(root.width, Some(LengthPercentageAuto::Points(96.0)), "1in = 96px");

        let kid = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(kid.padding_top, Some(LengthPercentage::Points(40.0)), "1lh of own 40px");
        assert_eq!(kid.padding_left, Some(LengthPercentage::Points(30.0)), "1rlh of root 30px");
        assert_eq!(kid.padding_right, Some(LengthPercentage::Points(10.0)), "2ch of 10px em");

        let span = nodes[0].children[1].style.as_ref().unwrap();
        assert_eq!(span.padding_top, Some(LengthPercentage::Points(30.0)), "inherited rlh basis");
    }

    #[test]
    fn uses_css_ua_font_sizes_for_em() {
        let mut heading = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });
        heading.tag = "h1".to_string();

        let mut paragraph = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });
        paragraph.tag = "p".to_string();
        paragraph.content = Some("Paragraph".to_string());

        let mut generic_text = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });
        generic_text.content = Some("Generic text".to_string());

        let container = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });

        let mut nodes = vec![heading, paragraph, generic_text, container];
        compute_node_styles(&mut nodes, &ctx());

        assert_eq!(
            nodes[0].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(32.0)),
            "h1 is 2em of the 16px root"
        );
        assert_eq!(
            nodes[1].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(16.0)),
            "p inherits the 16px root"
        );
        assert_eq!(
            nodes[2].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(16.0)),
            "generic text inherits the 16px root"
        );
        assert_eq!(
            nodes[3].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(16.0)),
            "a container without text should inherit the root size"
        );
    }

    #[test]
    fn table_cells_inherit_the_table_font_size_for_em() {
        let mut table = node(Style {
            font_size: Some(LengthPercentage::Points(26.0)),
            ..Default::default()
        });
        table.tag = "table".to_string();

        let mut cell = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });
        cell.tag = "td".to_string();
        table.children.push(cell);

        let mut sized_cell = node(Style {
            font_size: Some(LengthPercentage::Relative(RelativeLength::new(
                1.5,
                RelativeUnit::Em,
            ))),
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });
        sized_cell.tag = "td".to_string();
        table.children.push(sized_cell);

        let mut nodes = vec![table];
        compute_node_styles(&mut nodes, &ctx());

        assert_eq!(
            nodes[0].children[0].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(26.0)),
            "td should inherit the table's computed font size"
        );
        let sized = nodes[0].children[1].style.as_ref().unwrap();
        assert_eq!(
            sized.font_size,
            Some(LengthPercentage::Points(39.0)),
            "an explicit td fontSize should still resolve against the table"
        );
        assert_eq!(
            sized.padding_top,
            Some(LengthPercentage::Points(39.0)),
            "the em base follows the td's explicit size"
        );
    }

    #[test]
    fn resolves_viewport_units() {
        let mut nodes = vec![node(Style {
            width: Some(LengthPercentageAuto::Relative(RelativeLength::new(50.0, RelativeUnit::Vw))),
            height: Some(LengthPercentageAuto::Relative(RelativeLength::new(50.0, RelativeUnit::Vh))),
            min_width: Some(LengthPercentageAuto::Relative(RelativeLength::new(10.0, RelativeUnit::Vmin))),
            max_width: Some(LengthPercentageAuto::Relative(RelativeLength::new(10.0, RelativeUnit::Vmax))),
            ..Default::default()
        })];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.width, Some(LengthPercentageAuto::Points(500.0)));
        assert_eq!(style.height, Some(LengthPercentageAuto::Points(250.0)));
        assert_eq!(style.min_width, Some(LengthPercentageAuto::Points(50.0)));
        assert_eq!(style.max_width, Some(LengthPercentageAuto::Points(100.0)));
    }

    #[test]
    fn resolves_font_size_percentage_and_line_height() {
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Em))),
            line_height: Some(LengthPercentage::Relative(RelativeLength::new(1.5, RelativeUnit::Em))),
            ..Default::default()
        })];
        nodes[0].children.push(Node {
            tag: "p".to_string(),
            style: Some(Style {
                font_size: Some(LengthPercentage::Percent(0.5)),
                ..Default::default()
            }),
            ..Default::default()
        });
        compute_node_styles(&mut nodes, &ctx());
        assert_eq!(
            nodes[0].style.as_ref().unwrap().line_height,
            Some(LengthPercentage::Points(1.5))
        );
        assert_eq!(
            nodes[0].children[0].style.as_ref().unwrap().font_size,
            Some(LengthPercentage::Points(16.0))
        );
    }

    #[test]
    fn phase6_webkit_fill_inherits_independently_of_color() {
        let red = Color::parse("rgb(255, 0, 0)").unwrap();
        let blue = Color::parse("rgb(0, 0, 255)").unwrap();
        let green = Color::parse("rgb(0, 255, 0)").unwrap();
        let mut nodes = vec![node(Style {
            color: Some(blue),
            webkit_text_fill_color: Some(red),
            ..Default::default()
        })];
        nodes[0].children.push(Node {
            tag: "p".to_string(),
            style: Some(Style {
                color: Some(green),
                ..Default::default()
            }),
            ..Default::default()
        });
        compute_node_styles(&mut nodes, &ctx());
        let child = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(child.webkit_text_fill_color, Some(red));
        assert_eq!(child.color, Some(green));
    }

    #[test]
    fn phase6_typography_inherits_but_decoration_line_does_not() {
        let mut nodes = vec![node(Style {
            text_decoration_line: Some(crate::style::TextDecorationLine {
                bits: crate::style::TextDecorationLine::UNDERLINE,
            }),
            tab_size: Some(crate::style::TabSize::Number(4.0)),
            font_stretch: Some(crate::style::FontStretch::Percent(75.0)),
            text_indent: Some(crate::style::TextIndent {
                length: LengthPercentage::Points(10.0),
                hanging: false,
                each_line: false,
            }),
            ..Default::default()
        })];
        nodes[0].children.push(Node {
            tag: "p".to_string(),
            style: Some(Style::default()),
            ..Default::default()
        });
        compute_node_styles(&mut nodes, &ctx());
        let child = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(child.text_decoration_line, None);
        assert_eq!(child.tab_size, Some(crate::style::TabSize::Number(4.0)));
        assert_eq!(
            child.font_stretch,
            Some(crate::style::FontStretch::Percent(75.0))
        );
        assert_eq!(
            child.text_indent.as_ref().map(|t| t.length.clone()),
            Some(LengthPercentage::Points(10.0))
        );
    }

    #[test]
    fn resolves_pixel_line_height_to_multiplier() {
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Points(18.0)),
            line_height: Some(LengthPercentage::Points(28.0)),
            ..Default::default()
        })];
        compute_node_styles(&mut nodes, &ctx());
        let lh = nodes[0].style.as_ref().unwrap().line_height.clone().unwrap();
        match lh {
            LengthPercentage::Points(mult) => {
                assert!((mult - (28.0 / 18.0)).abs() < 1e-4, "expected 28/18 multiplier, got {mult}");
            }
            other => panic!("expected Points multiplier, got {:?}", other),
        }
    }

    #[test]
    fn normalizes_free_form_length_strings() {
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Points(20.0)),
            grid_template_columns: Some("2em 1fr".to_string()),
            border: Some("0.1em solid #fff".to_string()),
            transform: Some("translateX(2em) translateY(10vmin) translateZ(10vmax)".to_string()),
            box_shadow: Some("0 0.5em 1em #000".to_string()),
            background_image: Some("url(data:image/svg+xml;base64,2em)".to_string()),
            ..Default::default()
        })];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.grid_template_columns.as_deref(), Some("40px 1fr"));
        assert_eq!(style.border.as_deref(), Some("2px solid #fff"));
        assert_eq!(style.border_width, Some(LengthPercentage::Points(2.0)));
        assert_eq!(style.border_style, Some(BorderStyle::Solid));
        assert_eq!(style.border_color, Color::parse("#fff"));
        assert_eq!(
            style.transform.as_deref(),
            Some("translateX(40px) translateY(50px) translateZ(100px)")
        );
        assert_eq!(style.box_shadow.as_deref(), Some("rgb(0, 0, 0) 0 10px 20px"));
        assert_eq!(
            style.background_image.as_deref(),
            Some("url(data:image/svg+xml;base64,2em)")
        );
    }

    #[test]
    fn normalizes_animation_keyframes() {
        use crate::animation::KeyframeProperty;
        use std::collections::HashMap;

        let mut properties = HashMap::new();
        properties.insert(
            "width".to_string(),
            KeyframeProperty {
                from: Some(serde_json::json!("2em")),
                to: serde_json::json!("50%"),
            },
        );
        properties.insert(
            "transform".to_string(),
            KeyframeProperty {
                from: Some(serde_json::json!("translateX(1em)")),
                to: serde_json::json!("translateX(100px)"),
            },
        );
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Points(20.0)),
            ..Default::default()
        })];
        nodes[0].animations.push(PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: None,
            color_space: None,
            hue: None,
            properties,
        });
        compute_node_styles(&mut nodes, &ctx());
        let anim = &nodes[0].animations[0];
        assert_eq!(anim.properties["width"].from, Some(serde_json::json!("40px")));
        assert_eq!(anim.properties["width"].to, serde_json::json!("50%"));
        assert_eq!(
            anim.properties["transform"].from,
            Some(serde_json::json!("translateX(20px)"))
        );
    }

    #[test]
    fn ua_em_is_italic() {
        let mut nodes = vec![child("em", None), child("i", None)];
        compute_node_styles(&mut nodes, &ctx());
        for node in &nodes {
            assert_eq!(
                node.style.as_ref().unwrap().font_style,
                Some(crate::style::FontStyle::Italic),
                "{} should be italic",
                node.tag
            );
        }
    }

    #[test]
    fn special_nodes_keep_their_default_metrics() {
        let mut parent = child(
            "div",
            Some(Style {
                font_size: Some(LengthPercentage::Points(40.0)),
                font_weight: Some(crate::style::FontWeight::Numeric(300)),
                color: Some(Color::from_hex("#ff0000").unwrap()),
                ..Default::default()
            }),
        );
        parent.children.push(child("ticker", None));
        parent.children.push(child("counter", None));

        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());

        for node in &nodes[0].children {
            let style = node.style.as_ref().unwrap();
            assert_eq!(style.font_size, None, "{} keeps its own size", node.tag);
            assert_eq!(
                style.font_weight, None,
                "{} keeps its own weight",
                node.tag
            );
            // Non-metric inherited text still applies.
            assert_eq!(style.color, Some(Color::from_hex("#ff0000").unwrap()));
        }
    }

    #[test]
    fn special_nodes_honor_explicit_metrics() {
        let mut ticker = child(
            "ticker",
            Some(Style {
                font_size: Some(LengthPercentage::Relative(RelativeLength::new(
                    2.0,
                    RelativeUnit::Em,
                ))),
                font_weight: Some(crate::style::FontWeight::Numeric(700)),
                ..Default::default()
            }),
        );
        ticker.children.clear();
        let mut parent = child(
            "div",
            Some(Style {
                font_size: Some(LengthPercentage::Points(40.0)),
                ..Default::default()
            }),
        );
        parent.children.push(ticker);

        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());

        let style = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(style.font_size, Some(LengthPercentage::Points(80.0)));
        assert_eq!(
            style.font_weight,
            Some(crate::style::FontWeight::Numeric(700))
        );
    }

    #[test]
    fn pass_is_idempotent() {
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Rem))),
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(1.0, RelativeUnit::Em))),
            ..Default::default()
        })];
        compute_node_styles(&mut nodes, &ctx());
        let once = nodes[0].style.clone();
        compute_node_styles(&mut nodes, &ctx());
        assert_eq!(nodes[0].style, once);
    }

    fn node_from_json(value: serde_json::Value) -> Node {
        serde_json::from_value(value).expect("node json parses")
    }

    #[test]
    fn inline_object_custom_properties_and_calc_resolve() {
        let mut nodes = vec![node_from_json(serde_json::json!({
            "tag": "div",
            "style": {
                "--pad": "24px",
                "padding": "var(--pad)",
                "width": "calc(12px * 2 + 4px)"
            }
        }))];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.padding.clone().map(|e| e.top), Some(LengthPercentage::Points(24.0)));
        assert_eq!(style.padding.clone().map(|e| e.left), Some(LengthPercentage::Points(24.0)));
        assert_eq!(style.width, Some(LengthPercentageAuto::Points(28.0)));
        assert!(style.custom_properties.is_empty(), "custom props consumed by computed pass");
        assert!(style.raw_css_decls.is_empty(), "raw decls consumed by computed pass");
    }

    #[test]
    fn phase4_inherited_image_rendering_and_empty_cells() {
        let mut nodes = vec![node_from_json(serde_json::json!({
            "tag": "div",
            "style": { "imageRendering": "pixelated", "emptyCells": "hide" },
            "children": [{ "tag": "img", "style": {} }]
        }))];
        compute_node_styles(&mut nodes, &ctx());
        let child = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(child.image_rendering, Some(crate::style::ImageRendering::Pixelated));
        assert_eq!(child.empty_cells, Some(crate::style::EmptyCells::Hide));
    }

    #[test]
    fn phase4_var_shorthand_resolves_and_clears_raw() {
        let mut nodes = vec![node_from_json(serde_json::json!({
            "tag": "div",
            "style": {
                "--pi": "center",
                "--ff": "column wrap",
                "placeItems": "var(--pi)",
                "flexFlow": "var(--ff)"
            }
        }))];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.align_items, Some(crate::style::AlignItems::Center));
        assert_eq!(style.justify_items, Some(crate::style::AlignItems::Center));
        assert_eq!(style.flex_direction, Some(crate::style::FlexDirection::Column));
        assert_eq!(style.flex_wrap, Some(crate::style::FlexWrap::Wrap));
        assert!(style.raw_css_decls.is_empty(), "raw decls consumed: {:?}", style.raw_css_decls);
    }

    #[test]
    fn logical_box_properties_resolve_under_ltr() {
        let mut nodes = vec![node_from_json(serde_json::json!({
            "tag": "div",
            "style": "margin-inline: 10px 30px; padding-block: 8px 16px; inset: 4px"
        }))];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.margin_left, Some(LengthPercentageAuto::Points(10.0)));
        assert_eq!(style.margin_right, Some(LengthPercentageAuto::Points(30.0)));
        assert_eq!(style.padding_top, Some(LengthPercentage::Points(8.0)));
        assert_eq!(style.padding_bottom, Some(LengthPercentage::Points(16.0)));
        for inset in [style.top.clone(), style.right.clone(), style.bottom.clone(), style.left.clone()] {
            assert_eq!(inset, Some(LengthPercentageAuto::Points(4.0)));
        }
    }

    #[test]
    fn logical_properties_resolve_against_inherited_rtl_direction() {
        let mut nodes = vec![node_from_json(serde_json::json!({
            "tag": "div",
            "style": { "direction": "rtl" },
            "children": [{
                "tag": "div",
                "style": "padding-inline-start: 24px; border-inline-start: 4px solid #2563eb; border-start-start-radius: 12px; text-align: start"
            }]
        }))];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(style.padding_right, Some(LengthPercentage::Points(24.0)));
        assert_eq!(style.border_right_width, Some(LengthPercentage::Points(4.0)));
        assert_eq!(style.border_top_right_radius, Some(LengthPercentage::Points(12.0)));
        assert_eq!(style.text_align, Some(TextAlign::Right));
    }

    #[test]
    fn var_inside_box_shadow_and_transform_resolves() {
        let mut nodes = vec![node_from_json(serde_json::json!({
            "tag": "div",
            "style": "--glow: #ff0000; --dx: 10px; box-shadow: 0 0 20px var(--glow); transform: translateX(var(--dx))"
        }))];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.box_shadow.as_deref(), Some("rgb(255, 0, 0) 0 0 20px"));
        assert_eq!(style.transform.as_deref(), Some("translateX(10px)"));
    }

    #[test]
    fn font_size_clamp_updates_em_base_for_same_node_padding() {
        let ctx1920 = StyleContext::new(1920.0, 1080.0, 16.0);
        let mut nodes = vec![node_from_json(serde_json::json!({
            "tag": "div",
            "style": "font-size: clamp(20px, 2vw, 30px); padding-left: 2em"
        }))];
        compute_node_styles(&mut nodes, &ctx1920);
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.font_size, Some(LengthPercentage::Points(30.0)));
        assert_eq!(style.padding_left, Some(LengthPercentage::Points(60.0)));
    }

    fn points(value: Option<LengthPercentage>) -> f32 {
        match value {
            Some(LengthPercentage::Points(p)) => p,
            other => panic!("expected points, got {other:?}"),
        }
    }

    fn child(tag: &str, style: Option<Style>) -> Node {
        Node {
            tag: tag.to_string(),
            style,
            ..Default::default()
        }
    }

    #[test]
    fn css_heading_sizes_and_weights_follow_ua_sheet() {
        let mut parent = child(
            "div",
            Some(Style {
                font_size: Some(LengthPercentage::Points(40.0)),
                ..Default::default()
            }),
        );
        for tag in ["h1", "h2", "h3", "h4", "h5", "h6"] {
            parent.children.push(child(tag, None));
        }

        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());

        let expected = [80.0, 60.0, 46.8, 40.0, 33.2, 26.8];
        for (node, size) in nodes[0].children.iter().zip(expected) {
            let style = node.style.as_ref().unwrap();
            assert!(
                (points(style.font_size.clone()) - size).abs() < 0.01,
                "{} should be {size}px, got {:?}",
                node.tag,
                style.font_size
            );
            assert_eq!(
                style.font_weight,
                Some(crate::style::FontWeight::Numeric(700)),
                "{} should be bold",
                node.tag
            );
        }
    }

    #[test]
    fn html_phase1_ua_defaults_address_pre_blockquote_dd() {
        use crate::style::{FontStyle, WhiteSpace};
        use crate::values::LengthPercentageAuto;
        let mut nodes = vec![
            child("address", None),
            child("pre", None),
            child("blockquote", None),
            child("dd", None),
            // Author values win over the UA sheet.
            child(
                "blockquote",
                Some(Style {
                    margin_left: Some(LengthPercentageAuto::Points(5.0)),
                    ..Default::default()
                }),
            ),
            child(
                "address",
                Some(Style {
                    font_style: Some(FontStyle::Normal),
                    ..Default::default()
                }),
            ),
        ];
        compute_node_styles(&mut nodes, &ctx());

        let addr = nodes[0].style.as_ref().unwrap();
        assert_eq!(addr.font_style, Some(FontStyle::Italic));

        let pre = nodes[1].style.as_ref().unwrap();
        assert_eq!(pre.white_space, Some(WhiteSpace::Pre));
        assert_eq!(pre.font_family.as_deref(), Some("monospace"));

        let bq = nodes[2].style.as_ref().unwrap();
        assert_eq!(bq.margin_left, Some(LengthPercentageAuto::Points(40.0)));
        assert_eq!(bq.margin_right, Some(LengthPercentageAuto::Points(40.0)));

        let dd = nodes[3].style.as_ref().unwrap();
        assert_eq!(dd.margin_left, Some(LengthPercentageAuto::Points(40.0)));
        assert_eq!(dd.margin_right, None);

        let bq_author = nodes[4].style.as_ref().unwrap();
        assert_eq!(bq_author.margin_left, Some(LengthPercentageAuto::Points(5.0)));
        assert_eq!(bq_author.margin_right, Some(LengthPercentageAuto::Points(40.0)));

        let addr_author = nodes[5].style.as_ref().unwrap();
        assert_eq!(addr_author.font_style, Some(FontStyle::Normal));
    }

    #[test]
    fn html_phase2_ua_defaults_inline_semantics() {
        use crate::style::{Direction, FontStyle, TextDecorationLine, TextDecorationStyle};
        use crate::values::Color;

        fn with_attrs(tag: &str, attrs: &[(&str, &str)]) -> Node {
            let mut node = child(tag, None);
            for (key, value) in attrs {
                node.attrs
                    .insert(key.to_string(), serde_json::Value::String(value.to_string()));
            }
            node
        }

        let mut parent = child(
            "div",
            Some(Style {
                font_size: Some(LengthPercentage::Points(40.0)),
                ..Default::default()
            }),
        );
        for tag in [
            "small", "sub", "sup", "code", "kbd", "samp", "mark", "a", "u", "ins", "s", "del",
            "cite", "var", "dfn", "i", "b",
        ] {
            parent.children.push(child(tag, None));
        }
        parent.children.push(with_attrs("abbr", &[("title", "HyperText")]));
        parent.children.push(child("abbr", None));
        parent.children.push(with_attrs("bdo", &[("dir", "rtl")]));
        parent.children.push(with_attrs("bdo", &[("dir", "ltr")]));

        // Author styles override every UA default.
        parent.children.push(child(
            "mark",
            Some(Style {
                background_color: Some(Color::new(0.0, 1.0, 1.0, 1.0)),
                color: Some(Color::WHITE),
                ..Default::default()
            }),
        ));
        parent.children.push(child(
            "code",
            Some(Style {
                font_family: Some("Fira Code".to_string()),
                ..Default::default()
            }),
        ));
        parent.children.push(child(
            "sub",
            Some(Style {
                font_size: Some(LengthPercentage::Points(10.0)),
                baseline_shift: Some(LengthPercentage::Points(5.0)),
                ..Default::default()
            }),
        ));
        parent.children.push(child(
            "a",
            Some(Style {
                color: Some(Color::new(1.0, 0.0, 0.0, 1.0)),
                text_decoration_line: Some(TextDecorationLine::NoneAll),
                ..Default::default()
            }),
        ));
        parent.children.push(child(
            "bdo",
            Some(Style {
                direction: Some(Direction::Ltr),
                ..Default::default()
            }),
        ));
        // The author-direction bdo above also carries dir=rtl below.
        parent.children.last_mut().unwrap().attrs.insert(
            "dir".to_string(),
            serde_json::Value::String("rtl".to_string()),
        );

        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());
        let kids = &nodes[0].children;
        let style_of = |i: usize| kids[i].style.as_ref().unwrap();
        let bits = |i: usize| style_of(i).text_decoration_line.map(|l| l.bits);

        // small/sub/sup: 0.833em of the 40px parent, ±0.33em baseline.
        assert!((points(style_of(0).font_size.clone()) - 33.32).abs() < 0.01);
        assert!((points(style_of(1).font_size.clone()) - 33.32).abs() < 0.01);
        assert!((points(style_of(1).baseline_shift.clone()) + 0.33 * 33.32).abs() < 0.01);
        assert!((points(style_of(2).baseline_shift.clone()) - 0.33 * 33.32).abs() < 0.01);
        // Monospace code family.
        for i in [3, 4, 5] {
            assert_eq!(style_of(i).font_family.as_deref(), Some("monospace"), "{i}");
        }
        // mark highlight.
        assert_eq!(style_of(6).background_color, Some(Color::new(1.0, 1.0, 0.0, 1.0)));
        assert_eq!(style_of(6).color, Some(Color::BLACK));
        // a link color + underline.
        assert_eq!(style_of(7).color, Some(Color::new(0.0, 0.0, 238.0 / 255.0, 1.0)));
        assert_eq!(bits(7), Some(TextDecorationLine::UNDERLINE));
        // u/ins underline, s/del line-through.
        assert_eq!(bits(8), Some(TextDecorationLine::UNDERLINE));
        assert_eq!(bits(9), Some(TextDecorationLine::UNDERLINE));
        assert_eq!(bits(10), Some(TextDecorationLine::LINE_THROUGH));
        assert_eq!(bits(11), Some(TextDecorationLine::LINE_THROUGH));
        // cite/var/dfn/i italic, b bold.
        for i in [12, 13, 14, 15] {
            assert_eq!(style_of(i).font_style, Some(FontStyle::Italic), "{i}");
        }
        assert_eq!(style_of(16).font_weight, Some(crate::style::FontWeight::Numeric(700)));
        // abbr[title] dotted underline; bare abbr plain.
        assert_eq!(bits(17), Some(TextDecorationLine::UNDERLINE));
        assert_eq!(style_of(17).text_decoration_style, Some(TextDecorationStyle::Dotted));
        assert_eq!(bits(18), None);
        assert_eq!(style_of(18).text_decoration_style, None);
        // bdo dir maps to direction when unset.
        assert_eq!(style_of(19).direction, Some(Direction::Rtl));
        assert_eq!(style_of(20).direction, Some(Direction::Ltr));
        // Author overrides win over every UA default above.
        assert_eq!(style_of(21).background_color, Some(Color::new(0.0, 1.0, 1.0, 1.0)));
        assert_eq!(style_of(21).color, Some(Color::WHITE));
        assert_eq!(style_of(22).font_family.as_deref(), Some("Fira Code"));
        assert!((points(style_of(23).font_size.clone()) - 10.0).abs() < 0.01);
        assert!((points(style_of(23).baseline_shift.clone()) - 5.0).abs() < 0.01);
        assert_eq!(style_of(24).color, Some(Color::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(bits(24), Some(0));
        assert_eq!(style_of(25).direction, Some(Direction::Ltr));
    }

    #[test]
    fn html_phase3_ua_defaults_button_fieldset_dialog_and_friends() {
        use crate::style::{AlignItems, Display, JustifyContent};

        let mut parent = child(
            "div",
            Some(Style {
                color: Some(Color::new(1.0, 0.0, 0.0, 1.0)),
                ..Default::default()
            }),
        );
        // open dialog via attrs
        let mut dialog_open = child("dialog", None);
        dialog_open.attrs.insert("open".to_string(), serde_json::json!(true));
        let dialog_closed = child("dialog", None);
        let mut meter_author = child(
            "meter",
            Some(Style {
                color: Some(Color::new(0.0, 0.0, 1.0, 1.0)),
                ..Default::default()
            }),
        );
        meter_author.attrs.insert("value".to_string(), serde_json::json!(0.5));

        parent.children.push(child("button", None)); // 0
        parent.children.push(child(
            "button",
            Some(Style {
                display: Some(Display::Flex),
                background_color: Some(Color::new(0.0, 1.0, 0.0, 1.0)),
                padding_top: Some(LengthPercentage::Points(99.0)),
                ..Default::default()
            }),
        )); // 1 author overrides
        parent.children.push(child("fieldset", None)); // 2
        parent.children.push(child("legend", None)); // 3
        parent.children.push(child("summary", None)); // 4
        parent.children.push(child("form", None)); // 5
        parent.children.push(child("details", None)); // 6
        parent.children.push(child("meter", None)); // 7
        parent.children.push(meter_author); // 8
        parent.children.push(dialog_open); // 9
        parent.children.push(dialog_closed); // 10

        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());
        let kids = &nodes[0].children;
        let s = |i: usize| kids[i].style.as_ref().unwrap();

        // button UA chrome
        assert_eq!(s(0).display, Some(Display::InlineFlex));
        assert_eq!(s(0).align_items, Some(AlignItems::Center));
        assert_eq!(s(0).justify_content, Some(JustifyContent::Center));
        assert_eq!(points(s(0).padding_top.clone()), 6.0);
        assert_eq!(points(s(0).padding_right.clone()), 14.0);
        assert_eq!(points(s(0).padding_bottom.clone()), 6.0);
        assert_eq!(points(s(0).padding_left.clone()), 14.0);
        assert_eq!(s(0).border.as_deref(), Some("1px solid #767676"));
        assert_eq!(points(s(0).border_radius.clone()), 4.0);
        assert_eq!(s(0).background_color, Color::parse("#efefef"));
        assert_eq!(s(0).color, Some(Color::BLACK));
        // author overrides win, other UA slots still fill
        assert_eq!(s(1).display, Some(Display::Flex));
        assert_eq!(s(1).background_color, Some(Color::new(0.0, 1.0, 0.0, 1.0)));
        assert_eq!(points(s(1).padding_top.clone()), 99.0);
        assert_eq!(points(s(1).padding_left.clone()), 14.0);
        // fieldset UA
        assert_eq!(s(2).border.as_deref(), Some("1px solid #c0c0c0"));
        assert_eq!(points(s(2).border_radius.clone()), 2.0);
        assert_eq!(points(s(2).padding_top.clone()), 10.0);
        assert_eq!(points(s(2).padding_right.clone()), 12.0);
        assert_eq!(points(s(2).padding_bottom.clone()), 12.0);
        assert_eq!(points(s(2).padding_left.clone()), 12.0);
        // legend / summary indents
        assert_eq!(points(s(3).padding_left.clone()), 2.0);
        assert_eq!(points(s(3).padding_right.clone()), 2.0);
        assert_eq!(points(s(4).padding_left.clone()), 18.0);
        assert_eq!(s(4).display, Some(Display::Block));
        // form/details are block containers
        assert_eq!(s(5).display, Some(Display::Block));
        assert_eq!(s(6).display, Some(Display::Block));
        // meter: radius UA, color left unset (band logic), author color kept
        assert_eq!(points(s(7).border_radius.clone()), 8.0);
        assert_eq!(s(7).color, None);
        assert_eq!(s(8).color, Some(Color::new(0.0, 0.0, 1.0, 1.0)));
        // open dialog UA box
        assert_eq!(s(9).background_color, Some(Color::WHITE));
        assert_eq!(s(9).color, Some(Color::BLACK));
        assert_eq!(s(9).border.as_deref(), Some("1px solid #000000"));
        assert_eq!(points(s(9).border_radius.clone()), 6.0);
        assert_eq!(points(s(9).padding_top.clone()), 16.0);
        assert!(s(9).box_shadow.is_some());
        // closed dialog gets no UA box
        assert_eq!(s(10).background_color, None);
    }

    #[test]
    fn paragraph_inherits_parent_size_and_weight() {
        let mut parent = child(
            "div",
            Some(Style {
                font_size: Some(LengthPercentage::Points(40.0)),
                font_weight: Some(crate::style::FontWeight::Numeric(300)),
                ..Default::default()
            }),
        );
        parent.children.push(child("p", None));
        parent.children.push(child(
            "p",
            Some(Style {
                font_size: Some(LengthPercentage::Relative(RelativeLength::new(
                    1.5,
                    RelativeUnit::Em,
                ))),
                font_weight: Some(crate::style::FontWeight::Numeric(700)),
                ..Default::default()
            }),
        ));

        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());

        let inherited = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(points(inherited.font_size.clone()), 40.0);
        assert_eq!(
            inherited.font_weight,
            Some(crate::style::FontWeight::Numeric(300))
        );

        let explicit = nodes[0].children[1].style.as_ref().unwrap();
        assert_eq!(points(explicit.font_size.clone()), 60.0);
        assert_eq!(
            explicit.font_weight,
            Some(crate::style::FontWeight::Numeric(700))
        );
    }

    #[test]
    fn inherits_all_supported_text_properties() {
        use crate::style::{
            Direction, FontStyle, FontVariantNumeric, OverflowWrap, TextAlign, TextTransform,
            Visibility, WhiteSpace, WordBreak,
        };

        let parent = child(
            "div",
            Some(Style {
                font_size: Some(LengthPercentage::Points(40.0)),
                font_weight: Some(crate::style::FontWeight::Numeric(300)),
                font_style: Some(FontStyle::Italic),
                font_family: Some("Inter".to_string()),
                color: Some(Color::from_hex("#ff0000").unwrap()),
                line_height: Some(LengthPercentage::Points(1.5)),
                letter_spacing: Some(LengthPercentage::Relative(RelativeLength::new(
                    0.1,
                    RelativeUnit::Em,
                ))),
                word_spacing: Some(LengthPercentage::Relative(RelativeLength::new(
                    0.25,
                    RelativeUnit::Em,
                ))),
                text_align: Some(TextAlign::Center),
                direction: Some(Direction::Rtl),
                text_transform: Some(TextTransform::Uppercase),
                font_variant_numeric: Some(FontVariantNumeric::TabularNums),
                font_feature_settings: Some("'kern'".to_string()),
                text_shadow: Some("0 0 1px #000".to_string()),
                white_space: Some(WhiteSpace::Pre),
                word_break: Some(WordBreak::BreakAll),
                overflow_wrap: Some(OverflowWrap::Anywhere),
                visibility: Some(Visibility::Hidden),
                ..Default::default()
            }),
        )
        .with_child(child("p", None));

        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());

        let style = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(points(style.font_size.clone()), 40.0);
        assert_eq!(
            style.font_weight,
            Some(crate::style::FontWeight::Numeric(300))
        );
        assert_eq!(style.font_style, Some(FontStyle::Italic));
        assert_eq!(style.font_family.as_deref(), Some("Inter"));
        assert_eq!(style.color, Some(Color::from_hex("#ff0000").unwrap()));
        assert_eq!(style.line_height, Some(LengthPercentage::Points(1.5)));
        assert_eq!(style.letter_spacing, Some(LengthPercentage::Points(4.0)));
        assert_eq!(style.word_spacing, Some(LengthPercentage::Points(10.0)));
        assert_eq!(style.text_align, Some(TextAlign::Center));
        assert_eq!(style.direction, Some(Direction::Rtl));
        assert_eq!(style.text_transform, Some(TextTransform::Uppercase));
        assert_eq!(
            style.font_variant_numeric,
            Some(FontVariantNumeric::TabularNums)
        );
        assert_eq!(style.font_feature_settings.as_deref(), Some("'kern'"));
        assert_eq!(style.text_shadow.as_deref(), Some("rgb(0, 0, 0) 0 0 1px"));
        assert_eq!(style.white_space, Some(WhiteSpace::Pre));
        assert_eq!(style.word_break, Some(WordBreak::BreakAll));
        assert_eq!(style.overflow_wrap, Some(OverflowWrap::Anywhere));
        assert_eq!(style.visibility, Some(Visibility::Hidden));
    }

    #[test]
    fn root_defaults_and_root_color() {
        let mut nodes = vec![child("div", None)];
        compute_node_styles(
            &mut nodes,
            &ctx().with_root_color(Color::from_hex("#00ff00").unwrap()),
        );

        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(points(style.font_size.clone()), 16.0);
        assert_eq!(
            style.font_weight,
            Some(crate::style::FontWeight::Numeric(400))
        );
        assert_eq!(style.font_family.as_deref(), Some("Google Sans"));
        assert_eq!(style.color, Some(Color::from_hex("#00ff00").unwrap()));
        assert_eq!(style.text_align, None);
    }

    #[test]
    fn table_is_a_cascade_boundary() {
        use crate::style::TextAlign;

        let table = child(
            "table",
            None,
        )
        .with_child(
            child("tbody", None)
                .with_child(child("tr", None).with_child(child("td", None))),
        );
        let parent = child(
            "div",
            Some(Style {
                font_size: Some(LengthPercentage::Points(40.0)),
                font_weight: Some(crate::style::FontWeight::Numeric(300)),
                color: Some(Color::from_hex("#ff0000").unwrap()),
                text_align: Some(TextAlign::Right),
                ..Default::default()
            }),
        )
        .with_child(table);

        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());

        let table_style = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(points(table_style.font_size.clone()), 40.0);
        assert_eq!(table_style.color, Some(Color::from_hex("#ff0000").unwrap()));
        assert_eq!(table_style.text_align, Some(TextAlign::Right));

        let td = &nodes[0].children[0].children[0].children[0].children[0];
        assert_eq!(td.tag, "td");
        assert!(
            td.style.is_none(),
            "table internals are left to table_node: {:?}",
            td.style
        );
    }

    #[test]
    fn keyframe_styles_resolve_relative_units() {
        let ctx = StyleContext::new(1000.0, 500.0, 20.0);
        let mut style = Style {
            transform: Some(
                "translateX(2em) translateY(10vw) rotate(0.5turn)".to_string(),
            ),
            border_width: Some(LengthPercentage::Relative(RelativeLength::new(
                2.0,
                RelativeUnit::Em,
            ))),
            box_shadow: Some("0 0 2rem rgba(0,0,0,0.5)".to_string()),
            ..Default::default()
        };

        ctx.resolve_keyframe_style(&mut style);

        assert_eq!(
            style.transform.as_deref(),
            Some("translateX(40px) translateY(100px) rotate(0.5turn)")
        );
        assert_eq!(
            style.border_width,
            Some(LengthPercentage::Points(40.0))
        );
        assert_eq!(
            style.box_shadow.as_deref(),
            Some("0 0 40px rgba(0,0,0,0.5)")
        );
    }

    fn kw_style(decls: &str) -> Style {
        crate::style_string::parse_inline_style_str(decls).unwrap()
    }

    #[test]
    fn phase2_currentcolor_resolves_against_own_color() {
        let mut nodes = vec![node(kw_style(
            "color: lime; background-color: currentcolor; border-top-color: currentcolor",
        ))];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        let lime = Color::parse("lime").unwrap();
        assert_eq!(style.background_color, Some(lime));
        assert_eq!(style.border_top_color, Some(lime));
        assert!(
            style.raw_css_decls.is_empty(),
            "currentcolor must not leak raw decls: {:?}",
            style.raw_css_decls
        );

        // color-mix with currentcolor resolves after substitution.
        let mut nodes = vec![node(kw_style(
            "color: red; background-color: color-mix(in srgb, currentcolor, white)",
        ))];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        let mixed = style.background_color.unwrap();
        assert!(mixed.r > 0.9 && mixed.g > 0.4 && mixed.g < 0.6 && mixed.b > 0.4 && mixed.b < 0.6, "{mixed:?}");
    }

    #[test]
    fn phase2_text_decoration_color_inherit_re_resolves_currentcolor() {
        let parent = node(kw_style("color: rgb(255, 0, 0); text-decoration-color: currentcolor"))
            .with_child(node(kw_style("color: rgb(0, 255, 0); text-decoration-color: inherit")));
        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());
        let parent_style = nodes[0].style.as_ref().unwrap();
        assert_eq!(parent_style.text_decoration_color, Color::parse("rgb(255, 0, 0)"));
        let child = &nodes[0].children[0];
        assert_eq!(
            child.style.as_ref().unwrap().text_decoration_color,
            Color::parse("rgb(0, 255, 0)")
        );
    }

    #[test]
    fn phase2_clip_path_calc_and_size_canonicalization() {
        let mut nodes = vec![node(kw_style(
            "font-size: 40px; clip-path: circle(calc(10px + 0.5em) at -50% 50%); background-size: calc(10px + 0.5em) calc(10px - 0.5em)",
        ))];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.clip_path.as_deref(), Some("circle(30px at -50% 50%)"));
        assert_eq!(style.background_size.as_deref(), Some("30px 0px"));

        let mut nodes = vec![node(kw_style(
            "font-size: 40px; clip-path: circle(calc(10px - 0.5em) at 50% -50%); background-size: 1px",
        ))];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.clip_path.as_deref(), Some("circle(0px at 50% -50%)"));
        assert_eq!(style.background_size.as_deref(), Some("1px auto"));
    }

    #[test]
    fn inherit_works_on_non_inherited_properties() {
        let parent = child(
            "div",
            Some(kw_style(
                "background-color: #ff0000; border-radius: 8px; padding-top: 6px; font-size: 32px; opacity: 0.5",
            )),
        )
        .with_child(child(
            "span",
            Some(kw_style(
                "background-color: inherit; border-radius: inherit; padding-top: inherit; font-size: inherit; opacity: inherit",
            )),
        ));
        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());
        let kid = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(kid.background_color, Color::parse("#ff0000"));
        assert_eq!(kid.border_radius, Some(LengthPercentage::Points(8.0)));
        assert_eq!(kid.padding_top, Some(LengthPercentage::Points(6.0)));
        assert_eq!(kid.font_size, Some(LengthPercentage::Points(32.0)));
        assert_eq!(kid.opacity, Some(0.5));
        assert!(kid.css_keywords.is_empty(), "keywords cleared after resolution");
    }

    #[test]
    fn initial_resets_inherited_color() {
        let parent = child("div", Some(kw_style("color: #ff0000")))
            .with_child(child("span", Some(kw_style("color: initial"))))
            .with_child(child("span", None));
        // Second grandchild path: child of the `initial` node inherits white.
        let mut nodes = vec![parent];
        nodes[0].children[0].children = vec![child("b", None)];
        compute_node_styles(&mut nodes, &ctx());
        let kid = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(kid.color, Some(Color::WHITE), "initial = root color, not parent red");
        let grandkid = nodes[0].children[0].children[0].style.as_ref().unwrap();
        assert_eq!(grandkid.color, Some(Color::WHITE));
        let sibling = nodes[0].children[1].style.as_ref().unwrap();
        assert_eq!(sibling.color, Color::parse("#ff0000"), "plain sibling still inherits red");
    }

    #[test]
    fn unset_splits_inherited_and_non_inherited() {
        let parent = child(
            "div",
            Some(kw_style("color: #ff0000; background-color: #0000ff; opacity: 0.5")),
        )
        .with_child(child(
            "span",
            Some(kw_style("color: unset; background-color: unset; opacity: unset")),
        ));
        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());
        let kid = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(kid.color, Color::parse("#ff0000"), "inherited prop: unset = inherit");
        assert_eq!(kid.background_color, None, "non-inherited prop: unset = initial");
        assert_eq!(kid.opacity, Some(1.0), "opacity initial is 1.0");
    }

    #[test]
    fn all_unset_applies_to_all_except_direction() {
        let parent = child(
            "div",
            Some(kw_style(
                "color: #ff0000; background-color: #0000ff; direction: rtl; font-weight: 700",
            )),
        )
        .with_child(child("span", Some(kw_style("all: unset"))))
        .with_child(child("span", Some(kw_style("all: unset; color: #00ff00"))));
        let mut nodes = vec![parent];
        compute_node_styles(&mut nodes, &ctx());
        let first = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(first.color, Color::parse("#ff0000"), "all: unset on color = inherit");
        assert_eq!(first.background_color, None, "all: unset on background-color = initial");
        assert_eq!(
            first.direction,
            Some(crate::style::Direction::Rtl),
            "all must not touch direction"
        );
        assert_eq!(
            first.font_weight,
            Some(crate::style::FontWeight::Numeric(700)),
            "all: unset on inherited font-weight inherits the parent's 700"
        );
        let second = nodes[0].children[1].style.as_ref().unwrap();
        assert_eq!(second.color, Color::parse("#00ff00"), "typed value after all wins");
        assert_eq!(second.background_color, None);
    }

    #[test]
    fn registered_property_inherits_false_and_syntax_validation() {
        use crate::style::RegisteredCustomProperty;
        let mut props = std::collections::BTreeMap::new();
        props.insert(
            "--x".to_string(),
            RegisteredCustomProperty {
                name: "--x".to_string(),
                syntax: "<color>".to_string(),
                inherits: false,
                initial_value: Some("#ff0000".to_string()),
            },
        );
        props.insert(
            "--n".to_string(),
            RegisteredCustomProperty {
                name: "--n".to_string(),
                syntax: "<number>".to_string(),
                inherits: true,
                initial_value: Some("7".to_string()),
            },
        );
        let parent = child(
            "div",
            Some(kw_style("--x: #00ff00; --n: notanumber; color: var(--x)")),
        )
        .with_child(child("span", Some(kw_style("color: var(--x)"))));
        let mut nodes = vec![parent];
        compute_node_styles_with_theme_and_props(&mut nodes, &ctx(), None, &props);
        let root_style = nodes[0].style.as_ref().unwrap();
        assert_eq!(root_style.color, Color::parse("#00ff00"), "own valid --x wins");
        let kid = nodes[0].children[0].style.as_ref().unwrap();
        assert_eq!(
            kid.color,
            Color::parse("#ff0000"),
            "inherits:false resets to initial-value"
        );
        // Invalid <number> declaration on the root fell back to the seeded
        // initial (7) — observable only via a var() consumer; assert the
        // validator directly for the grammar itself.
        assert!(props["--n"].is_valid_value("7"));
        assert!(!props["--n"].is_valid_value("7px"));
        assert!(props["--x"].is_valid_value("#00ff00"));
        assert!(!props["--x"].is_valid_value("12px"));
    }

    impl Node {
        fn with_child(mut self, child: Node) -> Node {
            self.children.push(child);
            self
        }
    }
}

#[cfg(test)]
mod runtime_css_tests {
    use super::*;

    fn ctx() -> StyleContext {
        StyleContext::new(800.0, 600.0, 16.0)
    }

    #[test]
    fn runtime_time_vars_and_el_survive_computed_pass() {
        let mut nodes = vec![
            serde_json::from_value::<Node>(serde_json::json!({
                "tag": "div",
                "style": {
                    "--target": "card",
                    "--gap": "20px",
                    "transform": "translateX(calc(var(--j2v-time) * 100px))",
                    "opacity": "var(--j2v-progress)",
                    "width": "calc(el(var(--target), 'width') + var(--gap))",
                    "left": "el('card', 'right', 40)"
                }
            }))
            .expect("node parses"),
        ];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(
            style.raw_css_decls.get("transform").map(String::as_str),
            Some("translateX(calc(var(--j2v-time) * 100px))")
        );
        assert_eq!(
            style.raw_css_decls.get("opacity").map(String::as_str),
            Some("var(--j2v-progress)")
        );
        assert_eq!(
            style.raw_css_decls.get("width").map(String::as_str),
            Some("calc(el(card, 'width') + 20px)")
        );
        assert_eq!(
            style.raw_css_decls.get("left").map(String::as_str),
            Some("el('card', 'right', 40)")
        );
        assert!(style.transform.is_none());
        assert!(style.opacity.is_none());
    }

    #[test]
    fn indirect_custom_property_containing_time_var_survives_computed_pass() {
        let mut nodes = vec![
            serde_json::from_value::<Node>(serde_json::json!({
                "tag": "div",
                "style": {
                    "--dx": "calc(var(--j2v-time) * 100px)",
                    "transform": "translateX(var(--dx))"
                }
            }))
            .expect("node parses"),
        ];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(
            style.raw_css_decls.get("transform").map(String::as_str),
            Some("translateX(calc(var(--j2v-time) * 100px))")
        );
        assert!(style.transform.is_none());
    }
}
