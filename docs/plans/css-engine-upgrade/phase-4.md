# Phase 4: Expanded `@keyframes` Animations, `:root` `var()` in Keyframes & `animation-composition`

**Prerequisites:** Phase 3 complete and green.  
**Goal:** Upgrade J2V's deterministic CSS Animations engine (`crates/j2v-animation/src/css_animation.rs`) so authors can:
1. Use `:root` CSS custom properties (`var(--glow)`) and math functions (`calc()`, `clamp()`) inside `@keyframes` stops.
2. Animate a much broader set of already-rendered Skia paint properties (directional borders, text stroke, text shadow, text decoration color/thickness, word spacing, background/mask position & size, discrete `visibility` / `mix-blend-mode` / `border-style`).
3. Control multi-animation transform stacking via `animation-composition` (`replace` vs `add`) without regressing existing layered animations or allocating on the transform/opacity hot path.

---

## 1. Files to Modify

| File | Change Summary |
| :--- | :--- |
| `crates/j2v-types/src/computed.rs` | Add `StyleContext::resolve_keyframe_style_with_vars(&self, style: &mut Style, root_vars: &BTreeMap<String, String>)` (keep `resolve_keyframe_style` as a thin wrapper passing an empty map). |
| `crates/j2v-timeline/src/resolver.rs` | Pass `&root_vars` from `compiled_sheets.root_custom_properties` into `style_context.resolve_keyframe_style_with_vars(&mut stop.style, &root_vars)` (lines ~1025–1029). |
| `crates/j2v-types/src/style.rs` | Add `animation_composition: Option<String>` (`alias = "animation-composition"`), include in `Style::merge_overlay` / `fill_missing`. |
| `crates/j2v-types/src/style_string.rs` | Add `"animationcomposition"` arm in `apply_declaration_checked`. |
| `crates/j2v-types/src/validator/fuzzy.rs` | Add `"animationComposition"` to `KNOWN_CSS_PROPERTIES`. |
| `crates/j2v-animation/src/css_animation.rs` | Add `AnimationComposition`, export `pub fn style_has_animatable_paint_props(st: &Style) -> bool`, expand `apply_styling_tracks`, and wire `animation_composition` into `evaluate_css_transform_opacity_with_base`. |
| `crates/j2v-render/src/painter.rs` | Replace the duplicated field checklist inside `has_styling_css_animation` (lines 757–792) with `j2v_animation::style_has_animatable_paint_props(&stop.style)` so the two can never drift out of sync! Also include `animation_composition` in `CSS_SPEC_CACHE` hash key! |
| `crates/j2v-cli/src/commands/validate.rs` | Emit a helpful guidance warning if a `@keyframes` stop declares layout-reflow properties (`width`, `height`, `padding`, `margin`, `gap`) recommending `animations` (`PropertyAnimation`) or `transform: scale()`. |
| `crates/j2v-render/tests/css_animation_render.rs` | Add pixel-level render integration tests for `:root` `var()` keyframes, directional border animations, and `animation-composition`. |

---

## 2. Step-by-Step Implementation Instructions

### Step 4.1 — `:root` `var()` & `calc()` Inside `@keyframes`

1. In `crates/j2v-types/src/computed.rs`, add:
   ```rust
   pub fn resolve_keyframe_style_with_vars(
       &self,
       style: &mut Style,
       root_vars: &std::collections::BTreeMap<String, String>,
   ) {
       let em_base = self.root_font_size;
       let raw_decls = std::mem::take(&mut style.raw_css_decls);
       for (prop, raw_val) in raw_decls {
           if let Some(sub) = crate::css_math::resolve_css_vars(&raw_val, root_vars) {
               let evaluated = crate::css_math::eval_css_math_in_str(&sub, self, em_base);
               crate::style_string::apply_declaration(style, &prop, &evaluated);
           }
       }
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
           &mut style.background_size,
           &mut style.mask_position,
           &mut style.mask_size,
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
       style.border_top_width = resolve_lp(style.border_top_width);
       style.border_right_width = resolve_lp(style.border_right_width);
       style.border_bottom_width = resolve_lp(style.border_bottom_width);
       style.border_left_width = resolve_lp(style.border_left_width);
       style.word_spacing = resolve_lp(style.word_spacing);
       style.text_stroke_width = resolve_lp(style.text_stroke_width);
       style.text_decoration_thickness = resolve_lp(style.text_decoration_thickness);

       // Run existing relative-unit pass on original fields.
       self.resolve_keyframe_style(style);
   }
   ```
2. In `crates/j2v-timeline/src/resolver.rs` (around line 1025):
   ```rust
   let empty_vars = std::collections::BTreeMap::new();
   let root_vars = compiled_sheets
       .as_ref()
       .map(|s| &s.root_custom_properties)
       .unwrap_or(&empty_vars);
   for rule in keyframes.values_mut() {
       for stop in &mut rule.stops {
           style_context.resolve_keyframe_style_with_vars(&mut stop.style, root_vars);
       }
   }
   ```

### Step 4.2 — Single Source of Truth for Animatable Paint Properties

1. In `crates/j2v-animation/src/css_animation.rs`, add:
   ```rust
   /// Returns true if `st` declares any paint-channel property interpolated by
   /// [`evaluate_css_animation`] (excludes `transform` and `opacity`, which run
   /// on the zero-allocation fast path).
   pub fn style_has_animatable_paint_props(st: &Style) -> bool {
       st.color.is_some()
           || st.background_color.is_some()
           || st.box_shadow.is_some()
           || st.filter.is_some()
           || st.backdrop_filter.is_some()
           || st.clip_path.is_some()
           || st.border_color.is_some()
           || st.border_top_color.is_some()
           || st.border_right_color.is_some()
           || st.border_bottom_color.is_some()
           || st.border_left_color.is_some()
           || st.border_width.is_some()
           || st.border_top_width.is_some()
           || st.border_right_width.is_some()
           || st.border_bottom_width.is_some()
           || st.border_left_width.is_some()
           || st.border_radius.is_some()
           || st.border_top_left_radius.is_some()
           || st.border_top_right_radius.is_some()
           || st.border_bottom_left_radius.is_some()
           || st.border_bottom_right_radius.is_some()
           || st.border_style.is_some()
           || st.outline_color.is_some()
           || st.outline_width.is_some()
           || st.outline_offset.is_some()
           || st.letter_spacing.is_some()
           || st.word_spacing.is_some()
           || st.text_shadow.is_some()
           || st.text_stroke_color.is_some()
           || st.text_stroke_width.is_some()
           || st.text_decoration_color.is_some()
           || st.text_decoration_thickness.is_some()
           || st.background_position.is_some()
           || st.background_size.is_some()
           || st.mask_position.is_some()
           || st.mask_size.is_some()
           || st.visibility.is_some()
           || st.mix_blend_mode.is_some()
   }
   ```
2. Export `style_has_animatable_paint_props` from `crates/j2v-animation/src/lib.rs`.
3. In `apply_styling_tracks` (`crates/j2v-animation/src/css_animation.rs`, lines 796–837), add `apply!` lines matching **every** new field in `style_has_animatable_paint_props`:
   - Colors (`lerp_color_oklab`): `border_top_color`, `border_right_color`, `border_bottom_color`, `border_left_color`, `text_stroke_color`, `text_decoration_color`
   - Lengths (`lerp_length_percentage_val`): `border_top_width`, `border_right_width`, `border_bottom_width`, `border_left_width`, `word_spacing`, `text_stroke_width`, `text_decoration_thickness`
   - Shadows & CSS strings: `text_shadow` (`|a, b, t| lerp_box_shadow(&a, &b, t)`), `background_position`, `background_size`, `mask_position`, `mask_size` (`lerp_style_string`)
   - Discrete step-flip (`|a, b, t| if t < 0.5 { a } else { b }`): `visibility`, `mix_blend_mode`, `border_style`
4. In `crates/j2v-render/src/painter.rs` (`has_styling_css_animation`, lines 757–792), replace the manual 18-line `if` block with:
   ```rust
   if j2v_animation::style_has_animatable_paint_props(&stop.style) {
       return true;
   }
   ```

### Step 4.3 — `animation-composition` Support (Careful With Existing Behavior!)

**IMPORTANT CODEBASE FACT:** Inspect `crates/j2v-animation/src/css_animation.rs` lines 623–631:
```rust
out_transform = Some(match out_transform.take() {
    Some(mut previous) => {
        previous.push(' ');
        previous.push_str(&transform);
        previous
    }
    None => transform,
});
```
J2V currently concatenates transforms across layered comma-separated animations by default (acting like `add`). Before changing the default, check all tests in `crates/j2v-animation/src/css_animation.rs` and `crates/j2v-render/tests/css_animation_render.rs`!
- Add enum:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub enum AnimationComposition {
      Add,
      Replace,
  }
  impl Default for AnimationComposition {
      fn default() -> Self {
          // Keep `Add` as default to preserve existing J2V layered animation behavior
          // (e.g. `animation: float 3s infinite, wiggle 1s infinite` composes both).
          // Authors can specify `animation-composition: replace` when later layers
          // should override earlier transform/opacity layers.
          Self::Add
      }
  }
  ```
- Add `pub composition: AnimationComposition` to `ParsedAnimationSpec` (default `Add`).
- Parse comma-separated `style.animation_composition` (`"replace"` → `Replace`, `"add"` / `"accumulate"` → `Add`) in `parse_animation_specs` (using `get_repeated_item`, works alongside BOTH `style.animation` shorthand AND longhand `style.animation_name`!).
- **CRITICAL CACHE CHECK:** In `crates/j2v-render/src/painter.rs` around line 205 (`CSS_SPEC_CACHE`), verify that the cache key hashes `style.animation_composition` along with the other `animation_*` fields! If it is missing from the hash, two nodes with identical `animation` but different `animation-composition` would collide in the thread-local cache.
- Inside `evaluate_css_transform_opacity_with_base`:
  - For `opacity`: `Replace` sets `out_opacity = Some(op)`, `Add` multiplies `prev * op`.
  - For `transform`: `Replace` sets `out_transform = Some(transform)`, `Add` appends `previous.push(' '); previous.push_str(&transform);`.

### Step 4.4 — Layout-Property Keyframe Warning (`crates/j2v-cli/src/commands/validate.rs`)

In `append_animation_name_warnings` (around line 264, where `@keyframes` stops are already walked):
- If a keyframe stop sets any of `width`, `height`, `padding`, `margin`, `gap`, `top`, `left`, `right`, `bottom`:
  - Emit a `ValidationSeverity::Warning` explaining:
    `"CSS @keyframes stop in '@keyframes {name}' sets layout property '{prop}', which is not animated by CSS keyframes in J2V; use transform: scale()/translate() or node-level PropertyAnimation ('animations') instead."`

---

## 3. Tests to Add

1. `crates/j2v-animation/src/css_animation.rs`:
   - `directional_border_color_and_width_interpolate_midpoint`
   - `text_stroke_and_text_shadow_interpolate`
   - `discrete_visibility_and_mix_blend_mode_flip_at_half`
   - `animation_composition_replace_vs_add_for_transform_and_opacity`
2. `crates/j2v-render/tests/css_animation_render.rs`:
   - `keyframes_with_root_var_and_calc_render_distinct_frames` (full load → cascade → `resolve_project` → Skia render at `t = 0.0`, `t = 0.5`, `t = 1.0`, assert pixel buffers differ).
   - `directional_border_keyframe_renders_animated_color` (verify border pixel color shifts cleanly at `t = 0.5`).

---

## 4. Verification Gate (Must Pass Before Phase 5)

```bash
cargo check --workspace
cargo test -p j2v-types
cargo test -p j2v-timeline
cargo test -p j2v-animation
cargo test -p j2v-render --test css_animation_render
cargo test -p j2v-cli
```
