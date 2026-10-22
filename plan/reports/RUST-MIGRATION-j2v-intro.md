# Rust port issues found while migrating `j2v_intro`

Source project: `/home/hardik/j2v-videos/j2v_intro/project.json`
Migrated project: `/home/hardik/j2v-videos/j2v_intro/project_rust.json`

This file lists only actionable defects and compatibility gaps in the Rust port.
Migration-only schema differences and confirmed working behaviour are omitted.

---

## High priority

### F20. Node `content` ignores padding and flex centering — BUG

**Where:** `crates/j2v-render/src/painter.rs` (text painting), `crates/j2v-render/src/layout_bridge.rs`

**Symptom:** A node’s own `content` text is painted at the origin of its
border box. Taffy’s `alignItems` / `justifyContent` only position child nodes, so
a node combining `content` with `padding` and/or `display:flex` renders its text
at the top-left, ignoring both padding and flex alignment.

Observed on:

- `s1_chip` — badge text hugged the top-left of the pill.
- `s4_l1` … `s4_l8` — language pills had text at the top-left.
- `s6_chips` — “No camera / No studio / No retakes” text was top-left despite
  `alignItems:center`.
- `presenter_s1_tag` … `presenter_s5_tag` — text escaped above the pill.
- `s4_btnwrap` — “Render” sat high in the button.
- `s2_arrowdown` — `justifyContent:center` did not centre its own `content`; the
  arrow stuck to the left edge.

**Fix:** Paint own-content text inside the padding/content box, and make the
content behave as an anonymous flex item so `alignItems` / `justifyContent`
affect it. At minimum, emit a validator warning for `content` combined with
`display:flex` or non-zero padding.

### F21. Percentage `borderRadius` silently becomes 0 — BUG

**Where:** `crates/j2v-render/src/painter.rs`

**Symptom:** Border radius only handles `LengthPercentage::Points`. Values such
as `50%` are ignored, so circles and pill shapes become rectangular.

**Fix:** Resolve percentage radii against the shorter side of the node box.
Emit a warning when a radius unit cannot be resolved instead of falling back to
zero silently.

### F8. `<img src="*.svg">` does not load SVG — BUG

**Where:** `crates/j2v-render/src/image_node.rs`

**Symptom:** `<img>` has no SVG path; SVG rendering only exists in the separate
`<svg>` node. An SVG source renders as a missing image with no error.

**Fix:** Route `.svg` sources in `<img>` through the usvg/Skia SVG renderer, or
emit a validator/render error instead of silently drawing nothing.

### F7. HTML entities are not decoded — BUG

**Where:** `crates/j2v-render/src/text.rs`

**Symptom:** The text parser understands inline tags such as `<br>` but has no
HTML entity decoder. Content such as `&#8250;`, `&#8599;`, `&ntilde;`, and
`&#10003;` renders literally.

**Fix:** Decode named and numeric HTML entities in the text parser, matching the
JS engine’s behaviour.

### F17. Sarvam model is hardcoded and voice/model compatibility is not checked — BUG

**Where:** `crates/j2v-audio/src/tts/manager.rs`

**Symptom:** `tts.sarvam.model` is ignored; the manager always uses
`bulbul:v4-flash` (except Malayalam/Odia → `bulbul:v3`). A project that
explicitly requests `bulbul:v3` with a v3-only voice is silently sent to a
different model, and an invalid voice/model pair only fails at API call time.

**Fix:** Honour `tts.sarvam.model`, and validate the configured voice against
the selected model before synthesis.

---

## Medium priority

### F2. `PropertyAnimation.trigger` accepts only absolute times and misparses relative triggers — BUG

**Where:** `crates/j2v-animation/src/interpolate.rs`

**Symptom:** Animation triggers are parsed with `parse_time_secs()`, which only
understands `1.5s`, `500ms`, `45f`, and bare numbers. A relative trigger such as
`"n4_p09@15%"` silently becomes `0.0`; the validator does not warn.

**Fix:** Resolve animation triggers with the same grammar as node `triggerBy`
(`@start`, `@end`, `@<pct>%`, offsets). At minimum, warn when a trigger contains
`@` or `%`.

### F6. Chart `keyframes` are unsupported — GAP

**Where:** `crates/j2v-render/src/chart_node.rs`

**Symptom:** The chart node reads `data`, `type`, `showGrid`, `showValues`,
`showLabels`, grid/text/value colours, and `color`. It does not read:

- `attrs.keyframes` — animated data snapshots
- `attrs.smooth`
- `attrs.duration` — entrance timing
- `attrs.gradient` as an array

A JS chart that animates between data snapshots renders only the static final
dataset in Rust.

**Fix:** Support `keyframes` as timed data frames, plus `smooth` interpolation
and `duration`. The existing progressive line-draw entrance is not a substitute
for data morphing.

### F14. A node triggered at `<narrator>@end` can have zero duration — BUG

**Where:** `crates/j2v-timeline/src/resolver.rs`

**Symptom:** If the last narrator ends at the scene’s natural end, a node with
`triggerBy: "<narrator>@end"` starts exactly at the scene end and never renders.
The JS engine appeared to grant such nodes a minimum duration; Rust does not.

**Fix:** Give `@end`-triggered nodes an implicit minimum duration, or warn when a
node’s resolved start is at or after the computed scene end.

### F3. `easeInOutSine` is unknown and silently falls back — BUG/GAP

**Where:** `crates/j2v-types/src/validator/fuzzy.rs` (`KNOWN_EASINGS`), renderer easing parser

**Symptom:** `easeInOutSine` is not in the known easing list. The renderer falls
back to the default easing without a validator warning.

**Fix:** Add the missing standard easing names (at least the full `Sine`,
`Quad`, `Cubic`, `Quart`, `Quint`, `Expo`, and `Circ` families), or reject
unknown easing strings with a validation error.

### F18. CLI does not load `.env` — GAP

**Where:** `crates/j2v-audio/src/tts/sarvam.rs`

**Symptom:** `SARVAM_API_KEY` is read only from the process environment. A
`.env` next to the project is ignored, so `j2v render` fails unless the user
manually runs `set -a; . .env; set +a` first.

**Fix:** Auto-load a `.env` from the project directory (or the current working
directory) before TTS initialisation, while keeping explicit environment
variables authoritative.
