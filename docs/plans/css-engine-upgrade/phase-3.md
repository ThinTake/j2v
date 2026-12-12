# Phase 3: CSS Custom Properties (`--*` / `var()`) & Math Functions (`calc()`, `min()`, `max()`, `clamp()`)

**Prerequisites:** Phase 2 complete and green.  
**Goal:** Add spec-aligned load-time inheritance for CSS custom properties (`--accent: #2563eb`, `var(--accent, #fff)`) and evaluation for CSS math functions (`calc()`, `min()`, `max()`, `clamp()`) across:
- `project.styles` stylesheets (including `:root { --* }` declarations)
- Inline CSS declaration strings (`"style": "width: calc(50vw - 32px); color: var(--fg)"`)
- Inline JSON style objects (`"style": { "--pad": "24px", "padding": "var(--pad)", "fontSize": "clamp(20px, 2.5vw, 48px)" }`)

All resolution executes once inside `compute_node_styles_with_theme` — zero runtime cost inside `j2v-render`.

---

## 1. Files to Create / Modify

| File | Action | Purpose |
| :--- | :--- | :--- |
| `crates/j2v-types/src/css_math.rs` | **Create** | `resolve_css_vars`, `contains_deferred_css_fn`, and recursive-descent `eval_css_math_in_str` for `calc()`, `min()`, `max()`, `clamp()`. |
| `crates/j2v-types/src/lib.rs` | Modify | Export `pub mod css_math;`. |
| `crates/j2v-types/src/style.rs` | Modify | Add `custom_properties: BTreeMap<String, String>` and `raw_css_decls: BTreeMap<String, String>` to `Style`; update `merge_overlay` and `fill_missing`. |
| `crates/j2v-types/src/style_string.rs` | Modify | Capture `--*` and `var(`/`calc(`/`min(`/`max(`/`clamp(` in both `deserialize_style_opt` (JSON objects) and `parse_inline_style_str` (inline strings). |
| `crates/j2v-types/src/computed.rs` | Modify | Cascade `custom_properties` down the node tree, substitute `var()`, evaluate math functions, apply `raw_css_decls`, and resolve free-form strings (`transform`, `boxShadow`, `background`, etc.). |
| `crates/j2v-css/src/declarations.rs` | Modify | Capture `Property::Custom` (`--*`), `Property::Unparsed` containing `var(`/math fns, and typed `Property` strings containing `calc()`/`min()`/`max()`/`clamp()` into `Style.custom_properties` and `Style.raw_css_decls`. |
| `crates/j2v-css/src/stylesheet.rs` | Modify | Extract `:root` custom properties onto `CompiledSheet::root_custom_properties` so `:root { --* }` is inherited even across multiple top-level scene nodes and keyframes. |
| `crates/j2v-css/src/cascade.rs` | Modify | Seed `CompiledSheet::root_custom_properties` onto top-level nodes (with fill-missing semantics so node-level overrides win). |
| `crates/j2v-types/src/validator/style.rs` | Modify | Allow `--*` keys in both `validate_style_object` (BEFORE the line 70 kebab-case check!) and `validate_style_string`; skip false-positive unsupported-unit errors on valid `calc()`/`min()`/`max()`/`clamp()` values. |

---

## 2. Step-by-Step Implementation Instructions

### Step 3.1 — Implement `crates/j2v-types/src/css_math.rs`

Keep this module pure Rust with zero external parser dependencies (no panics, no `unwrap()`).

1. **Helper predicate:**
   ```rust
   /// Returns true when a CSS value needs deferred resolution in `computed.rs`
   /// because it uses `var(--...)` or a CSS math function (`calc`, `min`, `max`, `clamp`).
   /// Ignores reactive `={{ ... }}` and template `${...}` placeholders.
   pub fn contains_deferred_css_fn(value: &str) -> bool {
       if value.contains("={{") || value.contains("${") {
           return false;
       }
       let lower = value.to_ascii_lowercase();
       lower.contains("var(--")
           || lower.contains("calc(")
           || lower.contains("min(")
           || lower.contains("max(")
           || lower.contains("clamp(")
   }
   ```
2. **`resolve_css_vars(input: &str, vars: &BTreeMap<String, String>) -> Option<String>`:**
   - Return `Some(input.to_string())` immediately if `!input.to_ascii_lowercase().contains("var(")`.
   - Scan character-by-character respecting `'...'` and `"..."` quotes.
   - On case-insensitive `var(`:
     - Find matching closing `)` using balanced parenthesis depth (respecting quotes). If unbalanced, return `None`.
     - Split interior at the **first top-level comma** (depth 0):
       - `name = head.trim()` (must start with `--`).
       - `fallback = tail_opt.map(str::trim)`.
     - Maintain `visiting: &mut Vec<String>` and `depth: usize` (cap at `MAX_VAR_DEPTH = 16`):
       - If `visiting.contains(name)` or `depth >= 16` → cycle detected! Fall back to `fallback` (if present) or return `None`.
       - Look up `vars.get(name)`:
         - If `Some(raw_val)`: push `name` onto `visiting`, recursively resolve `raw_val`, pop `visiting`. If resolution returns `Some(resolved)`, splice it into output; else try `fallback`.
         - If `None`: if `Some(fb)` → recursively resolve `fb` and splice; else return `None` (guaranteed-invalid per CSS Custom Properties spec — caller skips applying the declaration).
3. **`eval_css_math_in_str(input: &str, ctx: &StyleContext, em_base: f32) -> String`:**
   - Scan `input` respecting quotes for `calc(`, `min(`, `max(`, `clamp(` (make sure the character immediately before the function name is NOT ASCII alphanumeric, `-`, or `_`, so `vmin(` and `vmax(` are NEVER mistaken for `min(` or `max(`!!).
   - **CRITICAL PITFALL CHECK:** `10vmin` or `minmax(100px, 1fr)` contain `min(`/`max(` substrings! Verify the character before `min(`/`max(` is start-of-string, whitespace, `(`, `,`, `:`, `/`, `+`, or `*` — never a letter or hyphen!
   - Recursive-descent expression parser over the balanced parenthesized argument(s):
     ```rust
     #[derive(Debug, Clone, Copy, PartialEq)]
     enum MathVal {
         Number(f32),
         Px(f32),
         Percent(f32), // raw percentage 0..100 (e.g. 50% -> 50.0)
         Deg(f32),
     }
     ```
     - Grammar:
       - `expr := term (('+' | '-') term)*`
       - `term := factor (('*' | '/') factor)*`
       - `factor := ['+' | '-'] primary`
       - `primary := '(' expr ')' | func_call | number_or_dim`
     - Unit conversions inside `number_or_dim`:
       - `px` → `Px(v)`
       - `em` → `Px(v * em_base)`
       - `rem` → `Px(v * ctx.root_font_size)`
       - `vw` → `Px(ctx.viewport_width * v / 100.0)`
       - `vh` → `Px(ctx.viewport_height * v / 100.0)`
       - `vmin` → `Px(ctx.viewport_width.min(ctx.viewport_height) * v / 100.0)`
       - `vmax` → `Px(ctx.viewport_width.max(ctx.viewport_height) * v / 100.0)`
       - `%` → `Percent(v)`
       - `deg` → `Deg(v)`, `rad` → `Deg(v.to_degrees())`, `turn` → `Deg(v * 360.0)`, `grad` → `Deg(v * 0.9)`
       - bare number → `Number(v)`
     - Binary operations:
       - `+` / `-`: allowed when both sides have the same variant (or `Px` + `Number(0.0)`). If incompatible (e.g. `100% - 48px`), return `Err(())` so the outer scanner leaves the original `calc(...)` intact rather than corrupting it.
       - `*`: at least one side is `Number(n)` → scales the other side's scalar.
       - `/`: right side is `Number(d)` with `d.abs() > 1e-9` → divides left side; `d == 0.0` → return `Err(())` (never produce `NaN`/`inf`!).
     - Functions:
       - `calc(e)` → `e`
       - `min(a, b, ...)` → minimum across same-unit arguments.
       - `max(a, b, ...)` → maximum across same-unit arguments.
       - `clamp(lo, val, hi)` → `val.max(lo).min(hi)` (exact CSS spec order: `max(MIN, min(VAL, MAX))`).
     - Formatting `MathVal`:
       - Format numbers cleanly (strip trailing zeros like `12.5000` → `12.5`, `10.0000` → `10`).
       - `Px(v)` → `"{v}px"`, `Percent(v)` → `"{v}%"`, `Deg(v)` → `"{v}deg"`, `Number(v)` → `"{v}"`.

### Step 3.2 — Add Fields to `Style` (`crates/j2v-types/src/style.rs`)

1. Add to `pub struct Style`:
   ```rust
   /// Cascading CSS custom properties (`--token: value`).
   #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
   pub custom_properties: std::collections::BTreeMap<String, String>,

   /// Deferred CSS declarations containing `var(--...)` or math functions
   /// (`calc()`, `min()`, `max()`, `clamp()`) resolved during `compute_node_styles`.
   #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
   pub raw_css_decls: std::collections::BTreeMap<String, String>,
   ```
2. Update `Style::merge_overlay` and `Style::fill_missing`:
   - `custom_properties`:
     - `merge_overlay`: `for (k, v) in &other.custom_properties { self.custom_properties.insert(k.clone(), v.clone()); }`
     - `fill_missing`: `for (k, v) in &other.custom_properties { self.custom_properties.entry(k.clone()).or_insert_with(|| v.clone()); }`
   - `raw_css_decls`:
     - Normalize keys using `crate::style_string::norm_key(k)` when checking conflicts, or store original CSS property name and check if `self` already has a typed value / raw decl for the same normalized key!
     - Specifically:
       - In `merge_overlay`: insert every `(k, v)` from `other.raw_css_decls` (overwriting any prior entry). Also if `other` sets a typed field (e.g. `other.color.is_some()`), remove `"color"` from `self.raw_css_decls` so a higher-priority static rule cleanly overrides a lower-priority `color: var(--x)`.
       - In `fill_missing`: only insert `(k, v)` from `other.raw_css_decls` if `self.raw_css_decls` does not already contain that normalized key AND `self` does not already have that typed field set!
       - Helper `style_has_typed_field(style: &Style, norm_key: &str) -> bool` (or simply pass a scratch check) makes this 100% deterministic.

### Step 3.3 — Capture Deferred Declarations at Parse Time

1. **`crates/j2v-types/src/style_string.rs` (`deserialize_style_opt`, object arm lines 12–24):**
   ```rust
   let mut custom_props = std::collections::BTreeMap::new();
   let mut raw_decls = std::collections::BTreeMap::new();
   let mut clean_map = serde_json::Map::with_capacity(map.len());
   for (k, v) in map {
       let key = k.trim().to_string();
       if key.starts_with("--") {
           if let Some(s) = v.as_str() {
               custom_props.insert(key, s.trim().to_string());
           } else if v.is_number() || v.is_boolean() {
               custom_props.insert(key, v.to_string());
           }
           continue;
       }
       if let Some(s) = v.as_str() {
           if crate::css_math::contains_deferred_css_fn(s) {
               raw_decls.insert(key, s.trim().to_string());
               continue;
           }
       }
       clean_map.insert(key, v);
   }
   ```
   After deserializing `let mut style: Style = serde_json::from_value(...)`:
   - `style.custom_properties.extend(custom_props);`
   - `style.raw_css_decls.extend(raw_decls);`
2. **`crates/j2v-types/src/style_string.rs` (`parse_inline_style_str`, lines 63–86):**
   - If `name.starts_with("--")`:
     - If `!value.contains("={{") && !value.contains("${")`, insert into `style.custom_properties`.
     - `continue;`
   - If `value.contains("={{") || value.contains("${")` → `continue;` (keep existing reactive hoisting untouched!).
   - If `crate::css_math::contains_deferred_css_fn(value)`:
     - `style.raw_css_decls.insert(name.to_string(), value.to_string());`
     - `continue;`
3. **`crates/j2v-css/src/declarations.rs` (`parse_declaration_block`):**
   - For `Property::Custom(custom)` where `custom.name.as_ref().starts_with("--")`:
     - Serialize value via `prop.to_css_string(false, PrinterOptions::default())`, split on first `:`, insert `(name.trim().to_string(), val.trim().to_string())` into `dst.custom_properties`.
   - For `Property::Unparsed(unparsed)`:
     - Serialize via `prop.to_css_string(false, PrinterOptions::default())`, split on first `:`.
     - If `j2v_types::css_math::contains_deferred_css_fn(val)`:
       - Insert `(name.trim().to_string(), val.trim().to_string())` into `dst.raw_css_decls` (NO warning!).
       - `continue;`
     - Otherwise emit the existing `"invalid value for CSS property '{}' (ignored)"` warning.
   - For any other `Property`:
     - If `j2v_types::css_math::contains_deferred_css_fn(value)` AND `!j2v_types::apply_declaration_checked(dst, name, value)`:
       - Insert `(name.to_string(), value.to_string())` into `dst.raw_css_decls` (NO warning!).

### Step 3.4 — `:root` Custom Properties in `j2v-css`

1. In `crates/j2v-css/src/stylesheet.rs`, add `pub root_custom_properties: BTreeMap<String, String>` to `CompiledSheet`.
2. When collecting a `CompiledRule` whose selectors include `:root` (exact `sel.raw.trim() == ":root"`):
   - Copy its `style.custom_properties` (and `important_style.custom_properties`) into `sheet.root_custom_properties`.
3. In `crates/j2v-css/src/cascade.rs` (`apply_sheets_to_nodes`):
   - If `!sheet.root_custom_properties.is_empty()`: for every top-level node in `nodes`, fill missing entries in `node.style.get_or_insert_with(Style::default).custom_properties` from `sheet.root_custom_properties` (so scene-level sibling nodes all inherit `:root` variables even if a node overrides one locally).

### Step 3.5 — Inheritance & Resolution in `crates/j2v-types/src/computed.rs`

1. Thread `parent_vars: &BTreeMap<String, String>` through `compute_one_node`:
   ```rust
   fn compute_one_node(
       node: &mut Node,
       ctx: &StyleContext,
       parent: &ComputedTextStyle,
       parent_vars: &std::collections::BTreeMap<String, String>,
       inherit_text: bool,
   )
   ```
2. At the top of `compute_one_node`:
   - Build `let mut own_vars = parent_vars.clone();`
   - If `let Some(style) = node.style.as_mut()`:
     - For `(k, raw_v)` in `std::mem::take(&mut style.custom_properties)`:
       - Resolve `var()` inside `raw_v` against `parent_vars` (NOT `own_vars` self-referentially for the same key; if `raw_v` references another custom prop declared on the same element, do a second pass with `own_vars`!).
       - Insert resolved value into `own_vars`.
     - **Two-stage `raw_css_decls` resolution:**
       - **Stage A (`font-size` first):** If `style.raw_css_decls` contains a key normalizing to `"fontsize"`, resolve `var()` against `&own_vars` and `eval_css_math_in_str(..., ctx, parent.font_size)`, then `apply_declaration(style, "font-size", &resolved)` BEFORE computing `own_font_size`.
   - Compute `own_font_size` exactly as today.
   - **Stage B (all remaining `raw_css_decls`):**
     - If `let Some(style) = node.style.as_mut()`:
       - Take `let raw_decls = std::mem::take(&mut style.raw_css_decls);`
       - For `(prop, raw_val)` in `raw_decls` (skipping `"fontsize"` already done):
         - `if let Some(sub) = crate::css_math::resolve_css_vars(&raw_val, &own_vars)`:
           - `let evaluated = crate::css_math::eval_css_math_in_str(&sub, ctx, own_font_size);`
           - `crate::style_string::apply_declaration(style, &prop, &evaluated);`
       - Call `expand_style_shorthands(style);`
       - Also run `resolve_css_vars` + `eval_css_math_in_str` on free-form string fields (`background`, `background_image`, `box_shadow`, `text_shadow`, `transform`, `filter`, `backdrop_filter`, `clip_path`, `border`, `outline`, `border_top`, `border_right`, `border_bottom`, `border_left`) so values like `transform: translateX(calc(2rem + 10px))` and `box-shadow: 0 0 20px var(--glow)` work seamlessly!
3. Pass `&own_vars` into recursive `compute_one_node` calls on `node.children`.

### Step 3.6 — Update Validator (`crates/j2v-types/src/validator/style.rs`)

1. In `validate_style_object` (line ~68, **BEFORE** `if key.contains('-') || key.contains('_')`):
   ```rust
   // Custom CSS properties (`--token`) are valid in style objects and strings.
   if key.trim().starts_with("--") {
       continue;
   }
   ```
2. In `validate_style_string` (line ~207, **BEFORE** `KNOWN_CSS_PROPERTIES` lookup):
   ```rust
   if name.starts_with("--") {
       continue;
   }
   ```
3. In `check_unsupported_units` (line ~278):
   - If `crate::css_math::contains_deferred_css_fn(s_trimmed)`: return early (do NOT falsely match a unit suffix inside a parenthesized expression; individual unsupported units inside `calc()` can be checked cleanly or left to the parser).

---

## 3. Unit Tests to Add

1. `crates/j2v-types/src/css_math.rs`:
   - `calc_basic_arithmetic_and_precedence`: `calc(10px + 5px * 2)` → `20px`, `calc((10px + 5px) * 2)` → `30px`.
   - `calc_mixed_relative_units`: `calc(50vw - 2rem + 1em)` at 1920×1080, root 16, em 20 → `948px`.
   - `min_max_clamp_evaluation`: `clamp(16px, 2vw, 32px)` at 1920px → `32px`; at 1000px → `20px`; at 500px → `16px`.
   - `vmin_and_minmax_are_not_corrupted`: `10vmin` stays `10vmin`; `repeat(2, minmax(100px, 1fr))` is untouched.
   - `calc_division_by_zero_never_panics`.
   - `var_substitution_fallback_nested_and_cycle_safe`:
     - `var(--a)` → value
     - `var(--missing, #112233)` → `#112233`
     - `var(--a, var(--b, 24px))` → `24px`
     - `--a: var(--b); --b: var(--a);` → returns `None`, no stack overflow.
2. `crates/j2v-types/src/computed.rs` & `crates/j2v-css/src/cascade.rs`:
   - `root_custom_properties_inherit_across_nested_children_and_allow_override`
   - `inline_object_custom_properties_and_calc_resolve`
   - `var_inside_box_shadow_and_transform_resolves`
   - `font_size_clamp_updates_em_base_for_same_node_padding` (`font-size: clamp(20px, 2vw, 30px); padding-left: 2em;` → `padding_left == 60px` at 1920px).
3. `crates/j2v-types/tests/validator_tests.rs`:
   - Validate a project with `--brand: #2563eb`, `color: var(--brand)`, and `fontSize: "clamp(20px, 3vw, 48px)"` in both object and string style forms → zero errors, zero warnings.

---

## 4. Verification Gate (Must Pass Before Phase 4)

```bash
cargo check --workspace
cargo test -p j2v-types
cargo test -p j2v-css
cargo test -p j2v-timeline
cargo test -p j2v-cli
```
