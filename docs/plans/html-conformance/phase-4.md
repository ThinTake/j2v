# Phase 4: Static Form-Control Visual Mockups for Video Creation (6 Promoted Tags)

**Prerequisites:** Phase 3 complete and green.  
**Goal:** Promote the **6** remaining high-value UI mockup form tags (`<input>`, `<textarea>`, `<select>`, `<option>`, `<optgroup>`, `<output>`) from `❌` to `✅` by rendering crisp, deterministic Skia UI controls driven purely by static `attrs` + CSS `style` — ideal for SaaS product demos, software tutorials, and UI walkthrough videos without any browser runtime!

---

## 1. Tags Promoted in Phase 4 (6 Total)

| Tag | Default Intrinsic Size | `attrs` Honored | Skia Visual Rendering (`crates/j2v-render/src/form_controls.rs`) |
| :--- | :---: | :--- | :--- |
| `<input>` | Varies by `type` | `type`, `value`, `placeholder`, `checked`, `min`, `max`, `disabled` | Dispatch on `attrs.type` (case-insensitive, default `"text"`):<br>- **`text` / `email` / `url` / `search` / `number` / `tel` / `date`:** `180×32px` rounded input box (`#ffffff` bg, `1px solid #767676` border); paints `value` in `color` (`#111111`), or `placeholder` in muted `#888888` when `value` is empty.<br>- **`password`:** Same box, masks `value` chars as `•` bullets.<br>- **`checkbox`:** `16×16px` rounded square; when `checked` is truthy, fills with accent color (`#2563eb` or author `color`) and draws a crisp white checkmark.<br>- **`radio`:** `16×16px` circle; when `checked` is truthy, draws colored ring + centered inner dot.<br>- **`range`:** `140×20px` horizontal slider track + filled active portion (`(value-min)/(max-min)`) + circular thumb knob (animatable via `animations` on `attrs.value`!).<br>- **`color`:** `44×24px` bordered swatch box filled with `Color::parse(value)` (default `#000000`).<br>- **`button` / `submit` / `reset`:** Visual button box showing `value` (default `"Submit"` / `"Reset"`).<br>- **`hidden`:** Zero size, renders nothing. |
| `<textarea>` | `220×80px` | `value`, `placeholder`, `rows`, `cols`, `disabled` | Multi-line text box (`rows`/`cols` adjust default intrinsic height/width if `width`/`height` are `None`); renders `node.content` or `attrs.value` (or muted `attrs.placeholder`) wrapped inside padded box via `SkParagraph`. |
| `<select>`, `<option>`, `<optgroup>` | `180×32px` | `value`, `disabled`; child `<option selected value>` & `<optgroup label>` | `<select>` renders a crisp dropdown control box with a right-aligned chevron (`▾`), displaying the text of the first child `<option>` with truthy `attrs.selected` (or matching `select.attrs.value`, or the first `<option>` child, searching inside `<optgroup>` children too!). Direct `<option>` and `<optgroup>` children are data carriers consumed by `<select>` (not laid out as separate visible boxes outside `<select>`). |
| `<output>` | Intrinsic text | `value` / `content` | Inline semantic result text node (added to `INLINE_TAGS` + `KNOWN_TAGS`): renders `node.content` or `attrs.value` cleanly in IFC runs or standalone! |

---

## 2. Key Technical Guardrails

1. **Zero Per-Frame Overhead on Non-Form Nodes:**
   - All Skia drawing lives in `crates/j2v-render/src/form_controls.rs` and is only reached from `painter.rs`'s `match tag_lower.as_str()` arms for `"input"`, `"textarea"`, `"select"`, `"meter"`.
   - Suppress child painting inside `"select"` (so `<option>`/`<optgroup>` children don't double-paint on top of the dropdown box) and skip standalone `"option"`/`"optgroup"` rendering.
2. **Thread Safety (`AGENTS.md` §3):**
   - Any text rendered inside `<input>`, `<textarea>`, or `<select>` MUST go through `crate::text::create_rich_paragraph` / `render_cached_paragraph` (which holds `fonts::font_lock()`).
3. **Author CSS Overrides Everything:**
   - Respect author `style.background_color`, `style.color`, `style.border*`, `style.border_radius`, `style.font_size`, `style.font_family`, `style.padding*`, and `style.opacity` whenever set, falling back to crisp light-mode defaults only when `None`.
   - When `attrs.disabled` is present and not `"false"`, multiply control opacity by `0.5`.

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation -p j2v-template --locked
cargo check -p j2v-render --tests --locked
python3 scripts/check-docs.py
```
- Add unit tests in `crates/j2v-render/src/form_controls.rs` and `crates/j2v-types` covering:
  - `<input>` intrinsic sizing by `type`, password bullet masking, `range` thumb position math, and `hidden` zero-size.
  - `<select>` selected-option resolution across direct `<option>` and nested `<optgroup><option selected>`.
  - Validator acceptance of all 6 tags.
