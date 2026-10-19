# READINESS-AUDIT-v5 — Re-review after the fix batch

**Baseline reviewed:** commit `4e5cb11` + the uncommitted fix batch in the working tree (18 modified files + `rust/scripts/selfcheck.sh`).
**Method:** every item from `READINESS-AUDIT-v4.md` was re-verified against the rebuilt binary — source inspection **plus** empirical runtime probes (rendered frames analyzed by pixel census, foreign-CWD path tests, ad-hoc fixture projects).

## Verdict

**Substantially ready.** Every P0 from v4 is fixed and verified. Corpus state:
`0 errors / 7 warnings` across all examples (was `5 errors / 420 warnings`), 369 tests / 0 failures / 0 build warnings, and every `j2v duration` passes.
One P1 remains (asset-relative paths for `<captions>`/`<terminal>`), plus a short tail of cosmetic/doc items.

---

## 1. P0s — all FIXED, verified empirically

| ID | Item | Evidence |
|----|------|----------|
| P0-A | `${var}` hard-failing typed fields (`Color`, `LengthPercentage`, …) | Fixed at the **type level** (deserializers pass `${...}` through): probed `backgroundColor`, `width`, `padding`, `letterSpacing`, `gap`, `borderRadius`, `fontFamily` with variable refs → all `✓ Valid`. The CSS-shorthand `padding: "16px 24px"` regression case also still passes. `showcase-mega.json` (the flagship, 20× `${var}` refs) → **0 errors**. |
| P0-B | Hyphens in node ids breaking `parse_relative_components` | Probed `until:narrator-en@end`, `until:card-1@end`, `until:...@end\|2s`, `triggerBy=narrator-en@start`, `@start + 0.3s`, `until:...@50%`, and a **real negative offset** `until:narrator-en@end - 0.5s` → all parse correctly (only genuinely-undefined ids are rejected, which is correct). `examples/narrator-demo.json` `duration` → OK. |
| (v4 §4) | CSS three-list drift (validator 127 vs Style 132) | Resolved **structurally**: Style struct fields = validator list = **132**, zero drift in both directions (derived, not hand-synced). The 15 phantom props (`boxSizing`, `visibility`, `order`, `objectPosition`, `wordBreak`, …) were **removed from the blessed list** and now emit a precise warning: *"Style property 'X' is not supported by the native engine"* — verified live. This is exactly the "loud, not silent" behavior asked for. |
| (v4 §5.B) | Table tag vocabulary contradiction | `KNOWN_TAGS` 43 → 54 (adds `thead`/`tbody`/`tfoot`/`caption`/`colgroup`/`col` + `hr`/`ul`/`ol`/`li`/`strong`/`em`); `validator/nodes.rs:326` `<table>`-child rule now matches the same set. Contradiction gone. |
| (v4 §5.1) | `bounceOut` phantom preset | Implemented (`presets.rs:190`). Preset list: 50 listed vs 49 implemented — the 1 delta is the `<rich-code>`-exclusive `typing`, which is now a *correct* warning. |

## 2. v4 §5/§6 small items — verified

- **§5.2 layout_bridge atomic list:** `callout`, `cursor`, `compare`, `captions`, `waveform` all present ✅
- **§5.3 ImageCache:** 15 s timeout + `error_for_status()` ✅ (same pattern applied in captions/terminal HTTP branches too)
- **§5.5 3d `catch_unwind`:** present (`j2v-3d/src/abi.rs:57`) ✅
- **§5.6 `data:` URIs:** handled for images (`assets.rs:41`) **and** audio (`decode.rs:189,245`) ✅
- **§5.7 chart `attrs.src`:** contract settled by documentation — validator emits a warning *"attrs.src is not supported … provide series inline via attrs.data"* ✅ (consistent, no acceptance/rendering contradiction left)
- **§7 CI gate:** `rust/scripts/selfcheck.sh` exists and **passes**: build → `cargo test --workspace` → per-example `validate --json` (0 errors) + `duration`. This gate would have caught both v4 P0s. ✅
- **§5.8 hr/ul/li:** rendered as generic blocks — `hr` paints its box (720 px yellow bar at exact 180×4), `ul>li` paints child text. No bullet/number semantics; acceptable, document (see §4.3 below).

## 3. Remaining issues (hand-off backlog)

### P1 — `base_dir` not threaded into `<captions>` / `<terminal>` file loads (§5.4, still open)

`captions_node.rs:537` and `terminal_node.rs:1155` call `std::fs::read_to_string(s)` on the **raw** `attrs.src` string. All other loaders (`AudioCache`, `ImageCache`, `VideoCache`, `LottieCache`, `SvgCache`, `FontRegistry`, `TtsManager`) already receive the project `base_dir` (`j2v-cli/src/main.rs:592-600`) — these two were missed.

**Proven empirically:** a `<captions src="subs.srt">` fixture renders cues (935 bright px) when CWD == project dir, and is **silently blank** (0 px) when run as `j2v frame ../proj/p.json` from a foreign CWD.

Fix: join `base_dir` (the pattern is right there in `assets.rs:20` `with_base_dir`) before the `read_to_string`, or pre-resolve in main.rs the same way audio.src is. Add a regression fixture run from a foreign CWD.

### P2 — residual corpus warnings (7 total, triaged)

| File | Warning | Classification |
|------|---------|----------------|
| `examples/svg-test.json` ×4 | No `meta`; `width/height/fps` at root | **Legacy file shape.** Loader tolerates it (duration OK) but validator flags it. Migrate the example to the `meta` shape. |
| `examples/table-node-demo.json` | `span` on `<col>` | `<col span=2>` is a legit HTML attr but the renderer doesn't honor it (it honors `colspan`/`rowspan` on cells — `table_node.rs` docs). Suggest: validator message should say *"inert in native engine"* rather than *"unrecognized"*. |
| `examples/table-node-demo.json` | `<div>` with both `content` and `children` | Example authoring error — fix the example. |
| `examples/text-showcase-test.json` | `typing` preset on `<p>` | Correct warning (typing is `<rich-code>`-only); fix the example. |

### P3 — documentation polish

- `hr`/`ul`/`li` render as plain blocks/text without list semantics (no bullets, no numbering). Fine, but state it in `rust/README.md`.
- Still-unlisted `KNOWN_TAGS` tags (`pre`, `blockquote`, `figure`, `figcaption`, `section`, `br`, `void`) intentionally warn as unknown — document this as the deliberate "implement-on-demand" list.
- `<strong>`/`<em>` block nodes paint plain text (no weight/style change on the block itself; inline `strong` inside table/HTML-rich cells is supported).

### P0-holdover (environment-blocked, unchanged from v4)

Release-build perf comparison (~4× slower than Chrome claim from v3) still **unverified** — this 2-core/4 GB host cannot produce a release build. Measure on real hardware before making perf a gate criterion.

## 4. Final state snapshot

- Corpus: **0 errors / 7 warnings** (all triaged above), all `j2v duration` pass.
- Tests: **369 passed / 0 failed** across 24 test binaries; clean build, 0 warnings.
- Gate: `bash rust/scripts/selfcheck.sh` → green.
