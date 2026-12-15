# Phase 3: Existing Bug Fixes — Typography & `@keyframes` Animation Interpolation

**Prerequisites:** Phase 2 complete and green.  
**Goal:** Fix the remaining standard-CSS `engine_bug` clusters in typography (`font-*`, `text-*`, `line-*`, `vertical-align`, `baseline-shift`, `content`) AND fix the high-impact `j2v-animation` interpolation bugs (`filter`/`backdrop-filter` identity, pairwise `transform`, `background-size`, `text-decoration-thickness`, `box-shadow`, `clip-path`).

---

## 1. Part A — Typography Bug Fixes (`j2v-types`, `j2v-css`, `j2v-render`)

### 1.1 `font-family`, `font-style`, `font-weight`, `font-size`
- **Files:** `crates/j2v-types/src/style.rs`, `crates/j2v-types/src/style_string.rs`, `crates/j2v-types/src/computed.rs`, `crates/j2v-render/src/text.rs`
- **Fix:**
  - **`font-family`:** Reject invalid unquoted CSS-wide keywords or digits-starting tokens (`font-family: 123px`, unquoted `initial`/`default` inside a family list), preserve valid quoted family names (`"21st Century", fantasy`) without mangling internal quotes.
  - **`font-style`:** Support `oblique <angle>` (`oblique 14deg`, `oblique -10deg`, `oblique calc(...)`, clamped to `[-90deg, 90deg]` with `14deg` default) in `FontStyle` enum (`Normal`, `Italic`, `Oblique(Option<f32>)`, preserving serde `"oblique"` compatibility) and apply slant in Skia `text.rs`.
  - **`font-weight`:** Support `calc()` / `sign()` math expressions resolving to `[1, 1000]` (clamped per CSS Fonts 4) and relative `bolder` / `lighter` computed-value step table against parent weight (`100..900`).
  - **`font-size`:** Clamp negative `calc()` results (`calc(10px - 0.5em)` → `2px`, `calc(10px - 2em)` → `0px`) and resolve `smaller`/`larger` and absolute keywords (`xx-small`..`xxx-large`).

### 1.2 `font-feature-settings` & `font-variant-numeric`
- **Files:** `crates/j2v-types/src/style.rs`, `crates/j2v-types/src/style_string.rs`, `crates/j2v-render/src/text.rs`
- **Fix:**
  - **`font-feature-settings`:** Validate OpenType 4-ASCII-character quoted tags (`"tnum"`, `"liga" 0`, `"smcp" on`, comma-separated) and `normal`; reject non-4-char tags, unquoted tags, negative numbers, or garbage tokens.
  - **`font-variant-numeric`:** Support multi-keyword combinations per CSS Fonts 4 (`oldstyle-nums tabular-nums diagonal-fractions slashed-zero ordinal`) — store as a compact bitflags/struct or normalized multi-token value while keeping single-keyword JSON serde (`"tabular-nums"`) 100% compatible, and forward all active OpenType tags (`onum`, `lnum`, `tnum`, `pnum`, `frac`, `afrc`, `ordn`, `zero`) to `SkParagraph` in `text.rs`!

### 1.3 `line-height`, `text-wrap`, `text-decoration`, `line-clamp`, `vertical-align`, `baseline-shift`, `content`
- **Files:** `crates/j2v-types/src/style_string.rs`, `crates/j2v-types/src/computed.rs`, `crates/j2v-css/src/declarations.rs`
- **Fix:**
  - **`line-height` & `text-wrap`:** Materialize/serialize canonical initial values (`"normal"` / `"wrap"`) cleanly in inheritance checks and fix `line-height` unitless multiplier vs `<length-percentage>` computed resolution.
  - **`text-decoration`:** Parse full CSS Text Decoration 3 shorthand (`<line> || <style> || <color> || <thickness>` including `from-font` thickness and multiple lines `underline overline`), decomposing into `text_decoration`, `text_decoration_style`, `text_decoration_color`, `text_decoration_thickness`.
  - **`line-clamp`:** Reject `0` and negative integers (`line-clamp: 0` is invalid; minimum integer is `1`).
  - **`vertical-align` & `baseline-shift`:** Support length/percentage values (`vertical-align: 0`, `vertical-align: 10px`, `vertical-align: 50%`, `baseline-shift: calc(...)`) in addition to alignment keywords.
  - **`content`:** Reject invalid unquoted non-keyword tokens (`content: foo`, `content: 10px`) while accepting `normal`, `none`, quoted strings, `attr(...)`, and `counter(...)` (prepared for Phase 8).

---

## 2. Part B — Animation Interpolation Bug Fixes (`crates/j2v-animation`)

Closes nearly all standard-CSS entries among the **45** `j2v-animation` `engine_bug` xfails:

### 2.1 `filter` & `backdrop-filter` Identity Interpolation (20 cases!)
- **Files:** `crates/j2v-animation/src/css_keyframes.rs` (and filter interpolation helper)
- **Fix:**
  - Per CSS Filter Effects 1: when interpolating between a filter list and `none`, pad the shorter list with each missing filter function's **initial/identity value** (`blur(0px)`, `brightness(1)`, `contrast(1)`, `saturate(1)`, `opacity(1)`, `grayscale(0)`, `invert(0)`, `sepia(0)`, `hue-rotate(0deg)`, `drop-shadow(0px 0px 0px transparent)`).
  - Support omitted default arguments (`brightness()` ≡ `brightness(1)`, `grayscale()` ≡ `grayscale(1)`, `blur()` ≡ `blur(0px)`, `hue-rotate()` ≡ `hue-rotate(0deg)`).

### 2.2 `transform` Pairwise Function Interpolation & 3D Matrix Fallback (14 cases!)
- **Files:** `crates/j2v-animation/src/css_keyframes.rs`, `crates/j2v-animation/src/transform.rs`
- **Fix:**
  - Per CSS Transforms 2 §2.3:
    1. Interpolate matching prefix functions pairwise (`translateX` ↔ `translateX`, `translateX` ↔ `translateY` via derived `translate(x, y)`, `scaleX` ↔ `scaleY` via `scale(x, y)`, `rotateX`/`rotateY`/`rotate3d` with matching axis).
    2. Only decompose the remaining mismatched suffix into a 2D/3D matrix (`matrix(...)` / `matrix3d(...)`) using standard W3C polar/quaternion decomposition (preserving multi-turn rotation angles like `rotate(0deg) -> rotate(720deg)` on matching prefixes instead of collapsing mod `360deg`!).

### 2.3 `background-size`, `text-decoration-thickness`, `box-shadow`, `clip-path`, `display` Discrete Step (10 cases)
- **Files:** `crates/j2v-animation/src/css_keyframes.rs`
- **Fix:**
  - **`background-size`:** Interpolate 1-value and 2-value length/percentage pairs (`0px 0px -> 80px 80px`, `0px -> 80px` with implicit `auto`).
  - **`text-decoration-thickness`:** Interpolate `<length-percentage>` (`16px -> 0%` via `calc(...)` or resolved length).
  - **`box-shadow`:** Parse CSS Color 4 colors (`color(srgb ...)`) inside shadow tokens during interpolation.
  - **`clip-path`:** Interpolate matching shapes (`circle(...) -> circle(...)` with normalized `<position>`, `inset`, `ellipse`, `polygon` with equal vertex counts) and fall back to discrete 50% flip for mismatched shapes (`circle -> inset`).
  - **`display`:** Discrete interpolation per CSS Display 4 (`none` stays visible across `(0, 1)` during `flex -> none` / `none -> flex` — switches at `t = 1` or `t = 0` rather than `0.5`).

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
python3 scripts/import-wpt-properties.py --audit-coverage
python3 scripts/check-docs.py
```
- Confirm `j2v-animation` `engine_bug` count drops from `45` toward near-zero (only draft `stretch()` / `polygon(round ...)` reclassified cleanly if draft).
- Confirm `j2v-css` `engine_bug` count drops substantially across typography.
