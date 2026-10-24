# Cursor Node

A human-like pointer in the Rust (`j2v`) engine: waypoint-driven motion with curved paths, holds, click/double-click ripples, press states, per-waypoint icon switching, and an optional multiplayer name badge. Behavioral port of the TypeScript `<cursor>` node — same waypoint semantics and evaluation math — with pointer art from the vendored Bibata set instead of inline SVG.

- Example project: `examples/callout-cursor-compare-demo.json` (13 scenes: §7 covers one per cursor type)
- Implementation: `crates/j2v-render/src/cursor_node.rs` (`evaluate_cursor`, `render_cursor_node`, `cursor_hotspot`, `recolor_cursor_svg`)
- Pointer art: `crates/j2v-render/assets/cursors/*.svg` (10 Bibata glyphs, `include_str!` embedded)
- Wiring: `crates/j2v-render/src/painter.rs` (`"cursor"` arm), `crates/j2v-render/src/lib.rs` (re-exports)

## 1. Minimal usage

```json
{
    "tag": "cursor",
    "attrs": {
        "size": 44,
        "waypoints": [
            { "time": "0s", "x": 140, "y": 580, "easing": "easeInOut" },
            { "time": "1.5s", "x": 500, "y": 360, "curve": 0.4 }
        ]
    }
}
```

No `style` is needed: when `width`/`height` are omitted the node defaults to 100% of the parent, which makes the scene-px mapping 1:1 by construction. An explicit `style.width`/`height` still wins when set.

Waypoint `x`/`y` are **scene px** (same origin-subtraction mapping as `callout`). **Crucially, waypoints denote the cursor's click point (hotspot), not its top-left corner**: the glyph is drawn so its tip lands exactly on `(x, y)` (§4), and the click ripple is centered there too.

## 2. Attr reference

| Attr | Type | Default | Meaning |
|---|---|---|---|
| `color` | color string | `"#ffffff"` | Glyph body fill. Any `#rgb` / `#rrggbb` / `rgb()` / `rgba()` the engine parses. Recolors the icon at render time (§5). |
| `border` | color string | `"#000000"` | Glyph outline. Same grammar as `color`. |
| `size` | number (px) | `28` | Glyph box size (square). Clamped to ≥ 1. Multiplied by the click dip each frame (§3). |
| `type` | string | `"default"` | Idle glyph (§4). Any waypoint can override it mid-flight. |
| `rippleColor` | color string | `"rgba(56, 189, 248, 0.5)"` | Default click-ripple color (per-click override via waypoint `rippleColor`). |
| `user` | `{name, color, avatar?}` | — | Multiplayer badge (§6). `avatar` is accepted and ignored (same as the TS node). |
| `waypoints` | waypoint[] | `[]` | Choreography (§3). Empty = parked pointer at `(0, 0)`, no ripple. |

## 3. Waypoint reference

| Field | Type | Meaning |
|---|---|---|
| `time` | time string / number (required) | Waypoint timestamp (node-local seconds). Strings reuse the timeline grammar (`"1.5s"`, `"500ms"`, `"90f"`); numbers are seconds. |
| `x` / `y` | number | Cursor position in scene px. A waypoint with both is *spatial*; without either it is an *action marker* (type change, click, hold extension). |
| `type` | cursor type | Glyph from this timestamp on (last one at or before now wins). |
| `curve` | number | Arc bend for the *arriving* segment: quadratic-Bezier control at midpoint ∓ perpendicular × `curve` (`0` = straight). Sign picks the side. |
| `easing` | string | Easing for the arriving segment (same vocabulary as `progress`, fallback `easeInOut` — the TS `getEasing` default). |
| `hold` | time string / number | Dwell at this point after arriving (cursor pins until `time + hold`). |
| `action` | `"click"` \| `"doubleClick"` \| `"mouseDown"` \| `"mouseUp"` | Press interaction (§3.1). |
| `clickDuration` | time string / number | Action length. Default `0.3`. A `click`/`doubleClick` also pins position for its duration (acts as an implicit hold). |
| `rippleColor` | color string | Ripple color for this click (overrides the node default). |

### 3.1 Evaluation model (`evaluate_cursor`)

Waypoints resolve (`time`/`hold`/`clickDuration` parsed), sort by time, and fold into spatial intervals, each with `arriveTime` and `departTime = time + hold` (action-only waypoints with a hold extend the previous point's `departTime` instead of adding a stop):

- Before the first arrival → first point; past the last departure → last point; inside `[arrive, depart]` → pinned.
- Between stops, progress eases over `[depart₀, arrive₁]`; `curve ≠ 0` bends the path through the Bezier control point.
- **click**: over `progress 0→1`, scale dips `1 → 0.82` in the first 35% then springs back, ripple grows `0.2 → 2.5` while opacity fades `1 → 0`. **doubleClick** replays that cycle twice (`sub = (2·p) mod 1`). **mouseDown** latches scale `0.85` from its timestamp until a later **mouseUp** restores `1.0` — the pair brackets a drag (see the grab scene, §7).
- Outputs round like the TS node (`x`/`y` 2dp, `clickScale` 3dp, ripples 2dp), so scripted assertions match across engines.

```json
{ "time": "1.3s", "action": "click", "clickDuration": "0.5s",
  "rippleColor": "rgba(56, 189, 248, 0.6)" }
```

## 4. Cursor types and hotspots

Six JS types plus five Rust extras (any other string falls back to `default`):

| `type` | Glyph | Hotspot (viewBox units) |
|---|---|---|
| `default` | Bibata arrow (`left_ptr.svg`) | tip vertex `(60, 23)` |
| `pointer` | Pointing hand (`hand-point-finger.svg`) | fingertip apex `(114, 30)` |
| `text` | I-beam (`text.svg`) | ink center `(128, 128)` |
| `grab` | Open hand (`hand.svg`) | palm `(127, 128)` |
| `grabbing` | Fist (`grabbing.svg`) | grip center `(128, 128)` |
| `move` | 4-arrow cross (`move.svg`) | center `(127, 128)` |
| `pencil` | Chisel marker (`pencil.svg`) | writing corner `(43, 216)` |
| `question` | `question_arrow.svg` | ink center `(115, 127)` — see note |
| `wait` | Spinner ring (`wait-01.svg`) | center `(128, 128)` |
| `watch` | Arrow + dial (`left_ptr_watch-01.svg`) | arrow tip `(82, 28)` |
| `none` | *(nothing)* | n/a — ripples still fire, so invisible clicks are producible |

Hotspots were extracted from the Bibata path endpoints (sharp corners, fingertip apex, ink centers) and are covered by ink-scan alignment tests: top-tip arrows share one height within 8px, centered glyphs surround the point within 10px. **Note:** `question_arrow.svg` ships only the "?" glyph (no arrow), so — like the spinner and I-beam — it anchors at its ink center rather than a corner.

## 5. Icon recoloring

At render time the SVG's shell colors are replaced by placeholder-token substitution (so a styled `color: "#ffffff"` can never collide with a later pass): black body fills take `color`, white outlines take `border`. Multi-color loader blades (`wait`, `watch` segment colors) are preserved. Parsed SVGs memoize in `SvgCache` under `cursor:{type}:{color}:{border}`, so recoloring + parsing cost happens once per distinct look, not per frame. Drop-shadow filters in the source files are ignored by the native vector renderer — icons draw as clean flat shapes.

## 6. Ripple and badge

- **Ripple**: 44px circle centered on the hotspot, radius `22 × rippleScale`, color `rippleColor` with alpha multiplied by `rippleOpacity`. Drawn under the glyph.
- **Badge** (`user: {name, color}`): pill at `(+14, +18)` from the hotspot, `color` background, white 12px/600 centered name, 8px horizontal / 3px vertical padding, 12px radius. Text is centered so the pill padding stays symmetric as names change length.

## 7. Demo scenes (human mimicry)

`examples/callout-cursor-compare-demo.json` dedicates one scene per type (plus the combined `cursors` tour with Sarah's badge). Verified timestamps in parentheses:

| Scene | Behavior |
|---|---|
| `cursors` | Multi-waypoint tour with type switches, click ripple, `Sarah` badge |
| `cursor-default` | Hover tour between two cards, curved paths, dwell hold |
| `cursor-pointer-click` | Click on Deploy (blue ripple), double-click on Merge (purple ripple) (`19.4s`) |
| `cursor-text` | I-beam reads line 1 at linear speed, carriage-returns, reads line 2, caret click |
| `cursor-grab-drag` | Open hand arrives, fist closes (`mouseDown` + type switch), **drags the card itself** via a synced `style.transform` animation (`zIndex` lifts it over the drop zone), releases onto the target (`30.5s` mid-drag, `32.2s` landed) |
| `cursor-move` | Panning sweeps across a canvas with holds |
| `cursor-pencil-draw` | Dark pencil sketches a curved squiggle on a whiteboard with dot clicks at both ends |
| `cursor-question` | Hovers the help badge, amber-ripple click |
| `cursor-wait` / `cursor-watch` | Spinners drifting over loading / video cards |
| `cursor-none` | No glyph; lone ripples fire on two cards (`55s`) |

The grab scene is the pattern to copy for object manipulation: pin with `hold`, bracket the drag with `mouseDown`/`mouseUp` + type switches, and move the *subject* with a matching `animations` entry on `style.transform` (`translateX(0px)` → `translateX(300px)`, same trigger/duration/easing as the drag segment) plus `zIndex` so it travels over its siblings.

## 8. Using the cursor node from the CLI

```bash
# Mid-flight / mid-click frames
./target/debug/j2v frame project.json --time 19.4s -o click.png

# Contact sheet across the choreography
./target/debug/j2v strip project.json -n 13 --columns 4 -o strip.png

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: evaluation is pure arithmetic on `local_time` — the same timestamp renders byte-identical pixels every run.

## 9. Authoring tips

1. **Waypoints are tips, not boxes.** Aim `(x, y)` at the pixel being clicked/indicated. After a type switch the glyph changes but the tip stays glued — no jump.
2. **Give clicks room.** A `click` at `1.3s` with `clickDuration: 0.5s` needs the cursor pinned until `1.8s` — the implicit hold handles it, but don't schedule the departure waypoint inside the window or motion restarts early.
3. **Curves read as human.** Straight `linear` segments look robotic; small `curve` (±0.2–0.4) plus `easeInOut` and a `0.4–0.8s` dwell before acting sells the illusion.
4. **`mouseDown` without `mouseUp` sticks.** The 0.85 press scale persists to end of node — always close the pair (drag scenes) or prefer `click`.
5. **Dark glyphs on dark scenes vanish.** The pencil scene works because it sets `color: "#111111", border: "#ffffff"` for a light board — recolor per scene, not per project.
6. **`none` still needs coordinates.** Ripples fire at the evaluated position, so action-only waypoints click wherever the cursor currently is — place a spatial stop first.

## 10. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Cursor sits at top-left doing nothing | No `waypoints` (parks at `(0,0)`), or all waypoint times are past `local_time` with no motion — check node `start`/`duration` vs. waypoint `time`. |
| Ripple floats away from the fingertip | Should never happen — ripple centers on the hotspot by construction. If seen, file it with the type + timestamp (suspect a hotspot table entry). |
| Click has no ripple | `clickDuration` resolves to ~0, or `local_time` never enters `[start, start+dur)`. Check trigger overlap with holds/departures. |
| Fist never opens / stays squished | Unpaired `mouseDown` (no later `mouseUp`), or a `grabbing` type waypoint with no switch back. |
| Badge text clips or wraps | Badge fits single-line names; very long names widen the pill automatically — but two-word names can wrap if the box is tight. Shorten or accept two lines. |
| Icon renders black on black / white on white | `color`/`border` defaults are `#ffffff`/`#000000` — set both per scene background (§9.5). |
| Unknown `type` string | Falls back to `default` (no crash) — check spelling: `default pointer text grab grabbing move pencil question wait watch none`. |
| Same timestamp, different pixels across runs | Should never happen — no RNG anywhere. File it with the project JSON and timestamp. |
