# Phase 9: Block Layout, Cross-Node Inline Formatting Context & Paint Parity

**Prerequisites:** Phases 1–8 complete and green (specifically requires Taffy `0.16` from Phase 6A).

**Goal:** Close the final layout and paint gaps relative to Kitesurf (`Blitz + Taffy + Parley`):
1. **Sub-Phase 9A:** True CSS Block layout (`display: block`, `flow-root`, `contents`) via Taffy `0.16` + viewport-anchored `position: fixed`.
2. **Sub-Phase 9B:** Cross-node CSS Inline Formatting Context (IFC) for `display: inline` and `display: inline-block` sibling children lowered into Skia `SkParagraph` (`push_style` + `add_placeholder`).
3. **Sub-Phase 9C:** Multi-layer comma-separated `background-image` stacks + `repeating-linear-gradient()`, `repeating-radial-gradient()`, and `repeating-conic-gradient()`.

---

## Sub-Phase 9A: CSS Block Layout, `display: contents`, and `position: fixed`

### 9A.1 Files to Modify
- `crates/j2v-types/src/style.rs` (`Display`, `Position`)
- `crates/j2v-types/src/style_string.rs`
- `crates/j2v-layout/src/converter.rs`
- `crates/j2v-render/src/layout_bridge.rs`
- `crates/j2v-render/src/painter.rs`

### 9A.2 Exact Specification & Backwards-Compatibility Guard

1. **Extend `Display` and `Position` in `crates/j2v-types/src/style.rs`:**
   ```rust
   #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(rename_all = "kebab-case")]
   pub enum Display {
       Flex,
       Grid,
       None,
       Block,
       #[serde(alias = "flowRoot")]
       FlowRoot,
       Inline,
       #[serde(alias = "inlineBlock")]
       InlineBlock,
       Contents,
   }

   #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
   #[serde(rename_all = "lowercase")]
   pub enum Position {
       Static,
       Relative,
       Absolute,
       Fixed,
       Sticky, // treated like Relative in offline non-scrolling video frames
   }
   ```
2. **Taffy `0.16` Block Layout (`crates/j2v-layout/src/converter.rs`):**
   - **CRITICAL BACKWARDS-COMPATIBILITY RULE:** Historically in J2V, an explicit `display: block` OR an omitted `display: None` mapped to `tf::Display::Flex` with `FlexDirection::Column`. Existing J2V `examples/*.json` scenes often rely on `div` without `display` behaving like a vertical flex column (e.g. `alignItems: center`, `justifyContent: center`, `gap: 16`).
   - Therefore:
     - `Some(Display::Block) | Some(Display::FlowRoot)` → map to **`tf::Display::Block`** IF `flex_direction`, `justify_content`, `align_items`, `gap`, `row_gap`, and `column_gap` are ALL `None`; otherwise keep `tf::Display::Flex` (column) so existing flex-authored J2V blocks never break!
     - `None` (unspecified `display`) → keep `tf::Display::Flex` (column) for full backwards compatibility with all existing J2V scenes; in WPT HTML (`tools/j2v-wpt/src/html_to_j2v.rs`), the HTML UA stylesheet explicitly sets `div, p, h1, h2, h3, h4, h5, h6, section, article, main, header, footer, ul, ol, li, body { display: block; }` so WPT block tests exercise real Taffy `Display::Block` (auto width fill, vertical margin collapsing, `margin: 0 auto` centering)!
3. **`display: contents` (`crates/j2v-render/src/layout_bridge.rs` & `painter.rs`):**
   - In `layout_bridge.rs` (`build_taffy_node`): when a node has `display == Some(Display::Contents)`, do **NOT** create a Taffy box for it; recursively collect and splice its children's Taffy `NodeId`s directly into the parent's child list!
   - In `painter.rs`: when painting a `display: contents` node, skip box decoration (background, border, shadow, clip) and paint only its children (preserving inherited styles already computed during `compute_node_styles`).
4. **`position: fixed` (`crates/j2v-render/src/layout_bridge.rs`):**
   - In `compute_scene_layout_impl`: collect any descendant node with `position == Some(Position::Fixed)` into a `fixed_nodes` list, omit it from its parent's Taffy child list, and attach it directly to the viewport `root_node` with `tf::Position::Absolute` so `top`/`right`/`bottom`/`left` and `%` sizes resolve against the `width × height` video canvas!

### 9A.3 Sub-Phase 9A Verification Gate
```bash
cargo check --workspace
cargo test -p j2v-types
cargo test -p j2v-layout
cargo test -p j2v-render
bash scripts/selfcheck.sh
```
Required tests:
- `display: block` child with `width: 200px; margin-left: auto; margin-right: auto;` centers horizontally inside an `800px` parent (`x = 300.0`).
- Adjacent `display: block` siblings with `margin-bottom: 20px` and `margin-top: 30px` collapse margins to `30px` (not `50px`).
- `display: contents` wrapper inside a `display: flex; flex-direction: row` container lets its grandchildren participate directly as flex items.
- `position: fixed; right: 20px; bottom: 20px; width: 100px; height: 40px;` nested inside an offset parent resolves at `(viewport_w - 120, viewport_h - 60)`.

---

## Sub-Phase 9B: Cross-Node Inline Formatting Context (IFC) via `SkParagraph`

### 9B.1 Goal
Currently J2V supports inline rich spans inside a single node's `content` string (`"Hello <span color=\"#fff\">world</span>"`), but sibling child nodes with `display: inline` / `display: inline-block` stack as separate Taffy boxes instead of flowing inline on the same line and wrapping together.

### 9B.2 Architecture (Leveraging Existing `SkParagraph` Engine in `crates/j2v-render/src/text.rs`)
1. **Detecting an Inline Formatting Context (`is_inline_formatting_container`):**
   - A container (`div`, `p`, `h1`–`h6`, etc. with `display` NOT `flex` and NOT `grid`) establishes an IFC when it has non-empty `children` AND every non-`display: none` child is inline-level:
     - `style.display` is `Some(Display::Inline)` or `Some(Display::InlineBlock)`, OR
     - `style.display` is `None` AND `child.tag` is an HTML inline tag (`"span"`, `"strong"`, `"b"`, `"em"`, `"i"`, `"u"`, `"s"`, `"code"`, `"kbd"`, `"mark"`, `"small"`, `"sub"`, `"sup"`, `"a"`, `"label"`).
   - *(Mixed block + inline children: group contiguous inline runs into anonymous inline blocks, or treat pure-inline containers first and add anonymous block splitting cleanly in `layout_bridge.rs`.)*
2. **Building One Shared `SkParagraph` for the Inline Run:**
   - Add `InlineRunItem` in `crates/j2v-render/src/text.rs`:
     ```rust
     #[derive(Clone)]
     pub enum InlineRunItem {
         TextSpan {
             text: String,
             font_family: String,
             font_size: f32,
             font_weight: u16,
             font_style: Option<j2v_types::style::FontStyle>,
             color: skia_safe::Color4f,
             background_color: Option<skia_safe::Color4f>,
             text_decoration: Option<j2v_types::style::TextDecoration>,
             letter_spacing: Option<f32>,
             word_spacing: Option<f32>,
             baseline_shift: Option<f32>,
         },
         InlineBlock {
             node_key: String,
             width: f32,
             height: f32,
             baseline_offset: f32,
         },
     }
     ```
   - Build the paragraph under `fonts::font_lock` (preserving `AGENTS.md` Invariant #3!):
     - For `TextSpan`: `builder.push_style(&span_style); builder.add_text(&text); builder.pop();`.
     - For `InlineBlock`: pre-measure the child subtree with Taffy (using container's definite width as available max-width), then call `builder.add_placeholder(&PlaceholderStyle::new(w, h, PlaceholderAlignment::Baseline, TextBaseline::Alphabetic, baseline_offset))`.
3. **Layout & Painting Integration (`layout_bridge.rs` & `painter.rs`):**
   - During `compute_scene_layout_impl`, an IFC container becomes a single Taffy leaf with a `LayoutMeasureContext::inline_run(items)` measure callback:
     - Layouts the `SkParagraph` at `available_space.width`, returns `(paragraph.max_intrinsic_width().min(max_w), paragraph.height())`.
     - After Taffy finalizes the container's `kurbo::Rect`, extract placeholder rects via `paragraph.get_rects_for_placeholders()` and store each `InlineBlock` child's resolved `kurbo::Rect` (offset by container origin) into `ComputedSceneLayout`!
   - During `paint_node_with_keyframes` in `painter.rs`:
     - Paint the container's box decoration, draw the cached `SkParagraph` for the inline text runs, and paint each `InlineBlock` child at its placeholder `kurbo::Rect` (with full support for borders, shadows, animations, and nested children inside the inline-block!).

### 9B.3 Sub-Phase 9B Verification Gate
```bash
cargo check --workspace
cargo test -p j2v-render
cargo test -p j2v-layout
```
Required tests (add to `crates/j2v-render/tests/`):
- `<p>` containing three `<span>` children (`"Hello "`, `"bold"`, `" world"`) flows on a single horizontal line and wraps cleanly when container width is `120px`.
- `<p>` containing text + an `inline-block` pill (`width: 60px; height: 24px; background-color: #2563eb`) + trailing text renders the pill inline between the two text runs at the exact placeholder `Rect`.
- `sendcheck.rs` and `parallel_render.rs` stay green (no font-lock deadlocks or `!Send` leaks).

---

## Sub-Phase 9C: Multi-Layer Backgrounds & Repeating Gradients

### 9C.1 Files to Modify
- `crates/j2v-render/src/gradient.rs`
- `crates/j2v-render/src/background.rs`
- `crates/j2v-render/src/shapes.rs`

### 9C.2 Step-by-Step Implementation

#### 1. Repeating Gradients (`crates/j2v-render/src/gradient.rs`)
- Add `repeating: bool` field to `GradientSpec::Linear`, `GradientSpec::Radial`, and `GradientSpec::Conic` (default `false`).
- In `parse_gradient`:
  - Recognize `repeating-linear-gradient(`, `repeating-radial-gradient(`, and `repeating-conic-gradient(`.
  - When `repeating == true`:
    - Resolve stop positions (including `px` lengths converted to fractions of the gradient line length!).
    - Compute `[first_pos, last_pos]` span; if `last_pos > first_pos + 1e-5`, shift gradient endpoints (`p0`, `p1` for linear; radius for radial; start/end angles for conic) to `[first_pos, last_pos]`, re-normalize stops to `[0.0, 1.0]`, and pass `TileMode::Repeat` to Skia's gradient shader constructor!
    - Guard zero-span (`last_pos <= first_pos`) by falling back to a solid fill of the last stop color (per CSS Images 3 spec — never panic or divide by zero!).

#### 2. Multi-Layer `background-image` Stacks (`crates/j2v-render/src/background.rs` & `shapes.rs`)
- Add helper `split_background_layers(s: &str) -> Vec<&str>` splitting on top-level commas outside parentheses and quotes (so commas inside `linear-gradient(90deg, red, blue)` or `rgba(0, 0, 0, 0.5)` are NEVER split!).
- In `shapes.rs` (`render_box_decoration`) and `background.rs`:
  - Split `background_image` (or `background` when containing multiple top-level comma layers) into `layers: Vec<&str>`.
  - Also split `background_size`, `background_position`, `background_repeat` by top-level commas (cycling with `idx % list.len()` per CSS Backgrounds 3!).
  - Paint `background_color` first (bottom-most).
  - Iterate `layers.iter().enumerate().rev()` (**back-to-front**: last CSS layer paints first, first CSS layer paints on top!).
  - For each layer:
    - If `parse_gradient(layer)` succeeds → build gradient shader (honoring per-layer `background_size` / `background_position` / `background_repeat`!) and paint.
    - Else if `extract_image_url(Some(layer), None)` succeeds → paint via `render_background_texture`.
    - Else if `is_procedural_pattern(layer)` → paint procedural texture.

### 9C.3 Sub-Phase 9C Verification Gate
- Unit tests in `crates/j2v-render/src/gradient.rs` for `repeating-linear-gradient(45deg, #000 0px, #000 10px, #fff 10px, #fff 20px)` and zero-span safety.
- Render pixel test verifying a two-layer `background-image: linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5)), linear-gradient(#0000ff, #0000ff)` blends red over blue into purple (`R > 100 && B > 100`).

---

## Final Phase 9 Docs, Skills, WPT Baseline & Full Self-Check

1. Update `docs/reference/css-styles.md` and `docs/agent/css-styles.md` to document:
   - CSS-wide keywords (`inherit`, `initial`, `unset`, `revert`, `revert-layer`, `all`)
   - `:has()`, `:nth-child(An+B of S)`, `@property`, `@container`
   - Full CSS Values 4 units (`pt`, `cm`, `mm`, `in`, `ch`, `ex`, `lh`, `rlh`) and math functions
   - `display: block`, `flow-root`, `contents`, `inline`, `inline-block`, `position: fixed`
   - Multi-layer `background-image` and `repeating-*-gradient()`
2. Sync skills, update WPT baseline, and run full verification:
   ```bash
   cargo build -p j2v-cli
   ./target/debug/j2v skill install --skill all --force
   python3 scripts/check-docs.py
   cargo test --workspace
   cargo test --manifest-path tools/j2v-wpt/Cargo.toml
   bash scripts/selfcheck.sh
   ```
3. Mark Phase 9 `[x]` in `docs/plans/css-engine-upgrade/README.md`.
