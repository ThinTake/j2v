# How-To Guides

Each guide is one scene you can run as-is (`j2v frame <dir>/project.json
--time <t> -o out.png`) and adapt. Template guides live in
`examples/templates/`; plugin (Rhai dynamics) guides in
`examples/plugins/`.

## Templates

### 1. Slotted card (`examples/templates/01-slotted-card`)

Reusable glassmorphic card with `title`/`subtitle`/`accent` props, named
`header`/`body` slots with fallback content, and caller style merging.
Two instances show different accents, different slot fills, and staggered
`animationIn` — internal ids stay collision-free automatically.

Key lines: `<slot name="body">` fallback; `"slot": "body"` caller routing;
`"border": "1px solid {{ props.accent }}"`.

### 2. Data leaderboard (`examples/templates/02-data-leaderboard`)

A Rhai `render_rows()` helper loops over `props.rows`, filters out
zero-score entries (`if get(row, "score", 0) > 0`), keeps a running `rank`,
and instantiates the `row_item` fragment per row (stagger via
`` `delay: ${idx * stagger}s` ``). First place gets a distinct background;
the highlight border uses `get(row, "highlight", false)` so missing keys
don't trip `if`.

### 3. Badge row (`examples/templates/03-badge-row`)

The smallest useful template: two props, one default, three timed
instances. Copy-paste starter for your own pill components.

### 4. Nested dashboard (`examples/templates/04-nested-dashboard`)

A `dashboard` template composing two `metric-card` templates, each
composing a `stat-badge`. Demonstrates scope chaining (inner calls see
outer vars; own props win) and ID namespacing: each card's internal
`badge@end + 0.3s` footnote timing is rewritten per instance
(`rev__badge@...` vs `churn__badge@...`), so both cards sequence
independently.

## Plugins (frame dynamics)

### 1. Reactive counter (`examples/plugins/01-reactive-counter`)

Pure `={{ }}` — no `onFrame` needed: a currency count-up
(`format_currency(lerp(0, props.target, ease_out_cubic(progress)), ...)`),
a fading label, and a progress bar driven by `scaleX(progress)`.

### 2. Spring physics (`examples/plugins/02-spring-physics`)

Three `onFrame` integrators sharing one pattern with different stiffness:
soft box, stiff circle, and a sine wobble. All state lives in per-node
`state` (`pos`/`vel`), so every frame is reproducible across threads.

### 3. Sine motion (`examples/plugins/03-sine-motion`)

Math-driven motion from per-node params: five dots with individual
`phase`/`speed`/`amp` attrs, `translateY(sin(...))` baked per frame plus
an opacity pulse. Paint-only dynamics — layout stays cached.

### 4. Audio reactive (`examples/plugins/04-audio-reactive`)

`audioSrc` (a real groove loop) drives an RMS pulse orb
(`scale(1.0 + audio.rms * 0.35)`) and eight `scaleY` spectrum bars
(`audio.bands[props.band]`), all pre-baked — the render loop never
touches audio decoding.

### 5. File hooks (`examples/plugins/05-file-hooks`)

Two nodes sharing one `hooks/pulse.rhai` via
`"onFrame": "file:hooks/pulse.rhai"`, differentiated by a per-node
`phase_offset` prop. Shows helper functions living in the hook file,
independent per-node `state`, and an inline `={{ }}` label alongside.

## Extending the showcase

`examples/templates-showcase/` combines `ui-card`, `stat-badge`,
`leaderboard`, and `spring-counter` into a 3-scene video — a good
reference for mixing templates and dynamics before building your own
`templates/` library next to a project.
