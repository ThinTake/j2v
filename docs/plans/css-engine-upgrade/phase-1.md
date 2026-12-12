# Phase 1: Typed `Style` Merge & `lightningcss::StyleSheet` Compiler

**Prerequisites:** Read [`README.md`](./README.md) §3 (Global Invariants) first.  
**Goal:** Replace the hand-written CSS rule splitter in `j2v-css/src/stylesheet.rs` and the `serde_json::to_value` style-merging loops with:
1. Fast, zero-JSON field-by-field `Style::merge_overlay` and `Style::fill_missing`.
2. Full `lightningcss::stylesheet::StyleSheet::parse` compilation supporting CSS Nesting, `@media`, `@supports`, `@layer`, `@keyframes`, and `!important` cascade precedence.

**New Crate Dependencies Required:** None (`lightningcss = "1.0.0-alpha.72"` is already in `crates/j2v-css/Cargo.toml`).

---

## 1. Files to Modify

| File | Change Summary |
| :--- | :--- |
| `crates/j2v-types/src/style.rs` | Add `Style::merge_overlay(&mut self, other: &Style)` and `Style::fill_missing(&mut self, other: &Style)` using a declarative macro over every `Option<T>` field. |
| `crates/j2v-types/src/style_string.rs` | Add `pub fn apply_declaration_checked(style: &mut Style, name: &str, value: &str) -> bool` returning `true` if `name` matched a known CSS property arm; have `apply_declaration` call it. |
| `crates/j2v-types/src/computed.rs` | Replace the `serde_json::to_value` body of `fill_theme_missing` (line ~396) with `dst.fill_missing(src)`. |
| `crates/j2v-css/src/declarations.rs` | Replace JSON merge loops with `Style::merge_overlay` / `Style::fill_missing`; add `ParsedDeclarationBlock` separating `normal` vs `important` declarations; drop per-declaration `serde_json::to_value` diffing. |
| `crates/j2v-css/src/stylesheet.rs` | Add `CompileContext`; replace `split_rules` / `strip_css_comments` / `parse_keyframes_body` with `lightningcss::stylesheet::StyleSheet::parse` walking `CssRule::{Style, Keyframes, Media, Supports, LayerStatement, LayerBlock}`. |
| `crates/j2v-css/src/cascade.rs` | Update cascade sorting for `@layer` and `!important`; pass `CompileContext` derived from `project.meta` inside `apply_project_stylesheets`. |
| `crates/j2v-css/src/lib.rs` | Export `CompileContext` and `compile_stylesheets_with_context`. |
| `crates/j2v-timeline/src/resolver.rs` | Pass `CompileContext` from `project.meta` to `j2v_css::compile_stylesheets_with_context` (line ~1012). |
| `crates/j2v-cli/src/commands/validate.rs` & `crates/j2v-cli/src/project_load.rs` | Pass `CompileContext` derived from raw `meta.width` / `meta.height` / `meta.rootFontSize` to `compile_stylesheets_with_context` so `@media` validation matches runtime. |

---

## 2. Step-by-Step Implementation Instructions

### Step 1.1 — Fast Field-by-Field `Style` Merge (`crates/j2v-types/src/style.rs`)

1. Inspect `pub struct Style` in `crates/j2v-types/src/style.rs` (lines 148–519).
2. Add a private helper macro `for_each_style_field!($macro:ident)` listing **every single field** of `Style` (all ~140 `Option<...>` fields). Verify no field is missed by adding a compile-time destructuring check inside a private function:
   ```rust
   fn _assert_all_style_fields_listed(s: &Style) {
       // Destructure `Style { field1: _, field2: _, ... } = s;`
       // Rust will fail to compile if any field of `Style` is omitted!
   }
   ```
   This guarantees future edits to `Style` cannot silently break CSS merging.
3. Implement on `Style`:
   ```rust
   impl Style {
       /// Overwrites every field in `self` where `other.<field>` is `Some`.
       pub fn merge_overlay(&mut self, other: &Style) {
           // For each field: if other.$f.is_some() { self.$f = other.$f.clone(); }
       }

       /// Fills only `None` fields in `self` from `other` (existing values win).
       pub fn fill_missing(&mut self, other: &Style) {
           // For each field: if self.$f.is_none() && other.$f.is_some() { self.$f = other.$f.clone(); }
       }
   }
   ```
4. In `crates/j2v-types/src/computed.rs`, simplify `pub fn fill_theme_missing(dst: &mut Style, src: &Style)` to:
   ```rust
   pub fn fill_theme_missing(dst: &mut Style, src: &Style) {
       dst.fill_missing(src);
   }
   ```

### Step 1.2 — Checked Declaration Application (`crates/j2v-types/src/style_string.rs`)

1. In `crates/j2v-types/src/style_string.rs`, split `apply_declaration`:
   ```rust
   pub fn apply_declaration(style: &mut Style, name: &str, value: &str) {
       let _ = apply_declaration_checked(style, name, value);
   }

   /// Applies one CSS declaration into `style`.
   /// Returns `true` if `name` is a recognized J2V style property AND the value
   /// populated a field; returns `false` if the property is unsupported or the
   /// value failed to parse.
   pub fn apply_declaration_checked(style: &mut Style, name: &str, value: &str) -> bool {
       ...
   }
   ```
2. **Important:** Also verify that all fields supported by `Style` that can appear in CSS stylesheets have arms in `apply_declaration_checked`! Check specifically:
   - `gridTemplateColumns`, `gridTemplateRows`, `gridColumn`, `gridRow`, `gridColumnStart`, `gridColumnEnd`, `gridRowStart`, `gridRowEnd`, `gridAutoColumns`, `gridAutoRows`, `gridAutoFlow`, `justifyItems`, `justifySelf`, `gridTemplateAreas`, `gridArea`
   - `borderTopStyle`, `borderRightStyle`, `borderBottomStyle`, `borderLeftStyle`
   - `fontVariantNumeric`, `fontFeatureSettings`, `textTransform`, `whiteSpace`, `textWrap`, `textOverflow`, `lineClamp`, `maxLines`, `wordBreak`, `overflowWrap`, `textDecorationStyle`, `textDecorationColor`, `textDecorationThickness`, `baselineShift`
   - `verticalAlign`, `borderCollapse`, `borderSpacing`, `tableLayout`, `captionSide`
   - `perspective`, `perspectiveOrigin`, `backfaceVisibility`, `transformStyle`
   - `maskRepeat`, `maskType`
   Add any missing arms right now so stylesheet rules can set every property that JSON style objects already support.
3. Re-export `apply_declaration_checked` from `crates/j2v-types/src/lib.rs`.

### Step 1.3 — Normal vs `!important` Declaration Parsing (`crates/j2v-css/src/declarations.rs`)

1. Replace `merge_style`, `merge_fill`, `merge_overlay`, `merge_fill_missing` with direct calls to `Style::merge_overlay` and `Style::fill_missing`.
2. Add:
   ```rust
   #[derive(Debug, Clone, Default)]
   pub struct ParsedDeclarationBlock {
       pub normal: Style,
       pub important: Style,
       pub warnings: Vec<String>,
   }
   ```
3. Implement `pub fn parse_declaration_block(block: &lightningcss::declaration::DeclarationBlock<'_>) -> ParsedDeclarationBlock`:
   - Helper `apply_props(props: &[Property<'_>], dst: &mut Style, warnings: &mut Vec<String>)`:
     - `Property::Custom(custom)` if `!custom.name.as_ref().starts_with("--")` → warn `"unknown CSS property '{}' (ignored)"`.
     - `Property::Custom(_)` (`--*`) → ignore quietly for now (Phase 3 will capture these).
     - `Property::Unparsed(unparsed)` → warn `"invalid value for CSS property '{}' (ignored)"`.
     - All other `Property` variants:
       - Serialize via `prop.to_css_string(false, PrinterOptions::default())`.
       - Split on first `:` → `(name, value)`.
       - Call `j2v_types::apply_declaration_checked(dst, name.trim(), value.trim())`.
       - If `false`, emit warning `"CSS property '{}' is not supported in style strings; use the object form instead"` and call `apply_raw_fallback(dst, name.trim(), value.trim())`.
   - Call `apply_props(&block.declarations, &mut out.normal, &mut out.warnings); expand_shorthands(&mut out.normal);`
   - Call `apply_props(&block.important_declarations, &mut out.important, &mut out.warnings); expand_shorthands(&mut out.important);`
4. Keep `pub fn style_from_declaration_str(s: &str) -> (Style, Vec<String>)` working by calling `DeclarationBlock::parse_string` → `parse_declaration_block`, merging `normal` then `important`, and falling back to `j2v_types::parse_inline_style_str(s)` on parse error.

### Step 1.4 — Replace Hand-Written Splitter with `lightningcss::StyleSheet` (`crates/j2v-css/src/stylesheet.rs`)

1. Define `CompileContext`:
   ```rust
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
               root_font_size: j2v_types::style::DEFAULT_TEXT_FONT_SIZE,
           }
       }
   }

   impl CompileContext {
       pub fn from_meta(meta: &j2v_types::project::ProjectMeta) -> Self {
           Self {
               viewport_width: meta.width as f32,
               viewport_height: meta.height as f32,
               root_font_size: meta.root_font_size.unwrap_or(j2v_types::style::DEFAULT_TEXT_FONT_SIZE),
           }
       }
   }
   ```
2. Update `CompiledRule`:
   ```rust
   #[derive(Debug, Clone)]
   pub struct CompiledRule {
       pub selectors: Vec<ParsedSelector>,
       pub style: Style,
       pub important_style: Style,
       /// `None` = unlayered rule (highest normal layer priority).
       /// `Some(rank)` = index into the sheet's declared `@layer` order.
       pub layer_rank: Option<usize>,
       pub order: usize,
   }
   ```
3. Implement `pub fn compile_stylesheets_with_context(styles: &[String], ctx: &CompileContext) -> CompiledSheet` (and make `compile_stylesheets(styles)` call it with `&CompileContext::default()`).
4. For each `(idx, src)` in `styles.iter().enumerate()`:
   - Configure `lightningcss::stylesheet::ParserOptions`:
     ```rust
     let warnings = std::sync::Arc::new(std::sync::RwLock::new(Vec::new()));
     let opts = lightningcss::stylesheet::ParserOptions {
         filename: format!("styles[{idx}]"),
         error_recovery: true,
         warnings: Some(warnings.clone()),
         flags: lightningcss::stylesheet::ParserFlags::NESTING,
         ..Default::default()
     };
     ```
   - Call `lightningcss::stylesheet::StyleSheet::parse(src, opts)`.
   - If `Err(e)`: push a `CssDiagnostic` and `continue`.
   - Maintain a shared `layer_names: Vec<String>` across stylesheets in the same `compile_stylesheets_with_context` call (so `@layer base, theme;` in `styles[0]` orders `@layer theme` in `styles[1]`).
   - **Important regarding CSS Nesting:** Do NOT call `ss.minify(...)` if it drops unused keyframes or alters property formats unexpectedly. Instead, walk `CssRuleList` recursively passing `parent_selector: Option<&str>`!
     - When inside `CssRule::Style(rule)` with `parent_selector: Some(parent)`:
       - Serialize `rule.selectors` with `PrinterOptions::default()`.
       - Resolve nesting for each comma-separated selector `child_sel` against each comma-separated `parent_sel`:
         - If `child_sel.contains('&')`: replace `&` with `parent_sel`.
         - Else: format `"{parent_sel} {child_sel}"` (implicit descendant nesting per CSS Nesting 1).
     - Emit a `CompiledRule` for `rule.declarations` (if `!normal.is_empty() || !important.is_empty()`).
     - Recurse into `&rule.rules.0` with the resolved selector string as the new `parent_selector`!
     - Also handle `CssRule::NestedDeclarations(nd)` (LightningCSS emits this for declarations appearing *after* nested rules inside a block) by emitting a `CompiledRule` with `parent_selector`.
     - Also handle `CssRule::Nesting(nr)` (`@nest`) identically to nested `CssRule::Style`.
   - Handle `CssRule::Keyframes(kf)`:
     - Name:
       ```rust
       let name = match &kf.name {
           lightningcss::rules::keyframes::KeyframesName::Ident(id) => id.0.as_ref().to_string(),
           lightningcss::rules::keyframes::KeyframesName::Custom(s) => s.as_ref().to_string(),
       };
       ```
     - If `name.is_empty()` → emit diagnostic containing `"missing animation name"`.
     - For each `frame` in `&kf.keyframes`:
       - `let parsed = parse_declaration_block(&frame.declarations);`
       - Merge `normal` + `important` into `stop_style` (keyframe blocks ignore `!important` in standard CSS; use `parsed.normal`).
       - `let easing = stop_style.animation_timing_function.clone();`
       - For each `sel` in `&frame.selectors`:
         - `KeyframeSelector::From` → `0.0`
         - `KeyframeSelector::To` → `1.0`
         - `KeyframeSelector::Percentage(p)` → `p.0.clamp(0.0, 1.0)`
         - `KeyframeSelector::TimelineRangePercentage(_)` → emit warning and skip.
     - If `stops.is_empty()` → emit diagnostic containing `"has no valid stops"`.
     - Else insert `KeyframesRule::new(name, stops)` into `sheet.keyframes`.
   - Handle `CssRule::Media(media)`:
     - Write `eval_media_list(&media.query, ctx) -> bool`:
       - A `MediaList` matches if `media_queries.is_empty()` OR **any** `MediaQuery` matches.
       - For one `MediaQuery`:
         - Check `media_type`: `All` or `Screen` → `true`; `Print` or `Custom(_)` → `false`.
         - Check `condition`: if `Some(cond)`, evaluate `eval_media_condition(cond, ctx)`.
         - Combine `type_ok && cond_ok`, then negate if `matches!(query.qualifier, Some(Qualifier::Not))`.
       - Inside `eval_media_condition`:
         - `MediaCondition::Not(inner)` → `!eval_media_condition(inner, ctx)`
         - `MediaCondition::Operation { operator, conditions }`:
           - `Operator::And` → `conditions.iter().all(...)`
           - `Operator::Or` → `conditions.iter().any(...)`
         - `MediaCondition::Feature(feat)` → evaluate `Plain`, `Range`, `Interval`, `Boolean` for:
           - `MediaFeatureId::Width` against `ctx.viewport_width` (convert `LengthValue` `Px`, `Em`, `Rem`, `Vw`, `Vh`, `Vmin`, `Vmax` to px using `ctx`).
           - `MediaFeatureId::Height` against `ctx.viewport_height`.
           - `MediaFeatureId::AspectRatio` against `ctx.viewport_width / ctx.viewport_height.max(1.0)`.
           - `MediaFeatureId::Orientation` (`"landscape"` → `viewport_width >= viewport_height`, `"portrait"` → `viewport_height > viewport_width`).
           - Unknown features → `false`.
     - If `eval_media_list` is `true`, recurse into `&media.rules.0` preserving `parent_selector` and `current_layer`.
   - Handle `CssRule::Supports(sup)`:
     - Write `eval_supports_condition(&sup.condition) -> bool`:
       - `Not(c)` → `!eval(c)`
       - `And(list)` → `list.iter().all(eval)`
       - `Or(list)` → `list.iter().any(eval)`
       - `Declaration { property_id, value }` → test with a scratch `Style::default()` and `apply_declaration_checked(&mut scratch, property_id.name(), value.as_ref())` (also return `true` if `property_id.name().starts_with("--")`).
       - `Selector(_)` / `Unknown(_)` → `false`.
     - If `true`, recurse into `&sup.rules.0`.
   - Handle `CssRule::LayerStatement(ls)`:
     - For each `layer_name` in `&ls.names`, serialize dotted name (`layer_name.0.join(".")`) and register in `layer_names` if not already present.
   - Handle `CssRule::LayerBlock(lb)`:
     - Resolve layer name (`lb.name` joined with `.`, prefixed by `current_layer` if nested, or anonymous `"__anon_{order}"`), register in `layer_names` to get `rank`, recurse into `&lb.rules.0` with `Some(rank)`.
   - Handle all other `CssRule` variants (`Import`, `FontFace`, `Page`, `Container`, `Scope`, `Unknown`, etc.):
     - Push `CssDiagnostic` with `"unsupported at-rule skipped: ..."`.
   - Drain `warnings` lock (`if let Ok(w) = warnings.read()`) into `sheet.diagnostics`.

### Step 1.5 — Cascade Precedence for `@layer` & `!important` (`crates/j2v-css/src/cascade.rs`)

1. In `apply_project_stylesheets(project: &mut Project)`:
   - Build `let ctx = CompileContext::from_meta(&project.meta);`
   - Call `compile_stylesheets_with_context(&project.styles, &ctx)`.
2. In `apply_to_node`:
   - Collect matching rules as `(layer_rank, best_specificity, rule.order, &rule.style, &rule.important_style)`.
   - **Normal pass:**
     - Sort by `(layer_rank.is_none(), layer_rank.unwrap_or(0), &specificity, order)` ascending (so unlayered `true` > layered `false`; higher layer rank wins; higher specificity wins; later source order wins).
     - Merge `rule.style` via `normal_overlay.merge_overlay(st)` for each non-empty normal style.
     - Apply to `node.style` with `fill_missing` (so inline `node.style` beats normal stylesheet rules).
   - **`!important` pass:**
     - Filter matches where `!important_style.is_empty()`.
     - Sort by `(layer_rank.is_some(), std::cmp::Reverse(layer_rank.unwrap_or(0)), &specificity, order)` ascending (CSS Cascade 5: `!important` in an *earlier* layer beats a later layer, and layered `!important` beats unlayered `!important`!).
     - Merge `rule.important_style` via `imp_overlay.merge_overlay(st)`.
     - Apply to `node.style` with `merge_overlay` (so `!important` stylesheet rules override normal inline styles).
   - **Idempotency check:** Remember `project_load.rs` calls `apply_project_stylesheets(&mut project)` and then `j2v-timeline/src/resolver.rs` runs `apply_sheets_to_nodes` again on cloned scene nodes! Because normal rules use `fill_missing` and `!important` rules overwrite with the exact same values, running twice remains idempotent. Verify this explicitly in a unit test!

### Step 1.6 — Wire `CompileContext` into Callers
- `crates/j2v-timeline/src/resolver.rs` (line ~1012):
  ```rust
  let compile_ctx = j2v_css::CompileContext::from_meta(&project.meta);
  let sheet = j2v_css::compile_stylesheets_with_context(&project.styles, &compile_ctx);
  ```
- `crates/j2v-cli/src/commands/validate.rs` (line ~224) and `crates/j2v-cli/src/project_load.rs` (line ~871):
  - Read `width`, `height`, `rootFontSize` from `raw.get("meta")` (falling back to `CompileContext::default()`), and call `compile_stylesheets_with_context(&styles, &compile_ctx)`.

---

## 3. Unit Tests to Add

1. `crates/j2v-types/src/style.rs`:
   - `style_merge_overlay_and_fill_missing_cover_all_categories`
2. `crates/j2v-css/src/stylesheet.rs`:
   - Update `at_rules_are_skipped_with_diagnostic` to test `@import url("a.css");` (since `@media` is now supported!).
   - `media_query_matches_viewport_width_and_orientation` (1920×1080 vs 1080×1920).
   - `media_query_range_syntax_min_max` (`@media (width >= 1200px)` and `@media (max-height: 800px)`).
   - `supports_rule_evaluates_known_and_unknown_properties`.
   - `css_nesting_with_ampersand_and_implicit_descendant`.
   - `layer_ordering_and_unlayered_precedence`.
   - `important_overrides_inline_and_reverses_layer_order`.
   - `apply_project_stylesheets_is_idempotent_with_important`.
3. Verify every existing test in `crates/j2v-css/src/stylesheet.rs` (including `keyframes_without_name_reports_diagnostic`, `keyframes_prefix_requires_token_boundary`, `keyframes_without_stops_reports_diagnostic`, `non_ascii_content_never_panics`, `builtin_utility_classes_are_documented`) still passes!

---

## 4. Verification Gate (Must Pass Before Phase 2)

```bash
cargo check --workspace
cargo test -p j2v-types
cargo test -p j2v-css
cargo test -p j2v-timeline
cargo test -p j2v-cli
```
