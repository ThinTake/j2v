# READINESS-AUDIT-v6 — Final re-review (closure)

**Baseline reviewed:** commit `f2e6129` ("fix: resolve readiness audit v4 issues…") + the latest uncommitted fix batch (`captions/terminal base_dir`, `painter.rs`, `validator/nodes.rs`, 3 examples, `README.md`).
**Method:** re-verified every item from `READINESS-AUDIT-v5.md` against a fresh rebuild — source inspection plus empirical runtime probes (pixel-census frame analysis, foreign-CWD path tests, MCP handshake, corpus census).

## Verdict

**READY — all actionable findings from v4/v5 are closed.** No regressions detected.

Final measured state:

| Check | Result |
|-------|--------|
| Corpus (26 projects: `rust/examples/*` + `../examples/*/project.json` + `bundled.json`) | **0 errors / 0 warnings**, all `j2v duration` OK |
| Test suite | **371 passed / 0 failed** (up from 369), clean build, 0 warnings |
| `bash scripts/selfcheck.sh` (build → tests → validate + duration per example) | **green** |
| MCP stdio server | initializes correctly (`initialize` handshake → capabilities.tools) |
| v4/v5 regression probes (`${var}` typed fields, hyphenated ids, real negative offsets) | all still pass |

## v5 findings — resolution evidence

### P1 · `base_dir` for `<captions>` / `<terminal>` — **FIXED (empirically proven)**

`painter.rs` now threads `image_cache.base_dir()` into both paint calls; `load_file_cues(src, base_dir: Option<&Path>)` (`captions_node.rs:520`) and the terminal cast loader (`terminal_node.rs:1157`) join base_dir before `read_to_string`.

Re-ran the exact foreign-CWD probe that failed in v5:

| Probe | v5 | now |
|-------|----|-----|
| relative `src="subs.srt"`, CWD = project dir | 935 px — cues rendered | 935 px ✓ |
| relative `src="subs.srt"`, CWD = foreign dir (`j2v frame ../proj/cp.fix.json`) | **0 px — silently blank** | **935 px ✓** |

A regression test (`test_render_terminal_node_with_base_dir`, `terminal_node.rs:1678`) protects it going forward.

### P2 · residual corpus warnings — **ALL CLEAR (0/0)**

- `examples/svg-test.json`: migrated to the canonical shape (`version` + `meta.title/width/height/fps`) — 4 warnings gone.
- `examples/table-node-demo.json`: `<col span="2">` replaced by two explicit `<col>` entries; the `content`+`children` conflict was restructured correctly (content moved down one level, not deleted).
- `examples/text-showcase-test.json`: `typing` → `typewriter` (a valid preset — better than removing the effect).
- Validator wording for `<col span>` now reads *"inert in the native engine; use `attrs.colspan` on cells"* with a concrete suggestion — exactly the recommended fix.

### P3 · documentation polish — **DONE**

`rust/README.md` gained an "HTML Vocabulary & Block Semantics" section covering: the full table-tag model with the `<col span>` inertness caveat; `<hr>` as a styled divider; `<ul>/<ol>/<li>` as vertical blocks with the no-auto-bullets caveat; `<strong>/<em>` as plain-text blocks (set `fontWeight`/`fontStyle` or use inline markup); and the deliberate implement-on-demand tag list (`pre`, `blockquote`, `figure`, `figcaption`, `section`, `br`, `void`).

## Only open item (unchanged, environment-blocked)

**Perf A/B (JS engine vs Rust, release profile).** The v3 claim "~4× slower than Chrome, RSS ~10× over target" remains unverified — this 2-core / 4 GB host cannot produce a release build. Measure on real hardware before making perf a gate criterion. This is the sole remaining unknown.

## Leave-behind

- `rust/scripts/selfcheck.sh` is the standing regression gate; wire it into CI.
- The remaining warnings-free corpus + 371 tests + foreign-CWD fixture (`/tmp/opencode/proj/cp.fix.json` + `subs.srt`) make a compact smoke harness if expanded.
- Recommend committing the uncommitted fix batch (9 files) — it is fully verified and tested.
