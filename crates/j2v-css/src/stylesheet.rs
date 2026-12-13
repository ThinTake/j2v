//! Stylesheet compilation: `project.styles` → ordered rules.

use crate::declarations::{parse_declaration_block, strip_duplicate_list_item_display};
use crate::selector::{compile_selector_list_str, CompiledSelector};
use j2v_types::animation::{KeyframeStop, KeyframesRule};
use j2v_types::style::{RegisteredCustomProperty, Style, DEFAULT_TEXT_FONT_SIZE};
use lightningcss::media_query::{
    MediaCondition, MediaFeature, MediaFeatureComparison, MediaFeatureId, MediaFeatureName,
    MediaFeatureValue, MediaList, MediaType, Operator, Qualifier,
};
use lightningcss::printer::PrinterOptions;
use lightningcss::media_query::QueryFeature;
use lightningcss::rules::container::{
    ContainerCondition as LcContainerCondition, ContainerSizeFeatureId,
};
use lightningcss::rules::keyframes::{KeyframeSelector, KeyframesName};
use lightningcss::rules::layer::LayerName;
use lightningcss::rules::style::StyleRule;
use lightningcss::rules::supports::SupportsCondition;
use lightningcss::rules::CssRule;
use lightningcss::stylesheet::{ParserFlags, ParserOptions, StyleSheet as LightningStyleSheet};
use lightningcss::traits::ToCss;
use lightningcss::values::length::{Length, LengthValue};

#[derive(Debug, Clone)]
pub struct CssDiagnostic {
    pub sheet_index: usize,
    pub message: String,
    pub pointer: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompileContext {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub root_font_size: f32,
}

impl Default for CompileContext {
    fn default() -> Self {
        Self {
            viewport_width: 1920.0,
            viewport_height: 1080.0,
            root_font_size: DEFAULT_TEXT_FONT_SIZE,
        }
    }
}

impl CompileContext {
    pub fn from_meta(meta: &j2v_types::project::ProjectMeta) -> Self {
        Self {
            viewport_width: meta.width as f32,
            viewport_height: meta.height as f32,
            root_font_size: meta
                .root_font_size
                .unwrap_or(DEFAULT_TEXT_FONT_SIZE),
        }
    }

    /// Derives a context from a raw (untyped) `meta` JSON value, falling back
    /// per-field to [`CompileContext::default()`]. Used by validation paths
    /// that only have the raw project value, so `@media` evaluation matches
    /// the typed runtime path.
    pub fn from_meta_value(meta: Option<&serde_json::Value>) -> Self {
        let defaults = Self::default();
        let width = meta
            .and_then(|m| m.get("width"))
            .and_then(|v| v.as_f64())
            .map(|v| v as f32)
            .unwrap_or(defaults.viewport_width);
        let height = meta
            .and_then(|m| m.get("height"))
            .and_then(|v| v.as_f64())
            .map(|v| v as f32)
            .unwrap_or(defaults.viewport_height);
        let root_font_size = meta
            .and_then(|m| m.get("rootFontSize"))
            .and_then(|v| match v {
                serde_json::Value::Number(n) => n.as_f64().map(|f| f as f32),
                serde_json::Value::String(s) => {
                    let trimmed = s.trim().to_ascii_lowercase();
                    let number = trimmed.strip_suffix("px").map(str::trim).unwrap_or(&trimmed);
                    number.parse::<f32>().ok()
                }
                _ => None,
            })
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(defaults.root_font_size);
        Self {
            viewport_width: width,
            viewport_height: height,
            root_font_size,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledRule {
    pub selectors: Vec<CompiledSelector>,
    pub style: Style,
    pub important_style: Style,
    /// `None` = unlayered rule (highest normal layer priority).
    /// `Some(rank)` = index into the sheet's declared `@layer` order.
    pub layer_rank: Option<usize>,
    pub order: usize,
}

/// One owned `@container` size feature comparison (`actual <cmp> value`).
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerFeatureCheck {
    pub kind: ContainerFeatureKind,
    pub cmp: ContainerCmp,
    pub numeric: Option<f32>,
    /// Only for `orientation` (`"landscape"` / `"portrait"`).
    pub ident: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerFeatureKind {
    Width,
    Height,
    InlineSize,
    BlockSize,
    AspectRatio,
    Orientation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerCmp {
    Equal,
    GreaterThan,
    GreaterThanEqual,
    LessThan,
    LessThanEqual,
}

impl ContainerCmp {
    fn from_media(op: MediaFeatureComparison) -> Self {
        match op {
            MediaFeatureComparison::Equal => ContainerCmp::Equal,
            MediaFeatureComparison::GreaterThan => ContainerCmp::GreaterThan,
            MediaFeatureComparison::GreaterThanEqual => ContainerCmp::GreaterThanEqual,
            MediaFeatureComparison::LessThan => ContainerCmp::LessThan,
            MediaFeatureComparison::LessThanEqual => ContainerCmp::LessThanEqual,
        }
    }

    /// `a <op> b` is `b <reversed> a`.
    fn reversed(self) -> Self {
        match self {
            ContainerCmp::Equal => ContainerCmp::Equal,
            ContainerCmp::GreaterThan => ContainerCmp::LessThan,
            ContainerCmp::GreaterThanEqual => ContainerCmp::LessThanEqual,
            ContainerCmp::LessThan => ContainerCmp::GreaterThan,
            ContainerCmp::LessThanEqual => ContainerCmp::GreaterThanEqual,
        }
    }

    fn apply(self, lhs: f32, rhs: f32) -> bool {
        match self {
            ContainerCmp::Equal => (lhs - rhs).abs() < 0.0001,
            ContainerCmp::GreaterThan => lhs > rhs,
            ContainerCmp::GreaterThanEqual => lhs >= rhs,
            ContainerCmp::LessThan => lhs < rhs,
            ContainerCmp::LessThanEqual => lhs <= rhs,
        }
    }
}

/// Owned `@container` condition tree (lightningcss conditions borrow).
#[derive(Debug, Clone, PartialEq)]
pub enum ContainerConditionOwned {
    Feature(ContainerFeatureCheck),
    All(Vec<ContainerConditionOwned>),
    Any(Vec<ContainerConditionOwned>),
    Not(Box<ContainerConditionOwned>),
    /// Scroll-state/style/unknown/calc queries: never match (a `style(...)`
    /// query additionally emits a compile-time diagnostic).
    Unsupported,
}

/// Evaluates an owned container condition against definite ancestor
/// dimensions. Height-axis features require a `size` container (an
/// `inline-size` container's block size is indefinite).
pub fn container_condition_matches(
    cond: &ContainerConditionOwned,
    width: Option<f32>,
    height: Option<f32>,
    container_type: &str,
) -> bool {
    match cond {
        ContainerConditionOwned::Unsupported => false,
        ContainerConditionOwned::Not(inner) => {
            !container_condition_matches(inner, width, height, container_type)
        }
        ContainerConditionOwned::All(list) => list
            .iter()
            .all(|c| container_condition_matches(c, width, height, container_type)),
        ContainerConditionOwned::Any(list) => list
            .iter()
            .any(|c| container_condition_matches(c, width, height, container_type)),
        ContainerConditionOwned::Feature(check) => {
            let is_size = container_type.eq_ignore_ascii_case("size");
            match check.kind {
                ContainerFeatureKind::Orientation => {
                    let (Some(w), Some(h)) = (width, height) else {
                        return false;
                    };
                    let landscape = w >= h;
                    match check.ident.as_deref() {
                        Some("landscape") => landscape,
                        Some("portrait") => !landscape,
                        _ => false,
                    }
                }
                ContainerFeatureKind::AspectRatio => {
                    if !is_size {
                        return false;
                    }
                    let (Some(w), Some(h)) = (width, height) else {
                        return false;
                    };
                    let Some(expected) = check.numeric else { return false };
                    if h == 0.0 {
                        return false;
                    }
                    check.cmp.apply(w / h, expected)
                }
                kind => {
                    let actual = match kind {
                        ContainerFeatureKind::Width | ContainerFeatureKind::InlineSize => width,
                        ContainerFeatureKind::Height | ContainerFeatureKind::BlockSize => {
                            if is_size { height } else { None }
                        }
                        _ => None,
                    };
                    match (actual, check.numeric) {
                        (Some(a), Some(expected)) => check.cmp.apply(a, expected),
                        _ => false,
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledContainerRule {
    /// `container-name` to qualify, if the query named one.
    pub name: Option<String>,
    /// `None` = unconditional (matches any qualifying container ancestor).
    pub condition: Option<ContainerConditionOwned>,
    pub rules: Vec<CompiledRule>,
}

#[derive(Debug, Clone, Default)]
pub struct CompiledSheet {
    pub rules: Vec<CompiledRule>,
    pub keyframes: std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>,
    pub diagnostics: Vec<CssDiagnostic>,
    /// Custom properties declared on `:root`, seeded onto top-level nodes in
    /// the cascade so every scene tree inherits them.
    pub root_custom_properties: std::collections::BTreeMap<String, String>,
    /// `@property` registrations, keyed by custom property name.
    pub registered_properties: std::collections::BTreeMap<String, RegisteredCustomProperty>,
    /// `@container` rules, evaluated per-node in the cascade against the
    /// nearest qualifying ancestor container.
    pub container_rules: Vec<CompiledContainerRule>,
}

impl CompiledSheet {
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.keyframes.is_empty()
    }
}

/// Compiles raw stylesheet sources. Each entry may contain multiple rules.
/// Never panics; unparsable rules become diagnostics.
pub fn compile_stylesheets(styles: &[String]) -> CompiledSheet {
    compile_stylesheets_with_context(styles, &CompileContext::default())
}

pub fn compile_stylesheets_with_context(
    styles: &[String],
    ctx: &CompileContext,
) -> CompiledSheet {
    let mut compiler = Compiler {
        sheet: CompiledSheet::default(),
        order: 0,
        layer_names: Vec::new(),
        ctx,
    };
    for (idx, src) in styles.iter().enumerate() {
        // `lightningcss` drops a nameless `@keyframes` rule completely (parse
        // error recovery), so restore the specific diagnostic ourselves.
        for _ in 0..missing_keyframes_name_count(src) {
            compiler.diag(idx, "invalid @keyframes rule: missing animation name");
        }
        let cleaned = remove_stray_semicolons_after_blocks(src);
        let (cleaned, display_warnings) = strip_duplicate_list_item_display(&cleaned, false);
        for message in display_warnings {
            compiler.diag(idx, message);
        }
        let warnings = std::sync::Arc::new(std::sync::RwLock::new(Vec::new()));
        let opts = ParserOptions {
            filename: format!("styles[{idx}]"),
            error_recovery: true,
            warnings: Some(warnings.clone()),
            flags: ParserFlags::NESTING,
            ..Default::default()
        };
        match LightningStyleSheet::parse(&cleaned, opts) {
            Ok(ss) => compiler.walk_rules(&ss.rules.0, idx, None, None),
            Err(e) => compiler.diag(idx, format!("CSS parse error: {e}")),
        }
        if let Ok(w) = warnings.read() {
            for e in w.iter() {
                let message = e.to_string();
                compiler.diag(idx, message);
            }
        };
    }
    compiler.sheet
}

// shortcut: drops only `;` directly after a block's closing `}` (outside
// strings/comments/parens), which `lightningcss` otherwise folds into the
// next rule's selector and discards it (e.g. `@keyframes x {...}; .a {}`).
// Upgrade if exotic `}`-in-url cases ever appear.
fn remove_stray_semicolons_after_blocks(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut last_significant: Option<char> = None;
    let mut paren_depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut in_comment = false;
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if in_comment {
            out.push(ch);
            if ch == '*' && chars.get(i + 1) == Some(&'/') {
                out.push('/');
                i += 2;
                in_comment = false;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some(q) = quote {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
                last_significant = Some(q);
            }
            i += 1;
            continue;
        }
        if ch == '/' && chars.get(i + 1) == Some(&'*') {
            out.push(ch);
            out.push('*');
            i += 2;
            in_comment = true;
            continue;
        }
        if ch == '\'' || ch == '"' {
            quote = Some(ch);
            last_significant = Some(ch);
            out.push(ch);
            i += 1;
            continue;
        }
        if ch == ';' && paren_depth == 0 && last_significant == Some('}') {
            i += 1;
            continue;
        }
        match ch {
            '(' => paren_depth += 1,
            ')' => {
                if paren_depth > 0 {
                    paren_depth -= 1;
                }
            }
            _ => {}
        }
        out.push(ch);
        if !ch.is_whitespace() {
            last_significant = Some(ch);
        }
        i += 1;
    }
    out
}

// shortcut: naive `@keyframes` scan only restores a dropped diagnostic; a
// false positive inside a string/comment only adds a warning. Upgrade to
// warning-location mapping if that ever matters.
fn missing_keyframes_name_count(src: &str) -> usize {
    let lower = src.to_ascii_lowercase();
    let prefixes = [
        "@-webkit-keyframes",
        "@-moz-keyframes",
        "@-o-keyframes",
        "@-ms-keyframes",
        "@keyframes",
    ];
    let mut count = 0usize;
    for prefix in prefixes {
        let mut from = 0usize;
        while let Some(rel) = lower[from..].find(prefix) {
            let after_idx = from + rel + prefix.len();
            let after = &lower[after_idx..];
            let has_boundary = after.is_empty()
                || !after.starts_with(|c: char| {
                    c.is_ascii_alphanumeric() || c == '-' || c == '_'
                });
            if has_boundary {
                let rest = after.trim_start();
                if rest.is_empty() || rest.starts_with('{') || rest.starts_with(';') {
                    count += 1;
                }
            }
            from = after_idx;
        }
    }
    count
}

struct Compiler<'a> {
    sheet: CompiledSheet,
    order: usize,
    layer_names: Vec<String>,
    ctx: &'a CompileContext,
}

impl Compiler<'_> {
    fn diag(&mut self, sheet_index: usize, message: impl Into<String>) {
        self.sheet.diagnostics.push(CssDiagnostic {
            sheet_index,
            message: message.into(),
            pointer: format!("/styles/{sheet_index}"),
        });
    }

    fn diag_strings(&mut self, sheet_index: usize, warnings: Vec<String>) {
        for message in warnings {
            self.diag(sheet_index, message);
        }
    }

    fn register_layer(&mut self, name: String) -> usize {
        if let Some(pos) = self.layer_names.iter().position(|n| n == &name) {
            return pos;
        }
        self.layer_names.push(name);
        self.layer_names.len() - 1
    }

    fn qualify_layer_name(&self, dotted: &str, current_layer: Option<usize>) -> String {
        match current_layer.and_then(|rank| self.layer_names.get(rank)) {
            Some(parent) => format!("{parent}.{dotted}"),
            None => dotted.to_string(),
        }
    }

    fn walk_rules(
        &mut self,
        rules: &[CssRule<'_>],
        sheet_index: usize,
        parent_selector: Option<&str>,
        current_layer: Option<usize>,
    ) {
        for rule in rules {
            match rule {
                CssRule::Style(style) => {
                    self.handle_style_rule(style, sheet_index, parent_selector, current_layer)
                }
                CssRule::Nesting(nesting) => self.handle_style_rule(
                    &nesting.style,
                    sheet_index,
                    parent_selector,
                    current_layer,
                ),
                CssRule::NestedDeclarations(nd) => match parent_selector {
                    Some(parent) => {
                        self.emit_rule(sheet_index, parent, &nd.declarations, current_layer)
                    }
                    None => {
                        let parsed = parse_declaration_block(&nd.declarations);
                        self.diag_strings(sheet_index, parsed.warnings);
                    }
                },
                CssRule::Keyframes(kf) => self.handle_keyframes(kf, sheet_index),
                CssRule::Media(media) => {
                    if eval_media_list(&media.query, self.ctx) {
                        self.walk_rules(
                            &media.rules.0,
                            sheet_index,
                            parent_selector,
                            current_layer,
                        );
                    }
                }
                CssRule::Supports(sup) => {
                    if eval_supports_condition(&sup.condition) {
                        self.walk_rules(
                            &sup.rules.0,
                            sheet_index,
                            parent_selector,
                            current_layer,
                        );
                    }
                }
                CssRule::LayerStatement(ls) => {
                    for layer_name in &ls.names {
                        let dotted = dotted_layer_name(layer_name);
                        let resolved = self.qualify_layer_name(&dotted, current_layer);
                        self.register_layer(resolved);
                    }
                }
                CssRule::LayerBlock(lb) => {
                    let resolved = match &lb.name {
                        Some(name) => {
                            let dotted = dotted_layer_name(name);
                            self.qualify_layer_name(&dotted, current_layer)
                        }
                        None => format!("__anon_{}", self.order),
                    };
                    let rank = self.register_layer(resolved);
                    self.walk_rules(
                        &lb.rules.0,
                        sheet_index,
                        parent_selector,
                        Some(rank),
                    );
                }
                CssRule::Import(imp) => self.diag(
                    sheet_index,
                    format!(
                        "unsupported at-rule skipped: '@import url(\"{}\")'",
                        imp.url.as_ref()
                    ),
                ),
                CssRule::Unknown(u) => self.diag(
                    sheet_index,
                    format!("unsupported at-rule skipped: '@{}'", u.name.as_ref()),
                ),
                CssRule::Ignored => {}
                CssRule::FontFace(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@font-face'")
                }
                CssRule::FontPaletteValues(_) => self.diag(
                    sheet_index,
                    "unsupported at-rule skipped: '@font-palette-values'",
                ),
                CssRule::FontFeatureValues(_) => self.diag(
                    sheet_index,
                    "unsupported at-rule skipped: '@font-feature-values'",
                ),
                CssRule::Page(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@page'")
                }
                CssRule::CounterStyle(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@counter-style'")
                }
                CssRule::Namespace(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@namespace'")
                }
                CssRule::MozDocument(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@-moz-document'")
                }
                CssRule::Viewport(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@viewport'")
                }
                CssRule::CustomMedia(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@custom-media'")
                }
                CssRule::Property(prop) => {
                    let name: &str = prop.name.0.as_ref();
                    let syntax_raw = prop
                        .syntax
                        .to_css_string(PrinterOptions::default())
                        .unwrap_or_default();
                    let syntax = syntax_raw.trim().trim_matches('"').trim().to_string();
                    let initial_value = prop.initial_value.as_ref().and_then(|v| {
                        let s = v
                            .to_css_string(PrinterOptions::default())
                            .unwrap_or_default();
                        let s = s.trim().to_string();
                        if s.is_empty() { None } else { Some(s) }
                    });
                    let reg = RegisteredCustomProperty {
                        name: name.to_string(),
                        syntax,
                        inherits: prop.inherits,
                        initial_value,
                    };
                    if !name.starts_with("--") {
                        self.diag(
                            sheet_index,
                            format!("invalid @property rule skipped: '{name}' is not a custom property name"),
                        );
                    } else if reg.syntax != "*" && reg.initial_value.is_none() {
                        self.diag(
                            sheet_index,
                            format!("invalid @property rule skipped: '{name}' is missing initial-value"),
                        );
                    } else if reg
                        .initial_value
                        .as_deref()
                        .is_some_and(|v| !reg.is_valid_value(v))
                    {
                        self.diag(
                            sheet_index,
                            format!("invalid @property rule skipped: initial-value does not match syntax '{}'", reg.syntax),
                        );
                    } else {
                        self.sheet
                            .registered_properties
                            .insert(name.to_string(), reg);
                    }
                }
                CssRule::Container(cr) => {
                    if cr
                        .condition
                        .as_ref()
                        .is_some_and(container_condition_has_style_query)
                    {
                        self.diag(
                            sheet_index,
                            "unsupported @container style(...) query skipped",
                        );
                    } else {
                        let name = cr.name.as_ref().map(|n| {
                            let inner: &str = n.0.0.as_ref();
                            inner.to_string()
                        });
                        let condition = cr
                            .condition
                            .as_ref()
                            .map(|c| convert_container_condition(c, self.ctx));
                        let start = self.sheet.rules.len();
                        self.walk_rules(&cr.rules.0, sheet_index, parent_selector, current_layer);
                        // shortcut: @container nested directly inside another
                        // @container lands in sheet.container_rules as its own
                        // top-level entry (still ancestor-evaluated), not nested.
                        let rules: Vec<CompiledRule> = self.sheet.rules.drain(start..).collect();
                        if !rules.is_empty() {
                            self.sheet.container_rules.push(CompiledContainerRule {
                                name,
                                condition,
                                rules,
                            });
                        }
                    }
                }
                CssRule::Scope(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@scope'")
                }
                CssRule::StartingStyle(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@starting-style'")
                }
                CssRule::ViewTransition(_) => self.diag(
                    sheet_index,
                    "unsupported at-rule skipped: '@view-transition'",
                ),
                CssRule::PositionTry(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@position-try'")
                }
                CssRule::Custom(_) => {
                    self.diag(sheet_index, "unsupported at-rule skipped: '@custom'")
                }
            }
        }
    }

    fn handle_style_rule(
        &mut self,
        rule: &StyleRule<'_>,
        sheet_index: usize,
        parent_selector: Option<&str>,
        current_layer: Option<usize>,
    ) {
        let selector_text = rule
            .selectors
            .to_css_string(PrinterOptions::default())
            .unwrap_or_default();
        let resolved = resolve_selectors(parent_selector, &selector_text);
        self.emit_rule(sheet_index, &resolved, &rule.declarations, current_layer);
        self.walk_rules(
            &rule.rules.0,
            sheet_index,
            Some(&resolved),
            current_layer,
        );
    }

    fn emit_rule(
        &mut self,
        sheet_index: usize,
        selectors_raw: &str,
        declarations: &lightningcss::declaration::DeclarationBlock<'_>,
        current_layer: Option<usize>,
    ) {
        let (selectors, warnings) = compile_selector_list_str(selectors_raw);
        self.diag_strings(sheet_index, warnings);
        if selectors.is_empty() {
            return;
        }
        let parsed = parse_declaration_block(declarations);
        self.diag_strings(sheet_index, parsed.warnings);
        if selectors
            .iter()
            .any(|s| s.pseudo.is_none() && s.raw.trim() == ":root")
        {
            for (k, v) in parsed.normal.custom_properties.iter().chain(parsed.important.custom_properties.iter()) {
                self.sheet.root_custom_properties.insert(k.clone(), v.clone());
            }
        }
        if parsed.normal.is_empty() && parsed.important.is_empty() {
            return;
        }
        self.sheet.rules.push(CompiledRule {
            selectors,
            style: parsed.normal,
            important_style: parsed.important,
            layer_rank: current_layer,
            order: self.order,
        });
        self.order += 1;
    }

    fn handle_keyframes(
        &mut self,
        kf: &lightningcss::rules::keyframes::KeyframesRule<'_>,
        sheet_index: usize,
    ) {
        let name = match &kf.name {
            KeyframesName::Ident(id) => id.0.as_ref().to_string(),
            KeyframesName::Custom(s) => s.as_ref().to_string(),
        };
        if name.is_empty() {
            self.diag(
                sheet_index,
                "invalid @keyframes rule: missing animation name",
            );
            return;
        }
        let mut stops = Vec::new();
        for frame in &kf.keyframes {
            let parsed = parse_declaration_block(&frame.declarations);
            self.diag_strings(sheet_index, parsed.warnings);
            // Keyframe blocks ignore `!important`; only normal declarations apply.
            let stop_style = parsed.normal;
            let easing = stop_style.animation_timing_function.clone();
            for sel in &frame.selectors {
                let offset = match sel {
                    KeyframeSelector::From => Some(0.0),
                    KeyframeSelector::To => Some(1.0),
                    KeyframeSelector::Percentage(p) => Some(p.0.clamp(0.0, 1.0)),
                    KeyframeSelector::TimelineRangePercentage(_) => {
                        self.diag(
                            sheet_index,
                            format!(
                                "unsupported keyframe selector in @keyframes '{name}' (skipped)"
                            ),
                        );
                        None
                    }
                };
                if let Some(offset) = offset {
                    stops.push(KeyframeStop {
                        offset,
                        style: stop_style.clone(),
                        easing: easing.clone(),
                    });
                }
            }
        }
        if stops.is_empty() {
            self.diag(
                sheet_index,
                format!("@keyframes rule '{name}' has no valid stops"),
            );
        } else {
            self.sheet
                .keyframes
                .insert(name.clone(), KeyframesRule::new(name, stops));
        }
    }
}

fn dotted_layer_name(name: &LayerName<'_>) -> String {
    name.0
        .iter()
        .map(|part| part.to_string())
        .collect::<Vec<_>>()
        .join(".")
}

fn resolve_selectors(parent: Option<&str>, child: &str) -> String {
    let Some(parent) = parent else {
        return child.trim().to_string();
    };
    let parents = split_selector_list(parent);
    let children = split_selector_list(child);
    let mut out = Vec::new();
    for child_sel in &children {
        for parent_sel in &parents {
            if child_sel.contains('&') {
                out.push(child_sel.replace('&', parent_sel));
            } else {
                out.push(format!("{parent_sel} {child_sel}"));
            }
        }
    }
    out.join(", ")
}

fn split_selector_list(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut paren_depth = 0i32;
    let mut bracket_depth = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for ch in s.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            cur.push(ch);
            escaped = true;
            continue;
        }
        if ch == '\'' && !in_double {
            in_single = !in_single;
            cur.push(ch);
            continue;
        }
        if ch == '"' && !in_single {
            in_double = !in_double;
            cur.push(ch);
            continue;
        }
        if !in_single && !in_double {
            match ch {
                '(' => paren_depth += 1,
                ')' => {
                    if paren_depth > 0 {
                        paren_depth -= 1;
                    }
                }
                '[' => bracket_depth += 1,
                ']' => {
                    if bracket_depth > 0 {
                        bracket_depth -= 1;
                    }
                }
                ',' if paren_depth == 0 && bracket_depth == 0 => {
                    let part = cur.trim().to_string();
                    if !part.is_empty() {
                        out.push(part);
                    }
                    cur.clear();
                    continue;
                }
                _ => {}
            }
        }
        cur.push(ch);
    }
    let part = cur.trim().to_string();
    if !part.is_empty() {
        out.push(part);
    }
    out
}

fn container_condition_has_style_query(cond: &LcContainerCondition<'_>) -> bool {
    match cond {
        LcContainerCondition::Style(_) => true,
        LcContainerCondition::Not(inner) => container_condition_has_style_query(inner),
        LcContainerCondition::Operation { conditions, .. } => {
            conditions.iter().any(container_condition_has_style_query)
        }
        _ => false,
    }
}

fn container_feature_kind(id: &ContainerSizeFeatureId) -> ContainerFeatureKind {
    match id {
        ContainerSizeFeatureId::Width => ContainerFeatureKind::Width,
        ContainerSizeFeatureId::Height => ContainerFeatureKind::Height,
        ContainerSizeFeatureId::InlineSize => ContainerFeatureKind::InlineSize,
        ContainerSizeFeatureId::BlockSize => ContainerFeatureKind::BlockSize,
        ContainerSizeFeatureId::AspectRatio => ContainerFeatureKind::AspectRatio,
        ContainerSizeFeatureId::Orientation => ContainerFeatureKind::Orientation,
    }
}

fn container_feature_value(
    kind: ContainerFeatureKind,
    value: &MediaFeatureValue<'_>,
    ctx: &CompileContext,
) -> (Option<f32>, Option<String>) {
    match kind {
        ContainerFeatureKind::Orientation => match value {
            MediaFeatureValue::Ident(ident) => {
                (None, Some(ident.0.as_ref().to_ascii_lowercase()))
            }
            _ => (None, None),
        },
        ContainerFeatureKind::AspectRatio => match value {
            MediaFeatureValue::Ratio(ratio) => {
                if ratio.1 == 0.0 { (None, None) } else { (Some(ratio.0 / ratio.1), None) }
            }
            MediaFeatureValue::Number(n) => (Some(*n), None),
            _ => (None, None),
        },
        _ => match value {
            MediaFeatureValue::Length(Length::Value(len)) => (length_value_to_px(len, ctx), None),
            MediaFeatureValue::Length(Length::Calc(_)) => (None, None),
            MediaFeatureValue::Number(n) => (Some(*n), None),
            MediaFeatureValue::Integer(n) => (Some(*n as f32), None),
            _ => (None, None),
        },
    }
}

fn convert_container_feature(
    feat: &QueryFeature<'_, ContainerSizeFeatureId>,
    ctx: &CompileContext,
) -> ContainerConditionOwned {
    type Name<'a> = MediaFeatureName<'a, ContainerSizeFeatureId>;
    let kind_of = |name: &Name<'_>| -> Option<ContainerFeatureKind> {
        match name {
            MediaFeatureName::Standard(id) => Some(container_feature_kind(id)),
            _ => None,
        }
    };
    let check = |kind: ContainerFeatureKind,
                 cmp: ContainerCmp,
                 value: &MediaFeatureValue<'_>|
     -> ContainerConditionOwned {
        let (numeric, ident) = container_feature_value(kind, value, ctx);
        ContainerConditionOwned::Feature(ContainerFeatureCheck {
            kind,
            cmp,
            numeric,
            ident,
        })
    };
    match feat {
        QueryFeature::Plain { name, value } => match kind_of(name) {
            Some(kind) => check(kind, ContainerCmp::Equal, value),
            None => ContainerConditionOwned::Unsupported,
        },
        QueryFeature::Boolean { name } => match kind_of(name) {
            Some(kind) => ContainerConditionOwned::Feature(ContainerFeatureCheck {
                kind,
                cmp: ContainerCmp::GreaterThan,
                numeric: Some(0.0),
                ident: None,
            }),
            None => ContainerConditionOwned::Unsupported,
        },
        QueryFeature::Range {
            name,
            operator,
            value,
        } => match kind_of(name) {
            Some(kind) => check(kind, ContainerCmp::from_media(*operator), value),
            None => ContainerConditionOwned::Unsupported,
        },
        QueryFeature::Interval {
            name,
            start,
            start_operator,
            end,
            end_operator,
        } => match kind_of(name) {
            Some(kind) => ContainerConditionOwned::All(vec![
                // `start <start_op> feature`: expressed actual-first via the
                // reversed comparison.
                check(
                    kind,
                    ContainerCmp::from_media(*start_operator).reversed(),
                    start,
                ),
                check(kind, ContainerCmp::from_media(*end_operator), end),
            ]),
            None => ContainerConditionOwned::Unsupported,
        },
    }
}

fn convert_container_condition(
    cond: &LcContainerCondition<'_>,
    ctx: &CompileContext,
) -> ContainerConditionOwned {
    match cond {
        LcContainerCondition::Feature(feat) => convert_container_feature(feat, ctx),
        LcContainerCondition::Not(inner) => {
            ContainerConditionOwned::Not(Box::new(convert_container_condition(inner, ctx)))
        }
        LcContainerCondition::Operation {
            operator,
            conditions,
        } => {
            let converted: Vec<ContainerConditionOwned> = conditions
                .iter()
                .map(|c| convert_container_condition(c, ctx))
                .collect();
            match operator {
                Operator::And => ContainerConditionOwned::All(converted),
                Operator::Or => ContainerConditionOwned::Any(converted),
            }
        }
        LcContainerCondition::Style(_)
        | LcContainerCondition::ScrollState(_)
        | LcContainerCondition::Unknown(_) => ContainerConditionOwned::Unsupported,
    }
}

fn eval_media_list(list: &MediaList<'_>, ctx: &CompileContext) -> bool {
    if list.media_queries.is_empty() {
        return true;
    }
    list.media_queries
        .iter()
        .any(|query| eval_media_query(query, ctx))
}

fn eval_media_query(
    query: &lightningcss::media_query::MediaQuery<'_>,
    ctx: &CompileContext,
) -> bool {
    let type_ok = matches!(
        query.media_type,
        MediaType::All | MediaType::Screen
    );
    let cond_ok = match &query.condition {
        Some(cond) => eval_media_condition(cond, ctx),
        None => true,
    };
    let matched = type_ok && cond_ok;
    if matches!(query.qualifier, Some(Qualifier::Not)) {
        !matched
    } else {
        matched
    }
}

fn eval_media_condition(cond: &MediaCondition<'_>, ctx: &CompileContext) -> bool {
    match cond {
        MediaCondition::Not(inner) => !eval_media_condition(inner, ctx),
        MediaCondition::Operation {
            operator,
            conditions,
        } => match operator {
            Operator::And => conditions.iter().all(|c| eval_media_condition(c, ctx)),
            Operator::Or => conditions.iter().any(|c| eval_media_condition(c, ctx)),
        },
        MediaCondition::Feature(feat) => eval_media_feature(feat, ctx),
        MediaCondition::Unknown(_) => false,
    }
}

fn standard_feature_id(
    name: &MediaFeatureName<'_, MediaFeatureId>,
) -> Option<MediaFeatureId> {
    match name {
        MediaFeatureName::Standard(id) => Some(id.clone()),
        _ => None,
    }
}

fn media_actual_value(id: MediaFeatureId, ctx: &CompileContext) -> Option<f32> {
    match id {
        MediaFeatureId::Width => Some(ctx.viewport_width),
        MediaFeatureId::Height => Some(ctx.viewport_height),
        MediaFeatureId::AspectRatio => Some(
            ctx.viewport_width / ctx.viewport_height.max(1.0),
        ),
        _ => None,
    }
}

fn media_expected_value(
    value: &MediaFeatureValue<'_>,
    id: MediaFeatureId,
    ctx: &CompileContext,
) -> Option<f32> {
    match id {
        MediaFeatureId::Width | MediaFeatureId::Height => match value {
            MediaFeatureValue::Length(Length::Value(len)) => {
                length_value_to_px(len, ctx)
            }
            MediaFeatureValue::Length(Length::Calc(_)) => None,
            MediaFeatureValue::Number(n) => Some(*n),
            MediaFeatureValue::Integer(n) => Some(*n as f32),
            _ => None,
        },
        MediaFeatureId::AspectRatio => match value {
            MediaFeatureValue::Ratio(ratio) => {
                if ratio.1 == 0.0 {
                    None
                } else {
                    Some(ratio.0 / ratio.1)
                }
            }
            MediaFeatureValue::Number(n) => Some(*n),
            _ => None,
        },
        _ => None,
    }
}

fn length_value_to_px(value: &LengthValue, ctx: &CompileContext) -> Option<f32> {
    if let Some(px) = value.to_px() {
        return Some(px);
    }
    let vmin = ctx.viewport_width.min(ctx.viewport_height);
    let vmax = ctx.viewport_width.max(ctx.viewport_height);
    let px = match value {
        LengthValue::Em(v) | LengthValue::Rem(v) => v * ctx.root_font_size,
        LengthValue::Vw(v)
        | LengthValue::Lvw(v)
        | LengthValue::Svw(v)
        | LengthValue::Dvw(v)
        | LengthValue::Vi(v)
        | LengthValue::Lvi(v)
        | LengthValue::Svi(v)
        | LengthValue::Dvi(v) => v / 100.0 * ctx.viewport_width,
        LengthValue::Vh(v)
        | LengthValue::Lvh(v)
        | LengthValue::Svh(v)
        | LengthValue::Dvh(v)
        | LengthValue::Vb(v)
        | LengthValue::Lvb(v)
        | LengthValue::Svb(v)
        | LengthValue::Dvb(v) => v / 100.0 * ctx.viewport_height,
        LengthValue::Vmin(v)
        | LengthValue::Lvmin(v)
        | LengthValue::Svmin(v)
        | LengthValue::Dvmin(v) => v / 100.0 * vmin,
        LengthValue::Vmax(v)
        | LengthValue::Lvmax(v)
        | LengthValue::Svmax(v)
        | LengthValue::Dvmax(v) => v / 100.0 * vmax,
        _ => return None,
    };
    Some(px)
}

fn compare_values(
    lhs: f32,
    operator: MediaFeatureComparison,
    rhs: f32,
) -> bool {
    match operator {
        MediaFeatureComparison::Equal => (lhs - rhs).abs() < 0.0001,
        MediaFeatureComparison::GreaterThan => lhs > rhs,
        MediaFeatureComparison::GreaterThanEqual => lhs >= rhs,
        MediaFeatureComparison::LessThan => lhs < rhs,
        MediaFeatureComparison::LessThanEqual => lhs <= rhs,
    }
}

fn eval_orientation(value: &MediaFeatureValue<'_>, ctx: &CompileContext) -> bool {
    let MediaFeatureValue::Ident(ident) = value else {
        return false;
    };
    let landscape = ctx.viewport_width >= ctx.viewport_height;
    match ident.0.as_ref().to_ascii_lowercase().as_str() {
        "landscape" => landscape,
        "portrait" => !landscape,
        _ => false,
    }
}

fn eval_media_feature(feat: &MediaFeature<'_>, ctx: &CompileContext) -> bool {
    match feat {
        MediaFeature::Plain { name, value } => {
            let Some(id) = standard_feature_id(name) else {
                return false;
            };
            if id == MediaFeatureId::Orientation {
                return eval_orientation(value, ctx);
            }
            let (Some(actual), Some(expected)) = (
                media_actual_value(id, ctx),
                media_expected_value(value, id, ctx),
            ) else {
                return false;
            };
            compare_values(actual, MediaFeatureComparison::Equal, expected)
        }
        MediaFeature::Boolean { name } => {
            let Some(id) = standard_feature_id(name) else {
                return false;
            };
            match media_actual_value(id, ctx) {
                Some(actual) => actual != 0.0,
                None => false,
            }
        }
        MediaFeature::Range {
            name,
            operator,
            value,
        } => {
            let Some(id) = standard_feature_id(name) else {
                return false;
            };
            let (Some(actual), Some(expected)) = (
                media_actual_value(id, ctx),
                media_expected_value(value, id, ctx),
            ) else {
                return false;
            };
            compare_values(actual, *operator, expected)
        }
        MediaFeature::Interval {
            name,
            start,
            start_operator,
            end,
            end_operator,
        } => {
            let Some(id) = standard_feature_id(name) else {
                return false;
            };
            let (Some(actual), Some(start_value), Some(end_value)) = (
                media_actual_value(id, ctx),
                media_expected_value(start, id, ctx),
                media_expected_value(end, id, ctx),
            ) else {
                return false;
            };
            compare_values(start_value, *start_operator, actual)
                && compare_values(actual, *end_operator, end_value)
        }
    }
}

fn eval_supports_condition(cond: &SupportsCondition<'_>) -> bool {
    match cond {
        SupportsCondition::Not(inner) => !eval_supports_condition(inner),
        SupportsCondition::And(list) => list.iter().all(eval_supports_condition),
        SupportsCondition::Or(list) => list.iter().any(eval_supports_condition),
        SupportsCondition::Declaration {
            property_id,
            value,
        } => {
            let name = property_id.name();
            if name.starts_with("--") {
                return true;
            }
            let mut scratch = Style::default();
            j2v_types::apply_declaration_checked(&mut scratch, name, value.as_ref())
        }
        SupportsCondition::Selector(_) | SupportsCondition::Unknown(_) => false,
    }
}

pub const BUILTIN_ANIMATION_CSS: &str = r#"
@keyframes spin {
  0% { transform: rotate(0deg); }
  100% { transform: rotate(360deg); }
}

@keyframes ping {
  0% { transform: scale(1); opacity: 1; }
  75%, 100% { transform: scale(2); opacity: 0; }
}

@keyframes pulse {
  0%, 100% { transform: scale(1); opacity: 1; }
  50% { transform: scale(1.05); opacity: 0.7; }
}

@keyframes bounce {
  0%, 100% {
    transform: translateY(0%);
    animation-timing-function: cubic-bezier(0.8, 0, 1, 1);
  }
  50% {
    transform: translateY(-25%);
    animation-timing-function: cubic-bezier(0, 0, 0.2, 1);
  }
}

@keyframes float {
  0%, 100% { transform: translateY(0px); }
  50% { transform: translateY(-16px); }
}

@keyframes wiggle {
  0%, 100% { transform: rotate(-3deg); }
  50% { transform: rotate(3deg); }
}

@keyframes shake {
  0%, 100% { transform: translateX(0); }
  20%, 60% { transform: translateX(-10px); }
  40%, 80% { transform: translateX(10px); }
}

@keyframes glow-pulse {
  0%, 100% { box-shadow: 0 0 10px rgba(56, 189, 248, 0.3); }
  50% { box-shadow: 0 0 30px rgba(56, 189, 248, 0.9); }
}

@keyframes shimmer {
  0% { opacity: 0.4; }
  50% { opacity: 1; }
  100% { opacity: 0.4; }
}

@keyframes fadeIn {
  0% { opacity: 0; }
  100% { opacity: 1; }
}

@keyframes fadeOut {
  0% { opacity: 1; }
  100% { opacity: 0; }
}

@keyframes popIn {
  0% { opacity: 0; transform: scale(0.6); }
  100% { opacity: 1; transform: scale(1); }
}

.animate-spin {
  animation: spin 1s linear infinite;
}
.animate-ping {
  animation: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite;
}
.animate-pulse {
  animation: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite;
}
.animate-bounce {
  animation: bounce 1s ease-in-out infinite;
}
.animate-float {
  animation: float 3s ease-in-out infinite;
}
.animate-wiggle {
  animation: wiggle 1s ease-in-out infinite;
}
.animate-shake {
  animation: shake 0.8s ease-in-out infinite;
}
.animate-glow {
  animation: glow-pulse 2s ease-in-out infinite;
}
.animate-shimmer {
  animation: shimmer 2s linear infinite;
}
.animate-fade-in {
  animation: fadeIn 0.6s ease-out forwards;
}
.animate-fade-out {
  animation: fadeOut 0.6s ease-in forwards;
}
.animate-pop-in {
  animation: popIn 0.5s ease-out forwards;
}
"#;

static BUILTIN_ANIMATION_SHEET: std::sync::OnceLock<CompiledSheet> = std::sync::OnceLock::new();

/// Returns the compiled standard CSS animation library and utility classes.
pub fn get_builtin_animation_sheet() -> &'static CompiledSheet {
    BUILTIN_ANIMATION_SHEET.get_or_init(|| {
        compile_stylesheets(&[BUILTIN_ANIMATION_CSS.to_string()])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::node::Node;
    use j2v_types::values::Color;

    fn has_raw(sheet: &CompiledSheet, raw: &str) -> bool {
        sheet
            .rules
            .iter()
            .any(|r| r.selectors.iter().any(|s| s.raw == raw))
    }

    fn styled_node(class: &str, style: Option<Style>) -> Node {
        let mut attrs = std::collections::HashMap::new();
        attrs.insert(
            "class".to_string(),
            serde_json::Value::String(class.to_string()),
        );
        Node {
            tag: "div".to_string(),
            attrs,
            style,
            ..Default::default()
        }
    }

    fn applied_color(css: &str, style: Option<Style>) -> Option<Color> {
        let sheet = compile_stylesheets(&[css.to_string()]);
        let mut nodes = vec![styled_node("card", style)];
        crate::cascade::apply_sheets_to_nodes(&mut nodes, &sheet);
        nodes[0].style.as_ref().and_then(|s| s.color)
    }

    fn assert_color(color: Option<Color>, r: f32, g: f32, b: f32) {
        let color = color.expect("color should be applied");
        assert!(
            (color.r - r).abs() < 0.01 && (color.g - g).abs() < 0.01 && (color.b - b).abs() < 0.01,
            "expected rgb({r}, {g}, {b}), got {color:?}"
        );
    }

    #[test]
    fn parses_keyframes_rule() {
        let css = r#"
            @keyframes pulse {
                0% { transform: scale(1); opacity: 1; }
                50% { transform: scale(1.1); opacity: 0.8; }
                100% { transform: scale(1); opacity: 1; }
            }
            .card { color: red; }
        "#;
        let sheet = compile_stylesheets(&[css.to_string()]);
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(sheet.keyframes.len(), 1);
        let pulse = sheet.keyframes.get("pulse").expect("pulse keyframes should exist");
        assert_eq!(pulse.stops.len(), 3);
        assert_eq!(pulse.stops[0].offset, 0.0);
        assert_eq!(pulse.stops[1].offset, 0.5);
        assert_eq!(pulse.stops[2].offset, 1.0);
        assert_eq!(pulse.stops[1].style.opacity, Some(0.8));
    }

    #[test]
    fn comments_do_not_kill_following_rules() {
        let sheet = compile_stylesheets(&[
            "/* palette: café — brand colors */\n.card { color: #ff0000; }".to_string(),
        ]);
        assert!(sheet.diagnostics.is_empty(), "{:?}", sheet.diagnostics);
        assert_eq!(sheet.rules.len(), 1);
    }

    #[test]
    fn non_ascii_content_never_panics() {
        // Previously split_rules mixed char indices with byte slicing and
        // panicked on non-ASCII input.
        let sheet = compile_stylesheets(&[".title { content: \"→\"; padding: 21px; }".to_string()]);
        assert_eq!(sheet.rules.len(), 1);
        let sheet = compile_stylesheets(&["a{color:red}→".to_string()]);
        let _ = sheet;
    }

    #[test]
    fn at_rules_are_skipped_with_diagnostic() {
        let sheet = compile_stylesheets(&[
            "@import url(\"a.css\"); .ok { color: #00ff00; }".to_string(),
        ]);
        assert_eq!(sheet.rules.len(), 1);
        assert!(sheet.diagnostics.iter().any(|d| d.message.contains("@import")));
    }

    #[test]
    fn comment_inside_string_is_preserved() {
        let sheet = compile_stylesheets(&[
            ".a { font-family: \"/* not a comment */\"; color: #fff; }".to_string(),
        ]);
        assert_eq!(sheet.rules.len(), 1);
    }

    #[test]
    fn builtin_utility_classes_are_documented() {
        let agent_docs = include_str!("../../../docs/agent/css-styles.md");
        let reference_docs = include_str!("../../../docs/reference/css-styles.md");
        for class in [
            "animate-spin",
            "animate-ping",
            "animate-pulse",
            "animate-bounce",
            "animate-float",
            "animate-wiggle",
            "animate-shake",
            "animate-glow",
            "animate-shimmer",
            "animate-fade-in",
            "animate-fade-out",
            "animate-pop-in",
        ] {
            let needle = format!(".{class}");
            assert!(
                agent_docs.contains(&needle),
                "agent css-styles docs are missing {needle}"
            );
            assert!(
                reference_docs.contains(&needle),
                "reference css-styles docs are missing {needle}"
            );
        }
    }

    #[test]
    fn keyframes_followed_by_semicolon_keeps_next_rule() {
        let sheet = compile_stylesheets(&[r#"
            @keyframes spin {
                0% { transform: rotate(0deg); }
                100% { transform: rotate(360deg); }
            };
            .card { color: red; }
        "#
        .to_string()]);
        assert!(sheet.keyframes.contains_key("spin"));
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(sheet.rules[0].selectors[0].raw, ".card");
    }

    #[test]
    fn keyframes_prefix_requires_token_boundary() {
        let sheet = compile_stylesheets(&[r#"
            @keyframesfoo {
                0% { transform: rotate(0deg); }
                100% { transform: rotate(360deg); }
            }
        "#
        .to_string()]);
        assert!(sheet.keyframes.is_empty());
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("unsupported at-rule")));
    }

    #[test]
    fn keyframes_without_name_reports_diagnostic() {
        let sheet = compile_stylesheets(&[r#"
            @keyframes {
                0% { opacity: 0; }
                100% { opacity: 1; }
            }
        "#
        .to_string()]);
        assert!(sheet.keyframes.is_empty());
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("missing animation name")));
    }

    #[test]
    fn keyframes_with_escaped_quotes_are_scanned_correctly() {
        let sheet = compile_stylesheets(&[r#"
            @keyframes quoted {
                0% { content: "\"}\""; }
                100% { opacity: 1; }
            }
        "#
        .to_string()]);
        let rule = sheet
            .keyframes
            .get("quoted")
            .expect("escaped quote should not terminate the block");
        assert_eq!(rule.stops.len(), 2);
        assert_eq!(rule.stops[1].offset, 1.0);
    }

    #[test]
    fn keyframes_without_stops_reports_diagnostic() {
        let sheet = compile_stylesheets(&[r#"
            @keyframes empty { }
        "#
        .to_string()]);
        assert!(sheet.keyframes.is_empty());
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("has no valid stops")));
    }

    #[test]
    fn test_builtin_animation_sheet_contains_keyframes_and_utilities() {
        let sheet = get_builtin_animation_sheet();
        assert!(sheet.keyframes.contains_key("spin"));
        assert!(sheet.keyframes.contains_key("ping"));
        assert!(sheet.keyframes.contains_key("pulse"));
        assert!(sheet.keyframes.contains_key("bounce"));
        assert!(sheet.keyframes.contains_key("float"));
        assert!(sheet.keyframes.contains_key("wiggle"));
        assert!(sheet.keyframes.contains_key("shake"));
        assert!(sheet.keyframes.contains_key("glow-pulse"));
        assert!(sheet.keyframes.contains_key("shimmer"));
        assert!(sheet.keyframes.contains_key("fadeIn"));
        assert!(sheet.keyframes.contains_key("fadeOut"));
        assert!(sheet.keyframes.contains_key("popIn"));

        assert!(sheet.rules.iter().any(|r| r.selectors.iter().any(|s| s.raw == ".animate-spin")));
        assert!(sheet.rules.iter().any(|r| r.selectors.iter().any(|s| s.raw == ".animate-bounce")));
    }

    #[test]
    fn media_query_matches_viewport_width_and_orientation() {
        let css = r#"
            @media (min-width: 1200px) { .wide { color: #ff0000; } }
            @media (orientation: landscape) { .land { color: #00ff00; } }
            @media (orientation: portrait) { .port { color: #0000ff; } }
            @media (max-width: 800px) { .narrow { color: #ffffff; } }
        "#
        .to_string();

        let landscape = CompileContext {
            viewport_width: 1920.0,
            viewport_height: 1080.0,
            root_font_size: 16.0,
        };
        let sheet = compile_stylesheets_with_context(&[css.clone()], &landscape);
        assert!(has_raw(&sheet, ".wide"), "{:?}", sheet.rules);
        assert!(has_raw(&sheet, ".land"));
        assert!(!has_raw(&sheet, ".port"));
        assert!(!has_raw(&sheet, ".narrow"));

        let portrait = CompileContext {
            viewport_width: 1080.0,
            viewport_height: 1920.0,
            root_font_size: 16.0,
        };
        let sheet = compile_stylesheets_with_context(&[css], &portrait);
        assert!(!has_raw(&sheet, ".wide"));
        assert!(!has_raw(&sheet, ".land"));
        assert!(has_raw(&sheet, ".port"));
        assert!(!has_raw(&sheet, ".narrow"));
    }

    #[test]
    fn media_query_range_syntax_min_max() {
        let css = r#"
            @media (width >= 1200px) { .wide { color: #ff0000; } }
            @media (max-height: 800px) { .short { color: #00ff00; } }
            @media (height >= 1200px) { .tall { color: #0000ff; } }
        "#
        .to_string();
        let ctx = CompileContext {
            viewport_width: 1920.0,
            viewport_height: 1080.0,
            root_font_size: 16.0,
        };
        let sheet = compile_stylesheets_with_context(&[css], &ctx);
        assert!(has_raw(&sheet, ".wide"), "{:?}", sheet.rules);
        assert!(!has_raw(&sheet, ".short"));
        assert!(!has_raw(&sheet, ".tall"));
    }

    #[test]
    fn supports_rule_evaluates_known_and_unknown_properties() {
        let css = r#"
            @supports (display: flex) { .known { color: #ff0000; } }
            @supports (unknown-property: 1) { .unknown { color: #00ff00; } }
            @supports (--custom: 1) { .custom { color: #0000ff; } }
            @supports not (unknown-property: 1) { .not-unknown { color: #ffffff; } }
        "#
        .to_string();
        let sheet = compile_stylesheets(&[css]);
        assert!(has_raw(&sheet, ".known"), "{:?}", sheet.rules);
        assert!(!has_raw(&sheet, ".unknown"));
        assert!(has_raw(&sheet, ".custom"));
        assert!(has_raw(&sheet, ".not-unknown"));
    }

    #[test]
    fn css_nesting_with_ampersand_and_implicit_descendant() {
        let css = r#"
            .card {
                .title { color: #00ff00; }
                &.active { color: #0000ff; }
                & > .body { color: #ffffff; }
                background-color: #111111;
            }
        "#
        .to_string();
        let sheet = compile_stylesheets(&[css]);
        assert!(has_raw(&sheet, ".card .title"), "{:?}", sheet.rules);
        assert!(has_raw(&sheet, ".card.active"));
        assert!(sheet.rules.iter().any(|r| {
            r.selectors.iter().any(|s| {
                s.raw.contains(".card") && s.raw.contains(".body") && s.raw.contains('>')
            })
        }));
        // Declarations after nested rules arrive as NestedDeclarations.
        assert!(sheet.rules.iter().any(|r| {
            r.selectors.iter().any(|s| s.raw == ".card") && r.style.background_color.is_some()
        }));
    }

    #[test]
    fn layer_ordering_and_unlayered_precedence() {
        // `@layer base, theme;` in the first sheet orders the layers in the
        // second: the later-declared `theme` layer wins normally even though
        // its block appears before the `base` block in source order.
        let sheet = compile_stylesheets(&[
            "@layer base, theme;".to_string(),
            "@layer theme { .card { color: #0000ff; } } @layer base { .card { color: #ff0000; } }"
                .to_string(),
        ]);
        let mut nodes = vec![styled_node("card", None)];
        crate::cascade::apply_sheets_to_nodes(&mut nodes, &sheet);
        assert_color(nodes[0].style.as_ref().and_then(|s| s.color), 0.0, 0.0, 1.0);

        // Unlayered normal rules beat layered ones.
        assert_color(
            applied_color(
                "@layer theme { .card { color: #0000ff; } } .card { color: #00ff00; }",
                None,
            ),
            0.0,
            1.0,
            0.0,
        );
    }

    #[test]
    fn important_overrides_inline_and_reverses_layer_order() {
        let inline_blue = Some(Style {
            color: Some(Color::new(0.0, 0.0, 1.0, 1.0)),
            ..Default::default()
        });
        assert_color(
            applied_color(".card { color: #ff0000 !important; }", inline_blue.clone()),
            1.0,
            0.0,
            0.0,
        );

        // Cascade 5: for `!important`, the earlier-declared layer (`base`)
        // beats the later one (`theme`) — the reverse of normal precedence.
        assert_color(
            applied_color(
                "@layer base, theme; \
                 @layer theme { .card { color: #0000ff !important; } } \
                 @layer base { .card { color: #ff0000 !important; } }",
                None,
            ),
            1.0,
            0.0,
            0.0,
        );

        // Layered `!important` also beats unlayered `!important`.
        assert_color(
            applied_color(
                "@layer base { .card { color: #0000ff !important; } } \
                 .card { color: #00ff00 !important; }",
                None,
            ),
            0.0,
            0.0,
            1.0,
        );
        let _ = inline_blue;
    }

    #[test]
    fn apply_project_stylesheets_is_idempotent_with_important() {
        use j2v_types::project::{Project, ProjectMeta};
        use j2v_types::scene::Scene;

        let node = styled_node(
            "card",
            Some(Style {
                color: Some(Color::new(0.0, 0.0, 1.0, 1.0)),
                ..Default::default()
            }),
        );
        let mut project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta {
                width: 1920,
                height: 1080,
                ..Default::default()
            },
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            scenes: vec![Scene {
                id: "s1".to_string(),
                duration: Some("3s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![node],
            }],
            templates: Default::default(),
            styles: vec![
                ".card { color: #ff0000 !important; background-color: #00ff00; }".to_string(),
            ],
            overlays: vec![],
            keyframes: Default::default(),
        };

        crate::cascade::apply_project_stylesheets(&mut project);
        let after_first = project.scenes[0]
            .nodes[0]
            .style
            .clone()
            .expect("style should be applied");
        assert_eq!(after_first.color, Some(Color::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(
            after_first.background_color,
            Some(Color::new(0.0, 1.0, 0.0, 1.0))
        );

        // A second full pass (project_load + resolver is the real-world
        // shape of this) must not change anything.
        crate::cascade::apply_project_stylesheets(&mut project);
        assert_eq!(project.scenes[0].nodes[0].style, Some(after_first.clone()));

        let ctx = CompileContext::from_meta(&project.meta);
        let sheet = compile_stylesheets_with_context(&project.styles, &ctx);
        let mut cloned = vec![project.scenes[0].nodes[0].clone()];
        crate::cascade::apply_sheets_to_nodes(&mut cloned, &sheet);
        assert_eq!(cloned[0].style, Some(after_first));
    }

    #[test]
    fn compiles_perspective_origin_and_webkit_text_stroke_without_warnings() {
        let css = ".hero { \
            perspective: 800px; \
            perspective-origin: 20% 80%; \
            -webkit-text-stroke: 2px #ff0000; \
            -webkit-text-stroke-width: 3px; \
            -webkit-text-stroke-color: #0000ff; \
        }";
        let sheet = compile_stylesheets(&[css.to_string()]);
        assert!(
            sheet.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            sheet.diagnostics
        );
        assert_eq!(sheet.rules.len(), 1);
        let style = &sheet.rules[0].style;
        assert_eq!(style.perspective_origin.as_deref(), Some("20% 80%"));
        assert_eq!(style.text_stroke.as_deref(), Some("2px red"));
        assert_eq!(
            style.text_stroke_width,
            Some(j2v_types::values::LengthPercentage::Points(3.0))
        );
        assert_eq!(
            style.text_stroke_color,
            j2v_types::values::Color::parse("#0000ff")
        );
    }
}
