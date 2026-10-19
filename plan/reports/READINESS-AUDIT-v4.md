# Rust Port Readiness Audit — v4 (fix-work backlog)

**Date:** 2026-10-19
**Commit:** `5b2f92f` — "feat: implement narrator & rich-code nodes and align validator with renderer"
**Method:** rebuilt `j2v-cli` (clean, 0 warnings, 1m48s), re-ran all 25 example projects, re-ran probe projects against the fresh binary, re-ran `cargo test`, re-diffed the three validator lists against the actual engine dispatch.
**Nature of this document:** read-only assessment converted into a fix backlog. No source files were modified.
**Scope notes:** J2V is greenfield from here on — **no compatibility with the old JS engine is required**. The earlier `code`/`shiki` → `rich-code` rename concern is therefore closed and is NOT in this backlog. `<narrator>` is implemented as of `5b2f92f`. Skill files are excluded.

---

## 1. Executive summary

| Metric | v3 audit (@ `a19b391`) | v4 (@ `5b2f92f`) |
|---|---|---|
| Corpus errors (25 example projects via `validate`) | 48 | **5** (all one root cause, see §2) |
| Corpus warnings | 573 | **420** (~400 from one cause, see §4) |
| Preset validator list vs engine | 14 listed / 49 errors & false positives | 50 listed / **1 phantom** (`bounceOut`) |
| CSS false-positive warnings | 142 (x/y) + more | unchanged: 27 props, ~410 declarations |
| Tests | 250 | **365**, 0 failures, 0 warnings |
| Corpus `duration` smoke | — | 24/25 OK; `narrator-demo.json` fails (§3) |
| Build | — | 0 warnings |

**All P0s from the v3 review are fixed** except two new P0s introduced by the fixes themselves:

- **P0-§2** — `${var}` in any typed field (`Color`, `LengthPercentage`) now hard-fails validation. `examples/showcase-mega.json` — his own flagship project — reports 5 errors. Validates-only failure (render works), but the gate is now closed on exactly the feature the DSL advertises.
- **P0-§3** — hyphens in node ids break the entire relative-time grammar (`until:`, `triggerBy`, `start`). `rust/examples/narrator-demo.json` — added in this very commit — does not load at all ("Parse error for time expression 'until:narrator-en@end'").

Everything else in §4–§7 is quality-of-work, not correctness blockers, but §4 is what an author/agent will see on every project.

---

## 2. P0-A — `${var}` breaks typed-field deserialization in the validator

### Symptom

```
$ j2v validate examples/showcase-mega.json
✕ Validation Failed (5 issues)
  • [/scenes/0]  Scene schema deserialization error: Unrecognized color format: '${darkCard}'
  • [/scenes/2]  … same …
  • [/scenes/11] … same …
  • [/scenes/12] … same …
  • [/scenes/13] … same …
```

Meanwhile `j2v duration` and `j2v render` on the same file **succeed** — variable substitution happens downstream in `resolver/variables.ts`-equivalent (`crates/j2v-types/src/variables.rs`), but the new structural pass runs **before** substitution, on the raw scene.

### Minimal repro

```json
{"meta":{"title":"t","width":400,"height":300,"fps":30},
 "variables":{"darkCard":{"value":"#101828"}},
 "scenes":[{"id":"s1","duration":"2s","nodes":[
   {"tag":"div","content":"hi","style":{"backgroundColor":"${darkCard}"}}]}]}
```

| Field (type) | `${darkCard}` result |
|---|---|
| `backgroundColor` / `color` / `borderColor` (Color) | `Scene schema deserialization error: Unrecognized color format` |
| `width` (LengthPercentage) | `Invalid length — use px, %, or a plain number` |
| `fontFamily` (plain string) | ✓ passes |

### Root cause

`crates/j2v-types/src/validator/structural.rs` (added in `5b2f92f`) does:

```rust
serde_json::from_value::<Scene>(scene_val.clone())
```

on the **unsubstituted** scene. `Color` (`values.rs`) and `LengthPercentage` reject `${…}` at deserialization time.

### Fix options (any one suffices)

1. **Reorder (cheapest):** run variable substitution on the project value before the structural check. Substitution lives in `crates/j2v-types/src/variables.rs`; call it on a scratch `serde_json::Value` and validate *that*, while continuing to validate the original for structural/root-key issues.
2. **Make deserializers variable-tolerant:** teach `Color::deserialize` and `LengthPercentage::deserialize` to accept any string starting with `${` as an opaque token that passes through. This also future-proofs any other call site that deserializes pre-substitution values.

Option 2 is the safer long-term choice: it fixes the invariant "a Style value may always be `${…}` before resolution" at the type level rather than relying on every caller substituting first.

### Done when

- `j2v validate examples/showcase-mega.json` → 0 errors.
- The minimal repro above → ✓ Valid.
- `examples/modular-demo/bundled.json` (180 warnings, uses variables heavily) does not regress.
- New unit test in `crates/j2v-types/tests/validator_tests.rs` covering `${var}` in a Color, a Length, and a plain string field.

---

## 3. P0-B — hyphens in node ids break the relative-time grammar

### Root cause (one bug, three symptoms)

`crates/j2v-timeline/src/parser.rs:83-98` — `parse_relative_components` scans for the **first** `+` or `-` and treats it as an offset sign. The comment on line 85 says the split must ignore `-` "preceded by 'e' or 'E' in float" — that carve-out was never implemented. There is no notion that `-` can be *inside* the id.

Then `try_parse_relative` (line 73) calls `.ok()?` and swallows the error, so **`triggerBy` silently fails too** instead of reporting it.

### Effects

| Expression | id | Result |
|---|---:|---|
| `duration: "until:speech_1@end"` | `speech_1` | ✅ OK |
| `duration: "until:outro@end"` | `outro` | ✅ OK |
| `duration: "until:card-1@end"` | `card-1` | ❌ `Missing or unknown unit in offset: '1@end'` |
| `duration: "until:hero-title@end"` | `hero-title` | ❌ `Missing or unknown unit in offset: 'title@end'` |
| `duration: "until:narrator-en@end|2s"` | `narrator-en` | ❌ same (even with pipe fallback) |
| `triggerBy: "narrator-en@start"` | `narrator-en` | ❌ `Invalid time value format` (swallowed by `.ok()?`) |

Full-repro script (each line is one project, run `j2v duration` on each):

```bash
# OK
{"scenes":[{"id":"s1","duration":"4s","nodes":[{"tag":"narrator","id":"speech_1","attrs":{"src":"a.wav"}},{"tag":"div","duration":"until:speech_1@end"}]}], ...}
# FAILS — error: Missing or unknown unit in offset: '1@end'
{"scenes":[{"id":"s1","duration":"4s","nodes":[{"tag":"narrator","id":"card-1","attrs":{"src":"a.wav"}},{"tag":"div","duration":"until:card-1@end"}]}], ...}
# FAILS — error: Invalid time value format (triggerBy variant of the same root)
{"scenes":[{"id":"s1","duration":"4s","nodes":[{"tag":"narrator","id":"narrator-en","attrs":{"src":"a.wav"}},{"tag":"div","triggerBy":"narrator-en@start","duration":"1s"}]}], ...}
```

### Blast radius

Hits all three of the primitives the repo treats as load-bearing (`triggerBy`, `start` offsets, `until:<id>@<anchor>` durations). Kebab-case ids are the most natural convention for an agent writing new JSON, so this will be hit immediately. **`rust/examples/narrator-demo.json` (added in `5b2f92f`) does not load at all** — it uses `narrator-en` and dies on `until:narrator-en@end`. It is the only project in the 25-project corpus that fails `duration`.

### Fix

In `parser.rs`, change the sign scan so a candidate split is only accepted when:

- the character is `+` **or** `-`, AND
- the remainder after it parses as `<number><unit>` (`ms`/`s`/`m`/`f` suffix grammar already at lines 106–116).

If the remainder does not parse as a numeric offset, the sign is part of the id (unsupported in exemplars otherwise), so scan forward for the **next** `+`/`-`; if none, treat the whole string as `<id>[@<anchor>]` with zero offset (current lines 120–122 behavior is then correct).

Everything downstream (`parse_relative_components` sanity, `TimeValue::Relative`, `DurationValue::Until`) is already sound; only the split point is wrong.

### Done when

- All five forms in the table above parse.
- `j2v duration examples/narrator-demo.json` succeeds.
- New parser tests: hyphenated id with `@start`, hyphenated id with `+ 0.3s` offset, hyphenated id inside `until:…|2s`, negative offset `until:x@end - 0.5s` still works (make sure a *real* negative offset like `end - 0.5s` still splits after the id).

---

## 4. P1-A — CSS three-list drift: remaining ~400 false warnings and 22 phantom properties

This is now the entire warning budget (420 total; ~400 of them are this). Three divergent lists exist; authors see one of the two bad halves on every project.

### The three lists

| List | Count | Defined by |
|---|---:|---|
| `Style` struct fields (serde — what actually parses/opera­tes) | 132 | `crates/j2v-types/src/style.rs` |
| `KNOWN_CSS_PROPERTIES` (validator warnings) | 127 | `crates/j2v-types/src/validator/fuzzy.rs:85` |
| JS-engine surface (browser) | open-ended | no-care now |

### Diff A — renderer handles, but validator WARNS (false-positive budget, 27 items)

```
backgroundBlendMode, backgroundClip, baselineShift, borderCollapse, borderSpacing,
captionSide, clipPath, fontFeatureSettings, fontVariantNumeric, lineClamp, mask,
maskImage, maskPosition, maskRepeat, maskSize, maxLines, mixBlendMode, tableLayout,
textDecorationColor, textDecorationStyle, textDecorationThickness, textStroke,
textStrokeColor, textStrokeWidth, textWrap, x, y
```

Heaviest by usage in the corpus: `x` (77) and `y` (77) — **these are genuinely wired** (`j2v-layout/src/converter.rs:141,154-155`) and are the most common positional style an author writes — then `backgroundClip` (19), `mixBlendMode` (18), `textDecorationStyle` (18), `fontVariantNumeric` (17), `textDecorationColor` (17), `textStroke` (16), `lineClamp` (14), `textWrap` (14), `textDecorationThickness` (14), `baselineShift` (14), `backgroundBlendMode` (13), `fontFeatureSettings` (12), `maxLines` (12), `textStrokeColor` (12), `textStrokeWidth` (12), `borderCollapse` (6), `captionSide` (2), `borderSpacing` (1), `tableLayout` (1), `clipPath` (1), `maskImage` (1).

### Diff B — validator BLESSES, but serde silently DROPS (silent no-op, 22 items)

```
boxSizing, gridAutoColumns, gridAutoFlow, gridAutoRows, gridColumnEnd, gridColumnGap,
gridColumnStart, gridGap, gridRowEnd, gridRowGap, gridRowStart, gridTemplateAreas,
justifyItems, justifySelf, objectPosition, order, overflowX, overflowY, pointerEvents,
userSelect, visibility, wordBreak
```

Failure mode: `style: {"visibility": "hidden"}` **passes validation** and then renders a **visible** node. No diagnostic anywhere. With greenfield content unrestricted by a legacy corpus, these will be leaned on and will keep failing silently.

### Fix (two parts)

1. **Stop the drift mechanically.** Derive `KNOWN_CSS_PROPERTIES` from the `Style` struct itself — e.g. a `build.rs`/macro or a unit test that reflects over `Style`'s serde field names and asserts equality with `KNOWN_CSS_PROPERTIES`. Better: replace the hand list with a generated one so the compiler-to-test link can never rot again. This alone removes ~410 of 420 current warnings.
2. **Triage the 22 phantom properties explicitly**, per item:
   - *Implementable for free in Taffy* (converter.rs mapper only): `justifyItems`, `justifySelf`, `boxSizing` (Taffy 0.7.x has native `box_sizing` field), `inset` (not in this list but note it).
   - *One early-return each in `painter.rs` / text path:* `visibility`, `overflowX`, `overflowY`, `wordBreak`.
   - *Real features:* `order` (needs child pre-sort before Taffy — see rust-plan/update/CSS-GAP-ANALYSIS.md Tier 1), `objectPosition`, `gridTemplateAreas`, the `grid*` shorthands.
   - *Interactive-only, drop:* `pointerEvents`, `userSelect` — remove from the list (they mislead authors).
   Until implemented, each triaged property should move to an explicit "declared but ignored → warning with that exact wording" bucket (not "unknown"), so the failure mode is loud.

### Done when

- Corpus warnings ≤ ~30 (only the phantom warnings + table §5 + minor §6 items remain).
- Unit test asserts `KNOWN_CSS_PROPERTIES` == serde field names of `Style` (or the generated list), so drift is a compile/test failure.
- `visibility: hidden` produces a validation error/warning naming the property rather than rendering visibly.

---

## 4. P1-B — table vocabulary: validator contradicts its own renderer

Three sub-fixes, all in `crates/j2v-types/src/validator/`:

1. **`fuzzy.rs:216` `KNOWN_TAGS`** — add `thead`, `tbody`, `tfoot`, `caption`, `colgroup`. The renderer's `table_node.rs:73` `TABLE_TAGS` already has all 10 tags (`table, thead, tbody, tfoot, tr, th, td, caption, colgroup, col`) and fully implements them; only the validator list is stale (7 warnings: colgroup 3, tbody 3, caption 2, thead 2, tfoot 2).
2. **`nodes.rs:308-320` `<table>` child rule** — currently `if ch_tag != "tr" && != "col" && != "colgroup"` → *"Direct children of <table> must be <tr> rows"*, which fires on `thead`/`tbody`/`tfoot`/`caption` (9 warnings) even though those layouts are implemented downstream. Accept `{tr, thead, tbody, tfoot, caption, colgroup, col}`.
3. **`fuzzy.rs` `col` classification** — `col` is listed under *Containers & Layout* in `KNOWN_TAGS` but `is_table_internal_tag("col")` forces `display: none` outside a table (`layout_bridge.rs:350`). Move it next to the table tags, or warn on out-of-table use, so an author isn't told the tag is fine and then gets an invisible node.

### Done when

`examples/table-node-demo.json` and `examples/showcase-mega.json` table-family warnings = 0; `<col>` outside a table gets an explicit warning saying it is inert there.

---

## 5. P2 — small correctness/consistency items

Each is ≤ half a day. Not blocking, but all are exactly the kind of subtle defect earlier audits found.

| # | Item | Where | Fix sketch |
|---|---|---|---|
| 5.1 | `bounceOut` is a phantom preset: validator lists it (`fuzzy.rs` KNOWN_ANIMATION_PRESETS), engine lacks it | `crates/j2v-animation/src/presets.rs` | Add the `bounceout =>` arm mirroring `bouncein` (or drop from the list). Prefer implementing: TS-side reference exists in `packages/core/src/animation/presets.ts` for the tween semantics. |
| 5.2 | `layout_bridge.rs` atomic-tag list omits `callout`, `cursor`, `compare`, `waveform`, `captions` | `crates/j2v-render/src/layout_bridge.rs:356-366` | Add the five tags to the `matches!` exclusion list so Taffy doesn't measure their `content` as text while the painter draws chrome. Currently any of these carrying `content` measures wrong. |
| 5.3 | `ImageCache` HTTP fetch: no timeout, no retry, no `error_for_status()` | `crates/j2v-render/src/assets.rs:37-42` | Build one `reqwest::blocking::Client` with `.timeout(Duration::from_secs(15))` and `.error_for_status()`; a 404 should be a named error, not "Failed to decode image data". Contrast: `fonts.rs:263-267` already does all of this. |
| 5.4 | Caption/Konsole `.cast` sources ignore `base_dir` and reject remote | `crates/j2v-render/src/captions_node.rs:518-533`, `crates/j2v-render/src/terminal_node.rs:1147-1160` | Thread `base_dir` through like every other cache does (`j2v-cli/src/main.rs:554-562` shows the pattern); resolve relative paths against the **project dir**, not process CWD. Optionally allow `http(s)://` for `.srt`/`.vtt`/`.cast` via the same `reqwest` client as 5.3. |
| 5.5 | `j2v-3d` ABI lacks `catch_unwind` | `crates/j2v-3d/src/abi.rs:27` | Mirror `crates/j2v-math/src/abi.rs:37`: wrap the `render_frame` body in `catch_unwind(AssertUnwindSafe(...))`, return code `-2` with the panic message. A panic inside vendored Kiss3d/WGPU currently unwinds across `extern "C"` (UB). |
| 5.6 | `data:` URIs unsupported for raster images and audio | `assets.rs:44-57`, `j2v-audio/src/decode.rs:206-208` | sniff `data:` prefix → base64-decode then feed the existing decoders. JS supported this property-class everywhere; only SVG and QR logos are handled in Rust today. |
| 5.7 | Chart `attrs.src` (CSV/JSON fetch + parse) unimplemented | `crates/j2v-render/src/chart_node.rs:66-68` | `parse_data_items` only reads inline `attrs.data`. Optional convenience, skip if an LLM author never uses it — but if kept unimplemented, add a validator warning "<chart> attrs.src is not supported in the native engine" so it fails loudly. |
| 5.8 | Greenfield vocabulary decisions (design, not port): `hr` renders invisible (no border painted), `ul`/`ol` render no list markers, `li`/`strong`/`em` are generic text with unknown-tag warnings, `void` anchor works only by accident | `painter.rs` dispatch | Every one is already *treated* as a container/text by the painter (`_ => {}` arm); to make them first-class: add the tag names to `KNOWN_TAGS`, then in the painter either (a) give `hr` a default border draw, (b) give `ul`/`ol`/`li` default interior `paddingLeft`/marker glyph, or (c) explicitly document them as inert and stop warning. Pick one behavior per tag; do not leave them half-fallback. |

---

## 6. Known architectural boundary (NOT fixable by rendering work — context only)

Recorded so the next agent doesn't burn time on it: the Rust engine is a **pure batch CLI + stdio MCP server**. Verified across all 10 crates: no WASM target, no `wasm-bindgen`, no HTTP/socket server, no daemon, no engine-level FFI. The three `cdylib`s (`j2v-math`, `j2v-3d`, plus `libloading` dispatch) are plugins loaded *by* the renderer, not an embedding API.

| Rust CAN absorb via CLI | Rust CANNOT absorb without new work |
|---|---|
| server-side batch render / export / audio | in-browser live scrub preview (rAF loop) |
| validate / patch / inspect / duration / frame / strip / bundle / split / mcp | per-keystroke re-render with playhead preservation (studio) |
| exported MP4 download from any web app | Shadow-DOM geometry reads for direct manipulation |
| | node-registry / Zod introspection driving inspector forms |
| | `j2v preview` live-reload server |

If the studio/players ever need the native engine, the options are (a) a WASM target of `j2v-render` (Skia has one; `skia-safe` has `vulkan`/`gl` features but **wasm32 needs the `skia` wasm build path**, which is a separate spike), or (b) a long-lived frame-server process. Both are multi-week. Out of scope here.

---

## 7. Pragmatic next step: CI gate (30 min, headline value-per-minute)

A single script gate would have caught every P0 in v3 and v4. Add `rust/scripts/selfcheck.sh` (or an equivalent CI step) and run it per commit:

```bash
#!/usr/bin/env bash
set -e
cd "$(dirname "$0")/.."
cargo build -p j2v-cli 2>&1 | (! grep -i "warning")
cargo test --workspace -- --include-ignored 2>&1 | tail -n +1

# corpus: every example must (a) validate with 0 errors, (b) fully resolve
for f in examples/*.json ../examples/*/project.json ../examples/*/bundled.json; do
  [ -f "$f" ] || continue
  ./target/debug/j2v validate "$f" --json \
    | jq -e '.errors | length == 0' >/dev/null \
    || { echo "VALIDATE ERRORS in $f"; exit 1; }
  ./target/debug/j2v duration "$f" > /dev/null \
    || { echo "DURATION RESOLVE FAIL in $f"; exit 1; }
done
# optional deeper smoke (slow): render one short project end-to-end + frame-diff
# ./target/debug/j2v render examples/particles-demo.json --output /tmp/x.mp4 --json \
#   | jq -e '.success == true'
# ./target/debug/j2v frame examples/qrcode-node-demo.json -t 0.5s -o /tmp/qr.png
```

This directly encodes the v4 criterion: **"✓ Valid" ⇒ "will load" ⇒ "will render."** Add the per-probe regressions from §2 and §3 as tiny fixture JSON files under `crates/j2v-types/tests/fixtures/` once fixed, so they become permanent regression tests rather than ad-hoc shell checks.

---

## 8. Recommended execution order for the next agent

| Order | Item | Est. | Why first |
|---|---|---:|---|
| 1 | §3 hyphen fix (parser.rs sign scan) + tests | ~2 h | Unblocks `triggerBy` + `until:` + the narrator demo; single-file change |
| 2 | §2 `${var}` fix (reorder structural or variable-tolerant Color/Length deserialize) + tests | ~2 h | Unblocks `showcase-mega.json`, restores the flagship example to green |
| 3 | §4 CSS list generation from `Style` + triage of the 22 phantoms | ~1 day | Kills ~410 of 420 warnings; makes the validator authoritative again |
| 4 | §5 table vocabulary (10 min) | 10 min | Validator stops contradicting its own renderer |
| 5 | §7 CI gate | 30 min | Catches all of the above forever |
| 6 | §6 small items, in listed order | 0.5–1 d each | Quality; 5.3, 5.4, 5.5 are the ones most likely to bite in production |

---

## Appendix A — Evidence index (v4, @ `5b2f92f`)

| Claim | Evidence |
|---|---|
| P0-A: `${darkCard}` hard-fails validation on Color fields | `j2v duration` fails on `examples/showcase-mega.json` (12 uses of `${darkCard}`, 8 of `${glassBorder}`) with `Parse error for time expression` from `Unrecognized color format`. Isolated repro above. |
| P0-A: renders fine, only validation is affected | `j2v render examples/showcase-mega.json` → OK; error is validate-only. |
| P0-B: hyphen id breaks relative time | `j2v duration` on `retry` repros: card-1 / hero-title / narrator-en forms. Root: `parser.rs:90-98` takes first `+`/`-` as offset sign; `parse_relative_components` tries units on remainder. |
| P0-B: narrator-demo broken | `j2v duration examples/narrator-demo.json` → `Parse error for time expression 'until:narrator-en@end': Missing or unknown unit in offset: 'en@end'`. |
| P0-B: `triggerBy` also affected | Same root in `try_parse_relative` (`parser.rs:73-81`), error swallowed. |
| P0-1 (v3) fixed: f32-typed props no longer accept `"3px"` incorrectly | 13 of 17 migrated to `LengthPercentage`/`BoxEdges` in `style.rs`; remaining 4 (`flexGrow`, `flexShrink`, `aspectRatio`, `opacity`) are genuinely unitless — correct. |
| P0-2 (v3) fixed: qrcode/text+value | `qrcode_node.rs:186-187` reads `text` then `value`; `validator/nodes.rs:181-189` accepts either and says `text` (matches docs). |
| P0-3 (v3) fixed: animation presets | `KNOWN_ANIMATION_PRESETS` 14 → 50; diff vs `j2v-animation` = only `bounceOut` phantom, 0 omits. |
| Validator now deserializes scenes | `structural.rs` calls `from_value::<Scene>(scene_val)` — the root-cause fix. Side effect: introduced P0-A. |
| Corpus totals | 25 projects: 5 errors (showcase-mega §2), 420 warnings (≈400 from §4). 24/25 `duration` OK (narrator-demo §3). |
| Narrator/TTS | `j2v-audio/src/tts/` `sarvam.rs` `supertonic.rs` `routed.rs` `cache.rs`; language routing per `routed.rs:62`; MCP tools `list_voices` / `list_languages` — all new in `5b2f92f`. |
| 3D | `three_d_node.rs` fixed accordingly; `j2v-3d` ABI still lacks `catch_unwind` (§6.5). |
| Tests | 365 across 10 crates, 0 failures, `cargo build` 0 warnings. |
| Architectural wall | grep-across-crates: 0 hits for `axum/actix/warp/hyper/TcpListener/wasm-bindgen/[wasm-bindgen]`; `tokio` features in `j2v-cli/Cargo.toml:32` are `rt-multi-thread, macros, io-std` — no `net`. Studio's direct-manipulation stack (`apps/studio/src/lib/studio/state/studio.svelte.ts:1060-1092`) reads live Shadow-DOM geometry and re-renders on a 320 ms debounce; `ssr = false`, zero server endpoints. |

## Appendix B — Reproducing every §2 and §3 finding

```bash
cd rust
./target/debug/j2v validate examples/showcase-mega.json      # P0-A: 5 errors
./target/debug/j2v validate /tmp/mvp-var-repro.json          # minimal repro (§2 fixture)

./target/debug/j2v duration examples/narrator-demo.json      # P0-B: breaks here
./target/debug/j2v duration /tmp/p03-hyphen.json             # until:card-1@end → '1@end'

# CSS list drift
for f in examples/*.json; do ./target/debug/j2v validate "$f" --json; done \
  | python3 -c "… count 'Unrecognized style property' per section …"   # ~410

# Table vocabulary — same file, two contradictory diagnostics kinds:
./target/debug/j2v validate examples/table-node-demo.json \
  | grep -E "Unknown node tag '<(thead|tbody|tfoot|caption|colgroup)>'|must be <tr>"
```

Fixtures `mvp-var-repro.json` and `p03-hyphen.json` are reproduced inline in §2 / §3 respectively — copy them into `crates/j2v-types/tests/fixtures/` (and `j2v-timeline` for the parser one) when fixing so they become permanent tests rather than ad-hoc runbook steps.
