# Counter Node

Animated numbers in the Rust (`j2v`) engine: count-ups, count-downs, and multi-stage keyframed tallies with locale-style formatting (currency, compact `k`/`M`/`B`, `MM:SS` timers, percentages). Behavioral port of the TypeScript `<counter>` node — same evaluation, same format strings, drawn with the standard shaped-paragraph text pipeline.

- Example project: `examples/progress-counter-ticker-demo.json` (scene `counters`: currency, compact-with-suffix, countdown timer)
- Implementation: `crates/j2v-render/src/counter_node.rs` (`evaluate_counter_value`, `format_counter_number`, `render_counter_node`)
- Wiring: `crates/j2v-render/src/painter.rs` (`"counter"` arm), `crates/j2v-render/src/lib.rs` (re-exports)

## 1. Minimal usage

```json
{
    "tag": "counter",
    "attrs": { "from": 0, "to": 500, "duration": "2s", "prefix": "$" },
    "style": { "color": "#ffffff", "fontSize": "72px", "fontWeight": 800, "width": "900px", "height": "100px" }
}
```

The value is computed from node-local time every frame — there is no `content`. Typography comes from `style` (`fontFamily`, `fontSize`, `fontWeight`, `color`, `textAlign`, spacing); the node itself contributes only the number string. When `style.width`/`height` are omitted the engine auto-sizes the box to the widest formatted value across `from`, `to` (and any `keyframes`), including prefix/suffix and a digit-variance probe, so the box never clips mid-count. Explicit `width`/`height` always win when set.

## 2. Attr reference

| Attr | Type | Default | Meaning |
|---|---|---|---|
| `from` / `to` | number | `0` / `100` | Animated endpoints. `from > to` counts down. |
| `duration` | time string | node duration − `delay` | Sweep length; defaults to the node's on-screen lifespan. |
| `delay` | time string | `"0s"` | Hold `from` before counting. |
| `easing` | string | `"easeOutCubic"` | Easing curve (§3). Unknown names fall back to `easeOutCubic` (differs from `progress`, whose fallback is `easeInOut` — same as the TS nodes). |
| `format` | `"standard"` \| `"compact"` \| `"timer"` \| `"currency"` \| `"percentage"` | `"standard"` | Output formatter (§4). |
| `decimals` | int 0–10 | per format (§4) | Forced decimal places. Clamped to 0–10. |
| `decimalSeparator` | string | `"."` | Decimal mark (`","` for `1.234.567,89`). |
| `thousandSeparator` | string | `","` | Grouping mark (`"."` or `" "` or `""` to disable). |
| `prefix` / `suffix` | string | `""` | Affixes (`"$"`, `" users"`, `" pts"`). `currency` defaults `prefix` to `"$"` and `percentage` defaults `suffix` to `"%"` when unset. |
| `keyframes` | `{time, value, easing?}[]` | — | Multi-stage tally (§5). Presence of a non-empty array replaces the `from`/`to` sweep. |

Time strings reuse the timeline grammar: `"2s"`, `"500ms"`, `"90f"` (frames at 30 fps), bare numbers are seconds.

## 3. Animation model

Standard sweep on node-local time `t`: `t <= delay` → `from`; `t >= delay + duration` → `to`; between, `from + (to − from) · ease(...)`. Same easing vocabulary as `progress` (`linear`, `easeIn`, `easeOut`, `easeInOut`/`ease`, cubics, backs, elastics, bounces, `spring`, `cubic-bezier(...)`, `steps(...)`) — only the fallback differs (`easeOutCubic` here).

```json
{ "tag": "counter", "attrs": {
    "from": 3665, "to": 0, "duration": "3s", "easing": "linear", "format": "timer"
} }
```

## 4. Formats

**Standard** (default). Grouped integer/float with affixes. `decimals` defaults to `0` when both `from` and `to` are integers, else `1`. Explicit `decimals` always wins.

```json
{ "attrs": { "from": 0, "to": 500, "prefix": "$" } }   // "$0" … "$500"
```

**Currency.** Standard formatting with `decimals` default `2` and `prefix` default `"$"` (explicit `prefix` like `"€"` wins).

```json
{ "attrs": { "from": 0, "to": 142500.5, "duration": "3s", "format": "currency" } }
// "$0.00" … "$71,250.25" … "$142,500.50"
```

**Compact.** `1.3k`, `45.2M`, `2.50B`. Thresholds at 1 000 / 1 000 000 / 1 000 000 000; below 1 000 the raw value prints. `decimals` defaults to `1` above the thresholds, `0` below. `decimalSeparator` applies to the compact fraction too.

```json
{ "attrs": { "from": 0, "to": 45200000, "duration": "3s",
             "format": "compact", "decimals": 1, "suffix": " users" } }
// "0 users" … "22.6M users" … "45.2M users"
```

**Timer.** `MM:SS`, or `HH:MM:SS` once hours are non-zero. The value is floored and clamped at 0 (negatives show `00:00`). Counts down when `from > to`.

```json
{ "attrs": { "from": 3665, "to": 0, "duration": "3s", "format": "timer" } }
// "01:01:05" … "30:32" … "00:00"
```

**Percentage.** Standard formatting with `suffix` default `"%"`.

Rounding follows JS `Number.toFixed` (round half up): `1.25` at 1 decimal prints `"1.3"`, matching the TS node bit-for-character. (Native Rust float formatting rounds half-even and would print `"1.2"` — the port corrects for this.)

## 5. Keyframes

```json
{ "tag": "counter", "attrs": { "keyframes": [
    { "time": "0s", "value": 0, "easing": "linear" },
    { "time": "1s", "value": 50, "easing": "linear" },
    { "time": "3s", "value": 250, "easing": "linear" }
] } }
// t=0 → 0, t=0.5 → 25, t=1 → 50, t=2 → 150, t=3 → 250
```

Stages sort by parsed `time`; before the first stamp the value holds the first `value`, past the last it holds the last. Within a stage, progress eases with the **arriving** keyframe's `easing` (falling back to the node `easing`, then `easeOutCubic`). `from`/`to`/`delay`/`duration` are ignored while a non-empty `keyframes` array is present. Empty array = standard sweep (no crash).

## 6. Using the counter node from the CLI

```bash
# Mid-count and settled values
./target/debug/j2v frame project.json --time 5.5s -o counter-mid.png

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: evaluation is pure arithmetic on `local_time` — the same timestamp renders byte-identical pixels every run.

## 7. Authoring tips

1. **Widen the box for the longest string**, not the first. `"$0.00"` → `"$142,500.50"` triples in width; a tight box clips the finale (paragraphs don't shrink-to-fit). When in doubt, oversize `width`.
2. **Count-downs want `easing: "linear"`.** The default `easeOutCubic` slams the start of a countdown and crawls the landing — great for jackpots, wrong for timers.
3. **`decimals` is a display choice, not precision.** The value keeps full float precision underneath; `decimals: 0` on a `0→1` sweep still passes through `0.5` internally, it just prints `"0"` then `"1"`.
4. **Tabular wobble.** Digits are proportionally spaced (no `tabular-nums` in the Skia path), so centered counters visibly breathe as `1`s become `8`s. Left-align inside a generous box when it distracts.
5. **One counter, one fact.** A currency total, a compact audience, and a timer read as three beats — stacking all three in one scene works because each settles to a checkable end state.

## 8. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Nothing renders | No `style.width`/`height` (node collapses to 0 — §1). Give an explicit rect. |
| Number stuck at `from` | `delay` longer than the node's on-screen time, or `duration` resolving to ~0 against a short node. Check node `start`/`duration` vs. attr timing. |
| `compact` shows raw thousands (`"950"`) | Correct below 1 000 — the `k` threshold is ≥ 1 000. |
| Timer shows `00:00` immediately | Value went negative (clamped) — counting down past zero, or `from`/`to` swapped. |
| `currency` prints 3+ decimals / none | Explicit `decimals` always wins over the format default of 2. Unset it. |
| `€` ignored, `$` prints anyway | `prefix` was set — the `$` default only applies when `prefix` is absent. Check for a stray empty `prefix: ""` (present-but-empty still counts as set… and prints nothing — the opposite symptom). |
| Unknown `format` string | Falls into standard formatting (no crash) — check spelling: `standard compact timer currency percentage`. |
| Same timestamp, different pixels across runs | Should never happen — no RNG anywhere. File it with the project JSON and timestamp. |
