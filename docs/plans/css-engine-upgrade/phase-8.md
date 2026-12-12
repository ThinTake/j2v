# Phase 8: Kitesurf-Level Cascade, Advanced Selectors, `@property`, `@container` & Full CSS Values 4

**Prerequisites:** Phases 1–7 complete and green (including Taffy `0.16` from Phase 6A and WPT conformance runner from Phase 7).

**Goal:** Close the remaining cascade, selector, and value-computation gaps between J2V and Stylo/Kitesurf:
1. **Sub-Phase 8A:** CSS-wide keywords (`inherit`, `initial`, `unset`, `revert`, `revert-layer`) and the `all` shorthand.
2. **Sub-Phase 8B:** Relational selector `:has(...)`, `:nth-child(An+B of S)`, `@property` typed custom property registration (`inherits`, `initial-value`), and `@container` size queries.
3. **Sub-Phase 8C:** Full CSS Values & Units Level 4 — physical/font units (`pt`, `pc`, `cm`, `mm`, `in`, `q`, `ch`, `ex`, `lh`, `rlh`), CSS trig & step math (`abs`, `sign`, `round`, `mod`, `rem`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `pow`, `sqrt`, `hypot`, `log`, `exp`, `pi`, `e`), and general nested mixed-unit `CalcExpr` AST in `CalcArena`.

> **Architecture Decision Checkpoint (Before Starting Phase 8):**  
> Run `tools/j2v-wpt` against a real WPT checkout (`css/css-cascade`, `css/selectors`, `css/css-variables`, `css/css-values`) after Phase 6C.  
> - If native pass rates are already strong and only targeted features below fail, execute **Sub-Phases 8A → 8B → 8C** natively (keeps binary small, fast builds, zero MPL-2.0 `stylo` plumbing).  
> - Only consider swapping `j2v-css` to Mozilla's `stylo` crate if you specifically require 95%+ browser WPT cascade compliance on arbitrary third-party web pages.

---

## Sub-Phase 8A: CSS-Wide Keywords (`inherit`, `initial`, `unset`, `revert`, `revert-layer`) & `all`

### 8A.1 Files to Modify
- `crates/j2v-types/src/style.rs`
- `crates/j2v-types/src/style_string.rs`
- `crates/j2v-types/src/computed.rs`
- `crates/j2v-css/src/declarations.rs`
- `crates/j2v-css/src/cascade.rs`
- `crates/j2v-types/src/validator/style.rs` & `fuzzy.rs`

### 8A.2 Step-by-Step Implementation
1. **Represent CSS-wide keywords cleanly without bloating every field of `Style`:**
   - In `crates/j2v-types/src/style.rs`, add:
     ```rust
     #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
     #[serde(rename_all = "kebab-case")]
     pub enum CssWideKeyword {
         Initial,
         Inherit,
         Unset,
         Revert,
         RevertLayer,
     }
     ```
   - Add to `Style`:
     ```rust
     #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
     pub css_keywords: std::collections::BTreeMap<String, CssWideKeyword>,
     ```
     Include `css_keywords` in `Style::merge_overlay` and `Style::fill_missing` (just like `raw_css_decls`: setting a concrete typed field clears its normalized key from `css_keywords`, and setting a keyword clears the concrete typed field on the same declaration block so the later rule wins!).
2. **Capture CSS-wide keywords during parsing:**
   - In `j2v-types/src/style_string.rs` (`apply_declaration_checked` + `deserialize_style_opt`) and `j2v-css/src/declarations.rs`:
     - Before parsing a property value, check `parse_css_wide_keyword(value)`:
       - Matches `"initial"`, `"inherit"`, `"unset"`, `"revert"`, `"revert-layer"` (case-insensitive).
       - If matched, store `(norm_key(name), kw)` in `style.css_keywords`, clear any existing typed field for `name` on that same `Style`, and return `true` (no warning!).
     - Support `all: initial | inherit | unset | revert | revert-layer` by storing `("all", kw)` in `style.css_keywords`.
3. **Handle `revert-layer` during cascade (`crates/j2v-css/src/cascade.rs`):**
   - When merging matched rules sorted by layer rank, if a rule in layer `L` sets `prop: revert-layer` (or `all: revert-layer`), discard declarations for `prop` from the *same* layer `L` while preserving the rolled-up value from layers `< L`!
   - If `revert` is set in an author stylesheet, discard all author declarations for `prop` so UA defaults / inheritance apply.
4. **Resolve `initial`, `inherit`, and `unset` inside `compute_one_node` (`crates/j2v-types/src/computed.rs`):**
   - Maintain a helper `is_inherited_css_property(norm_key: &str) -> bool` returning `true` for CSS inherited properties (`color`, `fontfamily`, `fontsize`, `fontweight`, `fontstyle`, `lineheight`, `letterspacing`, `wordspacing`, `textalign`, `direction`, `texttransform`, `fontvariantnumeric`, `fontfeaturesettings`, `textshadow`, `whitespace`, `wordbreak`, `overflowwrap`, `visibility`, `bordercollapse`, `borderspacing`, `captionside`).
   - Also pass `parent_style: Option<&Style>` into `compute_one_node` so **any** property (even non-inherited ones like `borderColor`, `backgroundColor`, `padding`, `borderRadius`, `opacity`) can resolve `inherit` directly from the parent's resolved `Style`!
   - Resolution rules:
     - `Initial` → reset field to `None` (or CSS initial value, e.g., `color` → root/initial, `opacity` → `1.0`, `visibility` → `Visible`, `fontWeight` → `400`).
     - `Inherit` → copy field from `parent_style` (or `parent: &ComputedTextStyle` for text fields).
     - `Unset` → behaves as `Inherit` if `is_inherited_css_property(prop)`, else `Initial`.
     - `all` → apply keyword across all fields (except `direction` and custom properties `--*`, per CSS Cascade 5 spec!).
   - Clear `style.css_keywords` once resolved.
5. **Validator (`crates/j2v-types/src/validator/fuzzy.rs` & `style.rs`):**
   - Add `"all"` to `KNOWN_CSS_PROPERTIES`.
   - Accept CSS-wide keywords as valid values in `validate_style_object` and `validate_style_string`.

### 8A.3 Sub-Phase 8A Verification Gate
- Un-ignore Phase 8 cascade keyword tests in `crates/j2v-css/tests/wpt_conformance.rs`.
- Add unit tests for `inherit` on non-inherited `background-color`/`border-radius`, `initial` resetting inherited `color`, `unset` splitting inherited vs non-inherited, `revert-layer` rolling back only the current `@layer`, and `all: unset`.
```bash
cargo check --workspace
cargo test -p j2v-types
cargo test -p j2v-css
cargo test -p j2v-timeline
```

---

## Sub-Phase 8B: `:has()`, `:nth-child(An+B of S)`, `@property`, and `@container`

### 8B.1 Files to Modify
- `crates/j2v-css/src/stylesheet.rs`
- `crates/j2v-css/src/selector.rs`
- `crates/j2v-css/src/dom.rs`
- `crates/j2v-css/src/cascade.rs`
- `crates/j2v-types/src/style.rs` & `computed.rs`
- `crates/j2v-timeline/src/resolver.rs`

### 8B.2 Step-by-Step Implementation

#### 1. `@property` Registration (`CssRule::Property`)
- In `crates/j2v-types/src/style.rs` (or `project.rs`), define:
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
  pub struct RegisteredCustomProperty {
      pub name: String,                  // e.g. "--card-bg"
      pub syntax: String,                // e.g. "<color>", "<length>", "*"
      pub inherits: bool,                // required by CSS Properties & Values Level 1
      pub initial_value: Option<String>, // required unless syntax == "*"
  }
  ```
- In `crates/j2v-css/src/stylesheet.rs`:
  - Handle `CssRule::Property(prop_rule)` (already parsed by `lightningcss 1.0.0-alpha.72`!).
  - Store `pub registered_properties: BTreeMap<String, RegisteredCustomProperty>` on `CompiledSheet`.
- In `crates/j2v-types/src/computed.rs` (`compute_one_node`):
  - Pass `registered_props: &BTreeMap<String, RegisteredCustomProperty>` through `compute_node_styles_with_theme_and_props` (keep existing `compute_node_styles_with_theme` as wrapper with empty map).
  - When constructing `own_vars` for a child node:
    - For any registered property with `inherits == false`: do **NOT** copy from `parent_vars`; initialize with `reg.initial_value` (if any) unless declared directly on this node!
    - For any registered property with `inherits == true` and `initial_value: Some(v)`: seed `v` at the root if unset.
    - Basic syntax validation for `<color>`, `<length>`, `<percentage>`, `<number>`, `<integer>`, `<angle>`: if an author assigns an invalid value to a typed `@property`, ignore the invalid override and fall back to inherited/initial value (per WPT `css/css-properties-values-api/`).

#### 2. `:has(...)` Relational Selector & `:nth-child(An+B of S)`
Because `parcel_selectors 0.28.3` predates `:has()` and `An+B of S` matching:
- Extend `CompiledSelector` in `crates/j2v-css/src/selector.rs`:
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum HasScope {
      Descendant,      // :has(.badge)
      Child,           // :has(> .badge)
      NextSibling,     // :has(+ .badge)
      LaterSibling,    // :has(~ .badge)
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct HasClause {
      pub scope: HasScope,
      pub inner_raw: String,
      pub negated: bool, // supports :not(:has(...))
  }
  ```
- When compiling a selector in `selector.rs`:
  - Detect `:has(...)` (and `:not(:has(...))`) in the selector text; extract the base selector (e.g. `.card` from `.card:has(> .icon)`) plus `Vec<HasClause>`, and compute exact Selectors Level 4 specificity (`base_specificity + max(inner_specificity)` — or `0` inside `:where(:has(...))`).
  - Similarly, detect `:nth-child(An+B of S)` / `:nth-last-child(An+B of S)` and evaluate on `DomArena` by filtering parent's children that match `S` and checking 1-based index against `An + B`.
- Add `DomArena::children(index) -> &[usize]` (populated during `DomArena::from_nodes`) and `matches_has_clause(arena, idx, clause, ctx) -> bool`:
  - `Descendant`: DFS over descendants of `idx`, return `true` if any matches `inner_raw`.
  - `Child`: check direct `arena.children(idx)`.
  - `NextSibling`: check `arena.nodes[idx].next_sibling`.
  - `LaterSibling`: walk `next_sibling` chain.

#### 3. `@container` Size Queries (`CssRule::Container`)
- Add `container_type: Option<String>` (`normal | inline-size | size`) and `container_name: Option<String>` to `Style` + `KNOWN_CSS_PROPERTIES`.
- In `crates/j2v-css/src/stylesheet.rs`:
  - Handle `CssRule::Container(cr)`: parse its `name` and `condition` (`width`/`inline-size`/`height`/`block-size`/`aspect-ratio`/`orientation` comparisons using the exact same feature evaluator built for `@media` in Phase 1!), and store as a `ContainerRule` on `CompiledSheet`.
- In `crates/j2v-css/src/cascade.rs`:
  - After normal rules match, for nodes inside an ancestor declaring `container-type: inline-size | size` (and matching `container-name` if specified) whose width/height is resolvable to pixels (explicit `px`, `vw`/`vh`, or `%` of definite ancestor width), evaluate the `@container` condition against that ancestor's dimensions and apply matching rules in source order!
  - Emit a diagnostic only if an unsupported container style query (`style(...)`) is encountered.

### 8B.3 Sub-Phase 8B Verification Gate
```bash
cargo check --workspace
cargo test -p j2v-types
cargo test -p j2v-css
cargo test -p j2v-timeline
cargo test -p j2v-css --test wpt_conformance
```

---

## Sub-Phase 8C: Full CSS Values 4 Units, Math Functions & General `CalcExpr` AST

### 8C.1 Files to Modify
- `crates/j2v-types/src/values.rs`
- `crates/j2v-types/src/css_math.rs`
- `crates/j2v-types/src/computed.rs`
- `crates/j2v-types/src/validator/style.rs`
- `crates/j2v-layout/src/converter.rs`

### 8C.2 Step-by-Step Implementation
1. **Absolute Physical & Font-Relative Units (`crates/j2v-types/src/values.rs` & `computed.rs`):**
   - Absolute units convert immediately to CSS pixels (`LengthPercentage::Points`) in `parse_length_token`:
     - `1in = 96.0px`
     - `1cm = 96.0 / 2.54` (`37.795276px`)
     - `1mm = 96.0 / 25.4` (`3.7795276px`)
     - `1q = 96.0 / 101.6` (`0.9448819px`)
     - `1pt = 96.0 / 72.0` (`1.3333334px`)
     - `1pc = 16.0px`
   - Font/line relative units added to `RelativeUnit`:
     - `Ch` (`0.5 * em_base`), `Ex` (`0.5 * em_base`), `Lh` (own computed line-height in px, default `1.2 * em_base`), `Rlh` (root line-height in px, default `1.2 * root_font_size`).
   - Remove newly supported units from `UNSUPPORTED_UNITS` in `crates/j2v-types/src/validator/style.rs` and update any validator tests that specifically asserted `"pt"` or `"cm"` were rejected (keep a test asserting a genuinely bogus unit like `"12foo"` still errors!).
2. **CSS Values 4 Math Functions (`crates/j2v-types/src/css_math.rs`):**
   - Add numeric constants inside math expressions: `pi` (`std::f32::consts::PI`), `e` (`std::f32::consts::E`).
   - Add functions:
     - Sign/comparison: `abs(x)`, `sign(x)` (`-1`, `0`, `1`).
     - Stepped value: `round([nearest|up|down|to-zero], a, b)`, `mod(a, b)` (CSS floored modulo, result has sign of `b`), `rem(a, b)` (truncated remainder, result has sign of `a`).
     - Exponential: `pow(a, b)`, `sqrt(x)`, `hypot(a, b, ...)`, `log(x [, base])`, `exp(x)`.
     - Trigonometric: `sin(a)`, `cos(a)`, `tan(a)` (accept `deg`/`rad`/`grad`/`turn` or bare radians), `asin(x)`, `acos(x)`, `atan(x)`, `atan2(y, x)` (return `Deg`).
   - Guard all results with `.is_finite()` (never propagate `NaN` or `±Inf` into layout or Skia!).
3. **General Nested Mixed-Unit `CalcExpr` AST (Replacing Affine-Only `MixedLengthCalc`):**
   - If Phase 6A's `MixedLengthCalc` (`pct * basis + px` + `min_px`/`max_px`) cannot represent nested mixed expressions like `min(50% + 10px, calc(100% - 40px))` or `max(20%, 100px)`, upgrade `MixedLengthCalc` (or add a small `Arc<CalcNode>` / compact enum) supporting:
     - `Px(f32)`, `Pct(f32)`, `Add(Box, Box)`, `Sub(Box, Box)`, `Mul(Box, f32)`, `Min(Vec)`, `Max(Vec)`, `Clamp(Box, Box, Box)`, `Abs(Box)`.
   - `CalcArena::resolve(handle, basis)` evaluates the expression tree directly at Taffy `0.16` layout time in nanoseconds!

### 8C.3 Sub-Phase 8C Verification Gate
```bash
cargo check --workspace
cargo test -p j2v-types
cargo test -p j2v-css
cargo test -p j2v-layout
cargo test -p j2v-render
cargo test -p j2v-cli
cargo test --manifest-path tools/j2v-wpt/Cargo.toml
```
Update `docs/plans/css-engine-upgrade/README.md` to check off Phase 8 `[x]`.
