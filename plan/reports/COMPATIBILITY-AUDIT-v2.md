# HTML/CSS & Node Compatibility Audit — Update (v2)

**Date:** 2026-10-15
**Baseline:** `e53aa1f` (previous audit, `COMPATIBILITY-AUDIT.md`)
**Current:** `104b22c` — 12 commits, +18 809 / −1 149 lines across 54 files
**Method:** static analysis + empirical probes against the compiled crates + usage census of 2 246 nodes / 11 852 style declarations across all project files in the repo
**Nature of this document:** read-only assessment. No source files were modified.

---

## 1. Executive Summary

The prior audit's findings were largely acted on. **Every P0 defect is fixed and verified
empirically**, and the work went well beyond the recommended P1 list — eight new nodes and nine new
style properties landed, taking the test suite from 169 to 245 with zero warnings.

| Metric | v1 (baseline) | v2 (now) | Δ |
|---|---|---|---|
| CSS declaration coverage | 99.1 % | **99.92 %** | +0.8 pt |
| Node coverage | 95.2 % | **97.5 %** | +2.3 pt |
| `Style` struct fields | 118 | **127** | +9 |
| Animation dot-path keys honoured | 0 / 6 | **6 / 6** | fixed |
| Numeric tween precision | integer-rounded | **float** | fixed |
| Presets working | 12 / 20 | **17 / 20** | +5 |
| Easings bit-identical to TS | 4 / 16 | **12 / 15** (+`spring`, `steps`) | +8 |
| Test count | 169 | **245** | +76 |

**What remains is narrower and more interesting than the previous gap list.** Four defects from v1
are still open, and two of them are new information — they were *not* visible before:

1. **`zIndex` is only half-implemented.** The fix wires sorting into `paint_node`'s children loop
   but **not** into the scene-level node loop at `renderer.rs:304`. Nested siblings honour `zIndex`;
   scene-level siblings — where the repo's 212 absolutely-positioned overlays actually live — still
   composite in document order. Verified with a two-panel render.
2. **Preset rotation is still discarded.** `rotateIn` executes, produces a non-identity matrix, and
   then has its rotation dropped at `painter.rs` when only `tx`, `ty`, `sx`, `sy` are extracted. The
   node is inert.
3. **`easeIn` / `easeOut` / `easeInOut` now *diverge* from TS.** This is a correction to the v1
   report: I previously marked these "correct" by comparing against W3C bezier values rather than
   against the TS source. TS defines them as Penner quadratics (`t*t`), Rust uses the CSS-standard
   bezier. Max deviation 0.069 — small but real, and on the two most-used easings in the repo.
4. **Tables remain unrendered as tables.** Cell `content` now draws (an improvement), but rows lay
   out horizontally instead of vertically, cells overflow their container, and `borderCollapse` is
   ignored. 36 `td` + 12 `th` in the repo are affected.

Performance improved modestly (frame latency −29 %) but **is still the weakest area**: 7.5–14.5 fps
against a 60–100 fps target, with peak RSS and binary size completely unchanged.

---

## 2. What Was Done — verified

Every item below was confirmed by executing the rebuilt binary or the compiled crates, not by
reading the diff.

### 2.1 P0 — previously flagged as silent correctness defects

| # | Defect (v1) | Status | Evidence |
|---|---|---|---|
| 1 | `"style.opacity"`-style tween keys ignored | **FIXED** | 6 / 6 dot-path keys now APPLIED |
| 2 | Integer rounding of tween midpoints | **FIXED** | `opacity 0→1` sweep: 0.0 → 0.129 → 0.5 → 0.871 → 1.0 |
| 3 | `fadeInLeft` / `fadeInRight` presets missing | **FIXED** | Both now produce motion (34 repo uses recovered) |
| 4 | `shiki` renders blank | **FIXED** | `"code" \| "shiki"` at `painter.rs:768` |

Floating-point precision across the board:

| Tween | v1 | v2 |
|---|---|---|
| `0 → 1` | `1` ❌ | `0.5` ✅ |
| `0 → 3` | `2` ❌ | `1.5` ✅ |
| `1 → 2` | `2` ❌ | `1.5` ✅ |
| `0px → 1px` | `1px` ❌ | `0.5px` ✅ |

### 2.2 Presets — 12/20 → 17/20

Newly working: `fadeInLeft`, `fadeInRight`, `scaleInX`, `scaleInY`, `bounce`.

Still no-op (opacity pinned to 1.0, identity matrix):

| Preset | Repo uses | Note |
|---|---|---|
| `typewriter` | 4 | TS does a clip-path wipe; Rust has no equivalent path |
| `typing` | 6 | Rust has a *typing engine* (`j2v-animation/typing.rs`) but it is only wired to `<code>`; the `animationIn` preset path does not reach it |
| `blur` | 0 | Filter blur as a preset |

`typing` is the notable one — the machinery exists and is well tested, it just isn't connected to
the preset entry point.

### 2.3 Easings — 4/16 → 12/15 bit-identical, plus `spring` and `steps`

`Easing::parse` now accepts all 16 TS names plus `steps(n, start|end)`. Compared against the TS
source transcribed verbatim (`packages/core/src/animation/easing.ts`), sampled at 21 points:

| Identical to TS (max \|Δ\| = 0.0000) | Diverges |
|---|---|
| `linear`, `easeInOut`, `easeInCubic`, `easeOutCubic`, `easeInOutCubic`, `easeInBack`, `easeOutBack`, `easeInOutBack`, `easeInElastic`, `easeOutElastic`, `easeInBounce`, `easeOutBounce`, `easeInOutBounce` | `easeIn`, `easeOut`, `easeInOut` |

`spring` → `SpringSimple` and `steps(4, end)` → `Steps(4, false)` both parse now.

**Correction to v1.** The v1 report marked `easeIn` / `easeOut` / `easeInOut` as "correct". That was
my error — I validated against W3C bezier values instead of the TS implementation. TS is:

```ts
easeIn:  (t) => t * t            // midpoint 0.25
easeOut: (t) => t * (2 - t)      // midpoint 0.75
```

Rust is:

```rust
Easing::EaseIn  => solve_cubic_bezier(0.42, 0.0, 1.0, 1.0, t)   // midpoint 0.3154
Easing::EaseOut => solve_cubic_bezier(0.0, 0.0, 0.58, 1.0, t)   // midpoint 0.6846
```

| Easing | TS | Rust | max \|Δ\| |
|---|---|---|---|
| `easeIn` | 0.25 @ t=0.5 | 0.3154 | 0.0691 @ t=0.60 |
| `easeOut` | 0.75 @ t=0.5 | 0.6846 | 0.0691 @ t=0.40 |
| `easeInOut` | piecewise quadratic | bezier(0.42,0,0.58,1) | 0.0119 @ t=0.40 |

Both implementations are defensible — Rust's is the CSS standard — but they are not the same curve,
and these are the most-used easings in the repo. This is a decision that should be made explicitly
rather than inherited.

### 2.4 Layout and style

| Item | Status | Evidence |
|---|---|---|
| Container `content` (`div`, `li`, `blockquote`) | **FIXED** | Renders; `content`-loss went 88 → 0 |
| `flex` shorthand (42 uses) | **FIXED** | New `Style.flex` |
| `x` / `y` positioning (54 uses) | **FIXED** | `x:420, y:20` positions correctly |
| `display: block` | **FIXED** | New `Display::Block` + `inline`, `inline-block`, `contents` aliases |
| `ParagraphCache` key | **FIXED** | `direction` (`text.rs:796`), `text_decoration` (`:799`), style (`:802`), color (`:805`), thickness (`:812`) all hashed |
| Phase 6 styles | **NEW** | `clipPath`, `mask`, `maskImage`, `maskSize`, `maskPosition`, `maskRepeat` + conic gradients |

Phase 6 verified visually: `clipPath: polygon(...)` clips correctly, `conic-gradient(from 0deg at
50% 50%, …)` produces true 360° sweeps, and `maskImage: linear-gradient(…)` feathers alpha.

### 2.5 New nodes — eight shipped, all rendering, all tested

| Tag | Module | LOC | Tests | Verified |
|---|---|---|---|---|
| `progress` | `progress_node.rs` | 750 | 6 | 4 modes (`linear`/`circular`/`radial`/`segmented`) |
| `counter` | `counter_node.rs` | 675 | 5 | currency / compact / timer all correct |
| `ticker` | `ticker_node.rs` | 415 | 4 | marquee |
| `callout` | `callout_node.rs` | 405 | 8 | pointer + label |
| `cursor` | `cursor_node.rs` | 1 116 | 14 | pencil sprite + hotspot label, 7 cursor SVGs bundled |
| `compare` | `compare_node.rs` | 410 | 4 | before/after slider |
| `waveform` | `waveform_node.rs` | 715 | 7 | real decoded audio via `AudioCache`, gradient bars |
| `captions` | `captions_node.rs` | 1 089 | 8 | karaoke word highlight working |

Test count 169 → 245, **0 failures, 0 build warnings**. Every new node module carries 4–14 unit
tests, and three new demo projects were added (`progress-counter-ticker`, `waveform-captions`,
`callout-cursor-compare`).

---

## 3. Issues — still open

### 3.1 🔴 `zIndex` ignored for scene-level root nodes

**This is a partial fix, and the half that is missing is the half that matters.**

`get_sorted_children` (`painter.rs:45`) is called at `painter.rs:1136` and `:1188` — the two places
where a node's nested children are painted. The scene-level loop at `renderer.rs:304`:

```rust
// 3. Paint top-level scene nodes hierarchically
for root_node in &scene.nodes {        // <-- raw document order, no sort
```

iterates in document order with no z-index pass. Verified:

| Panel | Setup | Observed | Correct? |
|---|---|---|---|
| **Nested** | Two siblings inside a parent; `zIndex` 99 then 1 | red (99) on top | ✅ |
| **Scene-level** | Two root nodes; `zIndex` 99 then 1 | blue (1) on top | ❌ |

The repo contains **212 uses of `position: absolute`** and 17 of `zIndex`. Absolutely-positioned
overlays are predominantly root-level nodes, so the working half of this feature rarely applies.

### 3.2 🔴 Preset rotation still discarded

`rotateIn` produces a correct matrix from `evaluate_preset_in`, then `painter.rs` extracts only
translation and scale:

```
tx += cols[12];  ty += cols[13];
sx *= (cols[0]² + cols[1]²).sqrt();  sy *= (cols[4]² + cols[5]²).sqrt();
```

No rotation term is recovered. A `rotateIn` at the halfway point renders perfectly horizontal.
`bounceIn` / `popIn` (scale springs) are unaffected; `rotateIn` is inert.

### 3.3 🔴 Tables have no table layout

Cell `content` now renders — an improvement over v1 where all 48 `td`/`th` nodes were blank — but
the layout semantics are still absent. Observed on a 2-row × 3-column table:

| Expected | Actual |
|---|---|
| Rows stack vertically | Rows lay out as flex **rows** (horizontal), so row 2 is pushed off-screen |
| Cells fit the table width | Cells overflow the right edge, text clipped |
| `borderCollapse: collapse` | Ignored; doubled borders remain |
| `colspan` / `rowspan` | Not modelled |

36 `td` + 12 `th` + 3 `table` nodes in the repo are affected. `borderCollapse` is also one of only
two remaining unsupported CSS properties.

### 3.4 🟡 `easeIn` / `easeOut` / `easeInOut` diverge from TS

Detailed in §2.3. Max deviation 0.069 on the two most-used easings in the repo. Needs a decision:
match TS exactly, or accept the divergence and document it.

### 3.5 🟡 `typewriter` / `typing` / `blur` presets still no-op

Detailed in §2.2. `typing` is notable: `j2v-animation/typing.rs` implements a bit-exact port of the
JS `Math.imul` humanized typing model, and it is exercised by the `<code>` node — but the
`animationIn` preset path never reaches it.

### 3.6 🟡 Measure/paint font-family mismatch persists

```
layout_bridge.rs:363   font_family: "sans-serif"
painter.rs:449         .unwrap_or("Google Sans")
```

Text is measured against one typeface and painted with another. Whenever a node omits
`fontFamily`, wrapping and centring decisions are made on metrics the painted glyphs do not have.
Every project in the repo that relies on the default is affected. Low effort, visible payoff.

### 3.7 🟡 `transformStyle` remains the only fully-unwired style field

`style.rs:145` declares `transformStyle`; nothing reads it. `preserve-3d` is accepted and
discarded, so 3D transforms flatten per-node and cannot intersect. Verified by grep — this is now
the only field in the 127-field struct with zero references outside its own definition.

### 3.8 🟡 Project/node schema validation still absent

Confirmed: no `validate` symbol anywhere in `j2v-types` or `j2v-cli`. The TS side runs `nodeRegistry`
plugins whose `validate()` returns typed `error` / `warning` issues for attr bounds, duplicate ids,
media overlap, narrator collisions, cue-time absoluteness and z-order boxes.

Rust accepts malformed JSON silently and fails at serde instead. For an engine whose primary
consumer is a language model emitting JSON, this is arguably part of the product rather than
tooling — and it remains the single change that would make most of this report's findings
self-reporting.

### 3.9 🟢 Remaining unsupported CSS properties (2 of 129 used)

| Property | Repo uses | Note |
|---|---|---|
| `boxSizing` | 6 | Taffy is always border-box; `content-box` silently ignored |
| `borderCollapse` | 3 | Blocked on table layout (§3.3) |

---

## 4. Pending

### 4.1 Node coverage — 97.5 %

| Tag | Repo uses | Effort |
|---|---|---|
| `latex` | 15 | High — needs a math layout engine |
| `terminal` | 12 | Medium — needs a shell/pty model |
| `three` | 6 | Very high — WebGL scene graph |
| `particles` | 1 | Medium — deterministic particle system |

`audio` (13 uses) is handled by `j2v-audio` and correctly never paints — it is not a gap.
TTS synthesis for `<narrator>` is still not implemented.

### 4.2 Style coverage — 99.92 %

| Item | Status |
|---|---|
| `boxSizing` | Add or warn |
| `borderCollapse` | Blocked on tables |
| `transformStyle` | Declared, unwired |

### 4.3 Prioritised remediation

**P0 — close the partial fixes**

| # | Item | Location | Effort |
|---|---|---|---|
| 1 | Apply z-index sort to scene-level nodes | `renderer.rs:304` | ~5 lines |
| 2 | Recover rotation from preset matrices | `painter.rs` preset decomposition | ~15 lines |
| 3 | Unify measure/paint default font family | `layout_bridge.rs:363` vs `painter.rs:449` | 1 day |

**P1 — motion completeness**

| # | Item | Effort |
|---|---|---|
| 4 | Wire `typing` / `typewriter` presets to `typing.rs` | 1 week |
| 5 | Resolve the `easeIn`/`easeOut`/`easeInOut` divergence (decide + test) | 1 day |
| 6 | Implement `blur` preset | 2 days |
| 7 | Restore `preserve-3d` (`transformStyle`) | 1–2 weeks |

**P2 — structural**

| # | Item | Effort |
|---|---|---|
| 8 | Schema validator mirroring TS `validate()` | 1–2 weeks |
| 9 | Table layout semantics + `borderCollapse` | 1–2 weeks |
| 10 | `latex`, `terminal`, `particles` | 3–4 weeks |
| 11 | `three` | large, possibly out of scope |

**P3 — performance (see §5)**

| # | Item |
|---|---|
| 12 | Profile the 7.5 fps ceiling on `showcase-mega.json` |
| 13 | Investigate 470 MB peak RSS against a 30–50 MB target |
| 14 | Wire the GPU context from `04-SKIA-RENDERING-PIPELINE.md`, or restate the CPU-only target |

---

## 5. Performance

Targets from `rust-plan/08-MULTIPHASE-ROADMAP-AND-EVALUATION.md` §3.2.

| Metric | Chrome | CPU target | v1 measured | v2 measured | Verdict |
|---|---|---|---|---|---|
| Frame latency | ~1 500 ms | < 80 ms | 210 ms | **150 ms** | 🟡 improving, still 1.9× over |
| Peak RSS | 350–600 MB | 30–50 MB | 469 MB | **470 MB** | 🔴 unchanged |
| 1080p throughput | 20–50 fps | 60–100 fps | 6.9–12.2 fps | **7.5–14.5 fps** | 🔴 ~5× under |
| Binary size | ~180 MB | ~35 MB | 81 MB | **81 MB** | 🟡 unchanged |

Throughput on identical projects:

| Project | Frames | v1 | v2 | Δ |
|---|---|---|---|---|
| `showcase-mega.json` | 1 410 | 6.87 fps | **7.46 fps** | +9 % |
| `qrcode-node-demo.json` | 1 080 | 8.78 fps | **13.45 fps** | +53 % |
| `showcase.json` | 120 | 12.16 fps | **14.46 fps** | +19 % |

The new work made rendering meaningfully faster — likely the per-node caches around the eight new
node types. But two observations from v1 still hold and still dominate:

- **Rust remains slower than the Chrome pipeline** on throughput (7.5 fps vs. Chrome's 20–50 fps).
  The port's central performance argument does not yet hold at any measured configuration, and
  `04-SKIA-RENDERING-PIPELINE.md`'s Vulkan/Metal context is still not wired up.
- **RSS and binary size did not move at all**, which is the clearest signal that no memory or
  packaging work has been attempted. 470 MB against a 30–50 MB target is ~10× over.

---

## 6. Summary Judgement

**The declarative surface is now effectively complete.** 99.92 % property coverage, 97.5 % node
coverage, zero dropped `content`, and 245 tests with no warnings. An LLM writing j2v JSON will not
trip over anything in this layer. That was the original goal of the port and it has been met.

**The motion surface is close, with three specific holes.** Dot-path keyframes, float precision and
the two most-used missing presets are all fixed; 12 of 15 easings are now bit-identical to TS. What
remains is `typewriter`/`typing`/`blur`, the `easeIn`/`easeOut` decision, and preset rotation.

**The most important new finding is that `zIndex` is only half-done, and the working half is the
half that rarely applies.** It was easy to mark this fixed on seeing a sort helper exist; rendering a
scene-level pair shows it is not. Worth a regression test at root level specifically, because the
nested case now works and would mask a regression.

**Performance remains the weakest dimension and is now the main reason not to switch.** Correctness
and portability both argue for the Rust port. Speed currently argues against it — the engine is
~5× slower than the Chrome pipeline it is meant to replace, with RSS and binary size unmoved across
twelve commits. If the port is to be justified on performance, that work has not started.

**Silence is much reduced but not eliminated.** The large classes of silent failure from v1 —
dead keyframes, no-op presets, dropped text, blank `shiki` — are gone. What remains silent is
smaller but still consequential: `zIndex` at root level, preset rotation, table row layout, and all
schema validation. A validator would convert most of §3 into self-reporting output, and it is the
highest-leverage remaining item for an LLM-driven pipeline.

---

## Appendix A — Reproducing these findings

All probes were run out-of-tree against the compiled crates; `rust/` was never modified.

```bash
# Build + full test suite
cd rust && cargo build --release && cargo test

# Animation dot-path + float precision
cd /tmp/opencode/compat-probe && cargo run --release
#   deps (all by path): j2v-animation, j2v-types, serde_json, glam

# Preset coverage — call evaluate_preset_in for entrance presets
#   and evaluate_preset_out for fadeOut / scaleOut / zoomOut

# Easing parity — transcribe packages/core/src/animation/easing.ts and
#   diff against Easing::parse(name).evaluate(t) at t = 0.00..1.00

# zIndex — two-panel project: nested siblings vs scene-level roots,
#   both zIndex 99 then 1. Root-level must show the z=99 node on top.

# Preset rotation — rotateIn at the midpoint of its duration.

# Tables — 2x3 table with explicit cell widths; rows must stack vertically.

# Throughput / RSS
./target/release/j2v render examples/showcase-mega.json --output /tmp/x.mp4 --no-audio --json
/usr/bin/time -f "%e s  %M KB" ./target/release/j2v render examples/showcase.json --output /tmp/y.mp4 --no-audio
```

## Appendix B — Evidence index

| Claim | Source |
|---|---|
| Dot-path keys now applied | probe vs `interpolate.rs` |
| Float precision restored | probe sweep of `opacity 0→1` |
| Presets 17/20 | `evaluate_preset_in` / `evaluate_preset_out` at midpoint |
| Easings 12/15 identical | 21-point diff vs `packages/core/src/animation/easing.ts` |
| `easeIn`/`easeOut` divergence | TS `easing.ts:72-74` vs `easing.rs:82-84` |
| zIndex missing at root | `renderer.rs:304` vs `painter.rs:1136,1188` |
| Preset rotation discarded | `painter.rs` — `cols[12..15]` only, no `atan2` |
| Container `content` fixed | 4-node probe: `div`/`li`/`blockquote`/`span` all render |
| Tables broken | 2×3 table probe |
| `transformStyle` unwired | `style.rs:145`, zero refs elsewhere |
| Font mismatch | `layout_bridge.rs:363` vs `painter.rs:449` |
| `ParagraphCache` fixed | `text.rs:796-815` |
| Phase 6 styles | `style.rs` +9 fields; `clip_path.rs`, `mask.rs`; scene 21 render |
| Validator absent | no `validate` symbol in `j2v-types` / `j2v-cli` |
| Perf targets | `rust-plan/08-MULTIPHASE-ROADMAP-AND-EVALUATION.md` §3.2 |
| v1 baseline | `rust-plan/reports/COMPATIBILITY-AUDIT.md` @ `e53aa1f` |