# Phase 6: Taffy `0.16` Upgrade (Mixed-Unit `calc()`), `::before` / `::after` Virtual Nodes, and CSS Logical Properties

**Prerequisites:** Phases 1–5 complete and green.  
**Note on `Cargo.lock`:** Unlike Phases 1–5 (which add zero crates to `Cargo.lock`), **Phase 6 intentionally upgrades `taffy` from `"0.7"` to `"0.16"`** in root `Cargo.toml` to unlock Taffy's native `calc` layout callback (`CalcHandle`) and CSS Flexbox/Grid bug fixes.

**Capabilities Unlocked:**
1. **Mixed-Unit Layout `calc()`:** `width: calc(100% - 48px)`, `height: calc(50% + 12px)`, `left: calc(50% - 200px)`, `padding-left: calc(10% + 8px)`, `margin-top: calc(5% - 4px)`, `gap: calc(2% + 8px)`, and `min()` / `max()` / `clamp()` mixing `%` with `px`/`rem`/`vw`.
2. **`::before` and `::after` Virtual Nodes:** Full CSS generated content (`content: "★ "`, `content: ""`, `content: attr(data-label)`), badges, decorative accent bars, dividers, and quotes synthesized once at load time without breaking `:first-child` / `:nth-child` / `:empty` or duplicating across double-cascade passes.
3. **CSS Logical Properties:** Direction-aware (`direction: ltr` vs `rtl`) `inset`, `inset-inline`, `inset-block`, `margin-inline`, `margin-block`, `padding-inline`, `padding-block`, `inline-size`, `block-size`, `min/max-inline-size`, `min/max-block-size`, `border-inline*`, `border-block*`, logical border radii (`border-start-start-radius`, etc.), and `text-align: start | end`.

---

## Sub-Phase Structure

Because Phase 6 touches three distinct subsystems (`j2v-layout` / Taffy, `j2v-css` pseudo-elements, and `j2v-types` logical properties), execute the three sub-phases **in strict order (6A → 6B → 6C)** and run `cargo test` after each sub-phase before moving to the next.

---

## Sub-Phase 6A: Taffy `0.16` Upgrade & Mixed-Unit `calc()`

### 6A.1 Files to Modify

| File | Change Summary |
| :--- | :--- |
| `Cargo.toml` | Bump `taffy = "0.7"` → `taffy = "0.16"` (default features include `flexbox`, `grid`, `block_layout`, `calc`, `taffy_tree`, `std`; requires Rust 1.85+, workspace runs Rust 1.100+). |
| `crates/j2v-types/src/values.rs` | Add `MixedLengthCalc` (`pct: f32, px: f32` or compact `CalcExpr`) and `Calc(MixedLengthCalc)` variant to `LengthPercentage` and `LengthPercentageAuto`. |
| `crates/j2v-types/src/css_math.rs` | Extend `MathVal` with `MixedPctPx { pct: f32, px: f32 }` (and linear ops `+`, `-`, `* Number`, `/ Number`), plus `parse_mixed_length_calc(input, ctx, em_base) -> Option<MixedLengthCalc>`. |
| `crates/j2v-types/src/computed.rs` | Resolve mixed-unit `calc(...)` on layout length fields (`width`, `height`, `min/max_*`, `flex_basis`, `top`/`right`/`bottom`/`left`, `margin*`, `padding*`, `gap*`, `border*`) into `LengthPercentage::Calc` / `LengthPercentageAuto::Calc`. |
| `crates/j2v-layout/src/converter.rs` | Migrate Taffy `0.7` enum constructors (`Dimension::Length(x)`, `Dimension::Auto`, `LengthPercentage::Percent(p)`, `MinTrackSizingFunction::Fixed(...)`) to Taffy `0.16` compact constructors (`Dimension::length(x)`, `Dimension::auto()`, `LengthPercentage::percent(p)`, `Dimension::calc(handle)`); introduce `CalcArena`. |
| `crates/j2v-layout/src/engine.rs` | Update Taffy `0.16` API usage in `flatten_layout` and unit tests. |
| `crates/j2v-render/src/layout_bridge.rs` | Migrate Taffy `0.16` constructors; pass `CalcArena` during tree build and resolve `CalcHandle` values during layout computation. |

### 6A.2 Exact Taffy `0.7` → `0.16` API Migration Notes (Read Before Editing!)

Taffy `0.16` changed `Dimension`, `LengthPercentage`, `LengthPercentageAuto`, `MinTrackSizingFunction`, and `MaxTrackSizingFunction` from Rust `enum`s into tagged compact structs:

| Taffy `0.7` (Old) | Taffy `0.16` (New) |
| :--- | :--- |
| `tf::Dimension::Auto` | `tf::Dimension::auto()` (or `tf::auto()`) |
| `tf::Dimension::Length(v)` | `tf::Dimension::length(v)` (or `tf::length(v)`) |
| `tf::Dimension::Percent(p)` | `tf::Dimension::percent(p)` (or `tf::percent(p)`) |
| `tf::LengthPercentage::Length(v)` | `tf::LengthPercentage::length(v)` |
| `tf::LengthPercentage::Percent(p)` | `tf::LengthPercentage::percent(p)` |
| `tf::LengthPercentageAuto::Auto` | `tf::LengthPercentageAuto::auto()` |
| `tf::LengthPercentageAuto::Length(v)` | `tf::LengthPercentageAuto::length(v)` |
| `tf::LengthPercentageAuto::Percent(p)` | `tf::LengthPercentageAuto::percent(p)` |
| `matches!(dim, tf::Dimension::Auto)` | `dim.is_auto()` (or `matches!(dim.expand(), tf::ExpandedDimension::Auto)`) |
| `matches!(dim, tf::Dimension::Percent(_))` | `matches!(dim.expand(), tf::ExpandedDimension::Percent(_))` |
| `Min::Fixed(lp)` / `Max::Fixed(lp)` | `Min::length(v)` / `Min::percent(p)` / `Max::length(v)` / `Max::percent(p)` / `Max::fr(f)` |

**CRITICAL — Verify Exact Taffy `0.16` `CalcHandle` & Tree Method After Running `cargo update -p taffy`:**
Before writing the calc bridge, inspect the downloaded Taffy source in Cargo's registry cache:
```bash
TAFFY_DIR=$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -maxdepth 2 -name 'taffy-0.16.*' | head -n1)
grep -n "pub struct CalcHandle\|pub fn " "$TAFFY_DIR/src/style/compact_length.rs" | head -n 40
grep -n "pub fn compute_layout\|resolve_calc_value" "$TAFFY_DIR/src/tree/taffy_tree/tree.rs" | head -n 40
```
- Notice `CalcHandle` in Taffy `0.16` carries **61 usable bits** (the low 3 bits are reserved by `CompactLength` as a tag). Always construct and decode handles using `CalcHandle`'s official constructors/methods (never shift raw pointers manually or use `unsafe`).
- Also check `taffy::Style` in `0.16`: `Style` is now generic over a string type `S: CheapCloneStr = String` (used for named grid areas/lines), so `tf::Style::default()` or `tf::Style::<String>::default()` works cleanly; `TaffyTree<LayoutMeasureContext>` uses `String` by default unless specified.
- **Important `!Send` / `!Sync` note:** Taffy `0.16` `Dimension` / `LengthPercentage` are `!Send` / `!Sync`. Keep `TaffyTree` and `CalcArena` strictly local to `compute_scene_layout_impl` in `crates/j2v-render/src/layout_bridge.rs` (they are NEVER stored in `ComputedSceneLayout` or `SceneLayoutCache`, which store only `HashMap<String, kurbo::Rect>`).

### 6A.3 Representing Mixed-Unit `calc()` Safely in `j2v-types`

1. In `crates/j2v-types/src/values.rs`, define a `Copy`, `Send + Sync` struct for affine mixed-unit expressions (covering 95%+ of real CSS layout calc: `calc(100% - 48px)`, `calc(50% + 2rem)`, `calc((100% - 32px) / 3)`):
   ```rust
   /// A resolved linear combination of containing-block percentage and pixels:
   /// `resolved_px = basis_px * pct + px`.
   ///
   /// Example: `calc(100% - 48px)` => `MixedLengthCalc { pct: 1.0, px: -48.0 }`.
   /// Optional clamping supports `clamp(200px, 50% - 16px, 800px)`.
   #[derive(Debug, Clone, Copy, PartialEq)]
   pub struct MixedLengthCalc {
       pub pct: f32,          // fraction: 100% == 1.0
       pub px: f32,           // pixel offset after em/rem/vw/vh resolution
       pub min_px: Option<f32>,
       pub max_px: Option<f32>,
   }

   impl MixedLengthCalc {
       #[inline]
       pub fn evaluate(self, basis_px: f32) -> f32 {
           let mut v = basis_px * self.pct + self.px;
           if let Some(lo) = self.min_px {
               v = v.max(lo);
           }
           if let Some(hi) = self.max_px {
               v = v.min(hi);
           }
           if v.is_finite() { v } else { 0.0 }
       }
   }
   ```
2. Add `Calc(MixedLengthCalc)` to both `LengthPercentage` and `LengthPercentageAuto`:
   - `LengthPercentage::to_px(&self)` returns `c.px` (or `c.evaluate(0.0)`) as a safe fallback for non-layout callers.
   - `Serialize`: serialize as `"calc(...)"` string (e.g. `calc(100% - 48px)`).
   - `Deserialize`: parse via `parse_length_token` (or defer via `raw_css_decls` in `style_string.rs` — both stay consistent!).
3. In `crates/j2v-types/src/css_math.rs`:
   - Extend `MathVal` with `MixedPctPx { pct: f32, px: f32 }` (with `pct` as raw `0..100` matching `Percent(f32)`):
     - `Percent(a) + Px(b)` → `MixedPctPx { pct: a, px: b }`
     - `Px(b) + Percent(a)` → `MixedPctPx { pct: a, px: b }`
     - `MixedPctPx { pct: p1, px: x1 } +/- MixedPctPx { pct: p2, px: x2 }` → `MixedPctPx { pct: p1 +/- p2, px: x1 +/- x2 }`
     - `MixedPctPx * Number(k)` / `MixedPctPx / Number(k)` → scale both `pct` and `px`.
     - `clamp(Px(lo), MixedPctPx { pct, px }, Px(hi))` → emit `MixedLengthCalc { pct: pct / 100.0, px, min_px: Some(lo), max_px: Some(hi) }`.
   - Export `pub fn eval_mixed_length_calc(input: &str, ctx: &StyleContext, em_base: f32) -> Option<MixedLengthCalc>`.
4. In `crates/j2v-types/src/computed.rs`:
   - When resolving a `raw_css_decls` entry for a layout length property (`width`, `height`, `minWidth`, `maxWidth`, `minHeight`, `maxHeight`, `flexBasis`, `top`, `right`, `bottom`, `left`, `margin*`, `padding*`, `gap*`), if `eval_css_math_in_str` leaves a mixed-unit expression, call `eval_mixed_length_calc(&sub, ctx, own_font_size)` and store `LengthPercentage::Calc(c)` / `LengthPercentageAuto::Calc(c)` directly on `Style`!

### 6A.4 Wiring `CalcArena` into `j2v-layout` and `j2v-render`

1. In `crates/j2v-layout/src/converter.rs`:
   ```rust
   #[derive(Debug, Default)]
   pub struct CalcArena {
       entries: Vec<j2v_types::values::MixedLengthCalc>,
   }

   impl CalcArena {
       pub fn push(&mut self, expr: j2v_types::values::MixedLengthCalc) -> tf::CalcHandle {
           let idx = self.entries.len();
           self.entries.push(expr);
           // Construct CalcHandle from `idx` using Taffy 0.16's verified constructor
           // (e.g., `CalcHandle::from_usize(idx)` or `CalcHandle::new(...)` — verify from taffy source!).
           ...
       }

       pub fn resolve(&self, handle: tf::CalcHandle, basis: f32) -> f32 {
           let idx = /* decode index from handle */;
           self.entries
               .get(idx)
               .map(|expr| expr.evaluate(basis))
               .unwrap_or(0.0)
       }
   }
   ```
   - Add `pub fn convert_style_with_calc(style: &j2v_style::Style, parent_ctx: Option<ParentLayoutContext>, calc_arena: &mut CalcArena) -> tf::Style`.
   - Keep `convert_style` and `convert_style_with_context` as thin wrappers passing a temporary throwaway `CalcArena` (for non-calc unit tests).
   - Map `LengthPercentage::Calc(c)` → `tf::LengthPercentage::calc(calc_arena.push(c))`, `LengthPercentageAuto::Calc(c)` → `tf::LengthPercentageAuto::calc(calc_arena.push(c))` / `tf::Dimension::calc(calc_arena.push(c))`.
2. In `crates/j2v-render/src/layout_bridge.rs`:
   - Allocate `let mut calc_arena = j2v_layout::CalcArena::default();` inside `compute_scene_layout_impl`.
   - Pass `&mut calc_arena` into `build_taffy_node` → `convert_style_with_calc`.
   - Wire `|handle, basis| calc_arena.resolve(handle, basis)` into Taffy's layout computation:
     - If `TaffyTree` exposes a calc-aware compute method in `0.16`, call it directly.
     - Otherwise, add a small `struct CalcTaffyTree<'a, T> { inner: &'a mut tf::TaffyTree<T>, calc: &'a j2v_layout::CalcArena }` in `crates/j2v-layout/src/engine.rs` that forwards `TraversePartialTree`, `LayoutPartialTree` (overriding `resolve_calc_value(&self, val: CalcHandle, basis: f32) -> f32 { self.calc.resolve(val, basis) }`), `LayoutFlexboxContainer`, `LayoutGridContainer`, `LayoutBlockContainer`, and `CacheTree` to `self.inner`, and calls `taffy::compute_root_layout` + `taffy::round_layout`.

### 6A.5 Sub-Phase 6A Verification Gate
```bash
cargo check --workspace
cargo test -p j2v-types
cargo test -p j2v-layout
cargo test -p j2v-render
```
Required tests:
- `calc(100% - 48px)` inside a `1000px` wide container produces exact width `952.0`.
- `calc(50% - 100px)` for `left` on an absolutely positioned child inside an `800px` box produces `x = 300.0`.
- `clamp(200px, 50% - 20px, 400px)` produces `200.0` at parent `300px`, `280.0` at parent `600px`, and `400.0` at parent `1000px`.

---

## Sub-Phase 6B: `::before` and `::after` Virtual Nodes

### 6B.1 Goal
Support CSS generated pseudo-elements (`::before` and `::after`, plus single-colon legacy `:before` / `:after`) for badges, bullet icons, decorative accent stripes, overlay dividers, and quotation marks.

### 6B.2 Files to Modify

| File | Change Summary |
| :--- | :--- |
| `crates/j2v-types/src/style.rs` | Add `pub content: Option<String>` to `Style` (and include in `merge_overlay` / `fill_missing`). |
| `crates/j2v-types/src/style_string.rs` | Add `"content"` arm in `apply_declaration_checked`. |
| `crates/j2v-types/src/validator/fuzzy.rs` | Add `"content"` to `KNOWN_CSS_PROPERTIES`. |
| `crates/j2v-css/src/selector.rs` | Add `pub pseudo: Option<PseudoTarget>` (`Before` / `After`) to `CompiledSelector`; allow `PseudoElement::Before` and `PseudoElement::After` instead of skipping them with a warning; still skip unsupported pseudo-elements (`::first-line`, `::first-letter`, `::marker`, etc.) with diagnostics. |
| `crates/j2v-css/src/dom.rs` | Skip any synthetic node where `node.attrs.get("_pseudo").is_some()` when building `DomArena` so re-running cascade never matches or duplicates pseudo-nodes and `:first-child`/`:last-child`/`:nth-child`/`:empty` always see only real author nodes! |
| `crates/j2v-css/src/cascade.rs` | Partition rules into normal rules (`pseudo == None`), `::before` rules, and `::after` rules; after matching real nodes, synthesize virtual child `Node`s at index `0` (`::before`) and `children.len()` (`::after`) when `content` is present and not `"none"`/`"normal"`. |

### 6B.3 Exact Specification Rules & Pitfall Guards

1. **When to synthesize a pseudo-element node (CSS Content 3 spec):**
   - Synthesize ONLY if the cascaded style for `::before` (or `::after`) declares `content: Some(raw)` where `raw` (trimmed, case-insensitive) is NOT `"none"` and NOT `"normal"`.
   - Supported `content` expressions:
     - Quoted string literal: `"★ "`, `""` (empty string — very common for decorative accent bars and dots!), `'—'` (handle CSS escapes `\"`, `\'`, `\\`, `\a` newline).
     - `attr(name)`: look up `name` in the originating node's `DomNodeData.attrs` (so `content: attr(data-badge)` works!).
     - Space-separated concatenation of strings and `attr(...)` tokens (e.g. `content: "[" attr(data-index) "] "`).
   - Do NOT synthesize `::before`/`::after` on replaced/void media tags that cannot host DOM children (`img`, `image`, `video`, `svg`, `qrcode`, `chart`, `lottie`, `skottie`, `3d`, `particles`, `waveform`, `narrator`, `camera`, `cursor`, `presenter`). Emit no panic — simply skip synthesis for replaced tags.
2. **Idempotency Guard (CRITICAL!):**
   - Remember `project_load.rs` calls `apply_project_stylesheets(&mut project)` AND `j2v-timeline/src/resolver.rs` calls `apply_sheets_to_nodes(&mut scene_nodes, compiled)` a second time!
   - Tag every synthesized node with:
     ```rust
     attrs.insert("_pseudo".to_string(), serde_json::Value::String("before".to_string())); // or "after"
     ```
   - Before inserting a `::before` (or `::after`) child on `node`, check if `node.children` already has a child with `attrs.get("_pseudo") == Some("before")` (or `"after"`). If it already exists, merge into that existing pseudo-node (with `fill_missing` / `merge_overlay`) instead of pushing a duplicate!
3. **Virtual Node Structure:**
   - `tag`: `"span"` (if non-empty text content) or `"div"` (if `content: ""` empty decorative box).
   - `id`: `node.id.as_deref().map(|id| format!("{id}::__before"))` (or `None` if parent has no `id`, avoiding collisions with user IDs).
   - `start` / `duration` / `end` / `trigger_by`: `None` (inherits the originating parent's active timeline window automatically in `j2v-timeline`!).
   - `content`: `Some(resolved_text)` (when non-empty; `None` when empty `""` so Taffy sizes it from explicit `width`/`height` rather than an empty text line!).
   - `style`: `Some(pseudo_style)` (with `pseudo_style.content = None` cleared so it doesn't clutter JSON).
4. **Selector Ordering Invariant:**
   - Match ALL normal rules, `::before` rules, and `::after` rules against the **original** `DomArena` (before inserting any synthetic children).
   - Then mutate `node.children` in Pass 2: insert `::before` at index `0` and push `::after` at the end.
   - Because `compute_node_styles_with_theme` runs AFTER `apply_sheets_to_nodes`, the synthesized `::before` and `::after` children automatically inherit parent `color`, `fontSize`, `fontFamily`, and `--*` custom properties — AND can use `var(--accent)` and `calc(...)`!
5. **Originating Selector Matching (`parcel_selectors`):**
   - When compiling `.card::before`, strip the trailing `::before` / `::after` component when storing `raw` (so `raw` is `".card"` and `pseudo: Some(PseudoTarget::Before)`), while keeping the **full specificity** (remember `::before` adds `(0, 0, 1)` to specificity!).
   - Verify `.card:first-child::before` compiles with `raw = ".card:first-child"`, `pseudo = Some(PseudoTarget::Before)`, and specificity including the pseudo-element.

### 6B.4 Sub-Phase 6B Verification Gate
```bash
cargo check --workspace
cargo test -p j2v-css
cargo test -p j2v-timeline
cargo test -p j2v-render
```
Required tests:
- `.badge::before { content: "★ "; color: #f97316; }` inserts a `span` child at index `0` with `content == Some("★ ")` and orange color.
- `.card::after { content: ""; position: absolute; width: 4px; height: 100%; background-color: #2563eb; }` inserts a decorative `div` child at the end with `content == None`.
- `.tag::before { content: attr(data-prefix); }` resolves `data-prefix` from parent `attrs`.
- `.item:first-child { color: red; } .item::before { content: "•"; }` — `:first-child` still matches only the first real `.item` and NEVER matches the synthesized `::before` node.
- Calling `apply_project_stylesheets` twice produces **exactly one** `::before` and **one** `::after` child (zero duplication!).

---

## Sub-Phase 6C: CSS Logical Properties

### 6C.1 Goal
Support standard CSS Logical Properties Level 1 (`inset`, `margin-inline`, `margin-block`, `padding-inline`, `padding-block`, `inline-size`, `block-size`, logical `border-*`, logical `border-*-radius`, and `text-align: start | end`), resolving `inline-start` / `inline-end` dynamically against the node's inherited `direction` (`ltr` vs `rtl`) during `compute_node_styles_with_theme`.

### 6C.2 Supported Logical Property Matrix (Horizontal Writing Mode)

| CSS Logical Property | Maps to (LTR) | Maps to (RTL) |
| :--- | :--- | :--- |
| `inline-size` / `min-inline-size` / `max-inline-size` | `width` / `min-width` / `max-width` | `width` / `min-width` / `max-width` |
| `block-size` / `min-block-size` / `max-block-size` | `height` / `min-height` / `max-height` | `height` / `min-height` / `max-height` |
| `inset` (`1..4` values) | `top`, `right`, `bottom`, `left` | `top`, `right`, `bottom`, `left` |
| `inset-block` (`1..2` values) / `inset-block-start` / `inset-block-end` | `top`, `bottom` | `top`, `bottom` |
| `inset-inline` (`1..2` values) / `inset-inline-start` / `inset-inline-end` | `left`, `right` | `right`, `left` |
| `margin-block` (`1..2` values) / `margin-block-start` / `margin-block-end` | `margin-top`, `margin-bottom` | `margin-top`, `margin-bottom` |
| `margin-inline` (`1..2` values) / `margin-inline-start` / `margin-inline-end` | `margin-left`, `margin-right` | `margin-right`, `margin-left` |
| `padding-block` (`1..2` values) / `padding-block-start` / `padding-block-end` | `padding-top`, `padding-bottom` | `padding-top`, `padding-bottom` |
| `padding-inline` (`1..2` values) / `padding-inline-start` / `padding-inline-end` | `padding-left`, `padding-right` | `padding-right`, `padding-left` |
| `border-block` / `border-block-start` / `border-block-end` (plus `-width`/`-style`/`-color`) | `border-top*`, `border-bottom*` | `border-top*`, `border-bottom*` |
| `border-inline` / `border-inline-start` / `border-inline-end` (plus `-width`/`-style`/`-color`) | `border-left*`, `border-right*` | `border-right*`, `border-left*` |
| `border-start-start-radius` / `border-start-end-radius` | `border-top-left-radius` / `border-top-right-radius` | `border-top-right-radius` / `border-top-left-radius` |
| `border-end-start-radius` / `border-end-end-radius` | `border-bottom-left-radius` / `border-bottom-right-radius` | `border-bottom-right-radius` / `border-bottom-left-radius` |
| `text-align: start` / `text-align: end` | `TextAlign::Left` / `TextAlign::Right` | `TextAlign::Right` / `TextAlign::Left` |

### 6C.3 Clean Implementation Strategy (No `Style` Struct Bloat!)

Do **NOT** add 30 redundant logical `Option<...>` fields to `Style`! Split cleanly into two groups:

1. **Direction-independent logical properties** (same in LTR and RTL — expand immediately in `j2v-types/src/style_string.rs` `apply_declaration_checked` AND `j2v-types/src/style_string.rs` `deserialize_style_opt`):
   - `inline-size` → `width`, `min-inline-size` → `min_width`, `max-inline-size` → `max_width`
   - `block-size` → `height`, `min-block-size` → `min_height`, `max-block-size` → `max_height`
   - `inset` (1, 2, 3, or 4 tokens) → `top`, `right`, `bottom`, `left`
   - `inset-block` (1 or 2 tokens), `inset-block-start` → `top`, `inset-block-end` → `bottom`
   - `margin-block` (1 or 2 tokens), `margin-block-start` → `margin_top`, `margin-block-end` → `margin_bottom`
   - `padding-block` (1 or 2 tokens), `padding-block-start` → `padding_top`, `padding-block-end` → `padding_bottom`
   - `border-block`, `border-block-start*` → `border_top*`, `border-block-end*` → `border_bottom*`
   - Also check `margin: "10px 20px"` (2/3/4-value box shorthand) if not already expanded — ensure `margin-inline: 16px` (1-value) sets both `margin_left` and `margin_right`!

2. **Direction-dependent logical properties** (depend on inherited `direction: ltr | rtl` — store in `Style.raw_css_decls` at parse time and resolve inside `compute_one_node` in `crates/j2v-types/src/computed.rs` right after computing effective `direction`!):
   - Add `Start` and `End` variants to `TextAlign` (`crates/j2v-types/src/style.rs`), and resolve `TextAlign::Start` → `Left`/`Right` and `TextAlign::End` → `Right`/`Left` inside `compute_one_node` using effective `direction` (so `j2v-render/src/text.rs` only ever sees `Left`/`Right`/`Center`/`Justify`, or also map `Start`/`End` safely in `j2v-render` as a defensive fallback).
   - Route `inset-inline`, `inset-inline-start`, `inset-inline-end`, `margin-inline`, `margin-inline-start`, `margin-inline-end`, `padding-inline`, `padding-inline-start`, `padding-inline-end`, `border-inline*`, and `border-{start,end}-{start,end}-radius` into `Style.raw_css_decls` (with `var()` + `calc()` already handled by Phase 3!).
   - Inside `compute_one_node` (right after resolving `direction = style.direction.or(parent.direction).unwrap_or(Direction::Ltr)`):
     - Rewrite each logical key in `raw_css_decls` to its physical counterpart (`left`/`right`, `top-left`/`top-right`, etc.) based on `is_rtl = matches!(direction, Direction::Rtl)`.
     - Apply with `apply_declaration` (respecting `fill_missing` vs overwrite: only overwrite if physical side wasn't explicitly declared later — or track physical sides set on the same node).
     - Notice: for `margin-inline: 16px 24px`, token 1 is `inline-start` (`left` in LTR, `right` in RTL) and token 2 is `inline-end` (`right` in LTR, `left` in RTL); for 1-value `margin-inline: 16px`, both sides receive `16px`.

3. **Validator Updates (`crates/j2v-types/src/validator/fuzzy.rs` & `style.rs`):**
   - Register the camelCase names of all supported logical properties in `KNOWN_CSS_PROPERTIES` (`inset`, `insetBlock`, `insetBlockStart`, `insetBlockEnd`, `insetInline`, `insetInlineStart`, `insetInlineEnd`, `inlineSize`, `blockSize`, `minInlineSize`, `maxInlineSize`, `minBlockSize`, `maxBlockSize`, `marginBlock`, `marginBlockStart`, `marginBlockEnd`, `marginInline`, `marginInlineStart`, `marginInlineEnd`, `paddingBlock`, `paddingBlockStart`, `paddingBlockEnd`, `paddingInline`, `paddingInlineStart`, `paddingInlineEnd`, `borderBlock`, `borderBlockStart`, `borderBlockEnd`, `borderInline`, `borderInlineStart`, `borderInlineEnd`, `borderStartStartRadius`, `borderStartEndRadius`, `borderEndStartRadius`, `borderEndEndRadius`).
   - Ensure `j2v-css/src/declarations.rs` does NOT warn on any of these properties when LightningCSS parses them.

### 6C.4 Sub-Phase 6C Verification Gate
```bash
cargo check --workspace
cargo test -p j2v-types
cargo test -p j2v-css
cargo test -p j2v-layout
cargo test -p j2v-render
cargo test -p j2v-cli
```
Required tests:
- LTR node with `margin-inline: 10px 30px; padding-block: 8px 16px; inset: 4px;` → `margin_left == 10`, `margin_right == 30`, `padding_top == 8`, `padding_bottom == 16`, `top/right/bottom/left == 4`.
- RTL parent (`direction: rtl`) with child declaring `padding-inline-start: 24px; border-inline-start: 4px solid #2563eb; border-start-start-radius: 12px; text-align: start;` → child resolves `padding_right == 24`, `border_right_width == 4`, `border_top_right_radius == 12`, `text_align == Right`.
- Logical property combined with `var()` and mixed `calc()`: `inline-size: calc(100% - var(--gutter))` resolves cleanly through `CalcArena` in Taffy `0.16`.

---

## Final Phase 6 Docs, Skills & Self-Check

1. Update `docs/reference/css-styles.md` and `docs/agent/css-styles.md` with:
   - Mixed-unit `calc()` / `clamp()` support (`calc(100% - 48px)`)
   - `::before` and `::after` pseudo-elements (`content`, `attr(...)`, replaced-element exclusions)
   - CSS Logical Properties & RTL-aware `text-align: start | end`
2. Sync skills and verify everything:
   ```bash
   cargo build -p j2v-cli
   ./target/debug/j2v skill install --skill all --force
   python3 scripts/check-docs.py
   cargo test --workspace
   bash scripts/selfcheck.sh
   ```
3. Mark Phase 6 `[x]` in `docs/plans/css-engine-upgrade/README.md`.
