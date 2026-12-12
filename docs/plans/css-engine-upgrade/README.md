# J2V Native CSS Engine Upgrade — Master Plan

**Goal:** Upgrade J2V's load-time CSS engine (`j2v-css`, `j2v-types`, `j2v-timeline`, `j2v-animation`, `j2v-layout`, `j2v-render`, `j2v-cli`) to support modern CSS authoring — CSS Nesting, `@media`, `@supports`, `@layer`, `!important`, Selectors Level 4 (`:nth-child`, `:not`, `:is`, `:where`, `[attr]`, `+`, `~`, `:root`, `:empty`), cascading custom properties (`--*` / `var()`), CSS math functions (`calc()`, `min()`, `max()`, `clamp()`), expanded `@keyframes` animations, plus Phase 6 mixed-unit layout `calc()` (via Taffy `0.16`), `::before`/`::after` virtual nodes, and CSS logical properties — with **zero overhead on the parallel Skia render loop**.

---

## 1. Architectural Rationale

- **Why not embed a headless browser engine (`cloudflare/kitesurf`, `blitz-dom`, `stylo`) in the core scene loop?**
  - J2V renders arbitrary frames in parallel (`frame = f(local_time)`) across custom video-first nodes (`chart`, `rich-code`, `diagram`, `3d`, `presenter`, `narrator`, `captions`, `lottie`). Browser DOM runtimes assume mutable stateful DOMs and real-time repaint loops.
  - `lightningcss = "1.0.0-alpha.72"`, `cssparser = "0.33.0"`, and `parcel_selectors = "0.28.3"` (Servo's selector matching engine) are **already locked in `/workspace/j2v/Cargo.lock`**.
  - Upgrading `j2v-css` and `j2v-types` directly unlocks 90%+ of real-world CSS ergonomics while keeping `j2v-render` 100% pure-functional, parallel, and zero-allocation.

---

## 2. How to Execute This Plan (For Coding Agents)

This plan is split into **6 self-contained phases**. Execute **one phase at a time**, in strict numerical order. Do NOT start the next phase until every checkbox and verification command in the current phase passes cleanly.

| Phase | Document | Scope | Primary Crates | Status |
| :--- | :--- | :--- | :--- | :---: |
| **Phase 1** | [`phase-1.md`](./phase-1.md) | Typed `Style` merge helpers + `lightningcss::StyleSheet` compiler (`@keyframes`, Nesting, `!important`, `@media`, `@supports`, `@layer`) | `j2v-types`, `j2v-css`, `j2v-timeline`, `j2v-cli` | [ ] |
| **Phase 2** | [`phase-2.md`](./phase-2.md) | Full Selectors Level 4 matching via already-locked `parcel_selectors 0.28.3` + `DomArena` | `Cargo.toml`, `j2v-css`, `j2v-timeline` | [ ] |
| **Phase 3** | [`phase-3.md`](./phase-3.md) | Cascading CSS custom properties (`--*` / `var()`) + `calc()`, `min()`, `max()`, `clamp()` evaluator | `j2v-types`, `j2v-css`, `j2v-timeline`, `j2v-cli` | [ ] |
| **Phase 4** | [`phase-4.md`](./phase-4.md) | Expanded `@keyframes` animatable properties, `:root` `var()`/`calc()` in keyframes, `animation-composition` | `j2v-types`, `j2v-timeline`, `j2v-animation`, `j2v-render`, `j2v-cli` | [ ] |
| **Phase 5** | [`phase-5.md`](./phase-5.md) | Reference & agent docs, skill sync, visual regression smoke test, profiling, full `selfcheck.sh` | `docs/`, `skills/`, `.j2v/` | [ ] |
| **Phase 6** | [`phase-6.md`](./phase-6.md) | Taffy `0.16` upgrade (mixed-unit `calc()`), `::before`/`::after` virtual nodes, CSS logical properties & RTL support | `Cargo.toml`, `j2v-types`, `j2v-css`, `j2v-layout`, `j2v-render`, `docs/` | [ ] |

---

## 3. Global Non-Negotiable Invariants (Read Before Every Phase)

1. **Zero-Allocation Render Hot Path:**
   - Never parse CSS, evaluate selectors, resolve `var()`, or clone `Node`/`Style` unconditionally inside `crates/j2v-render/src/painter.rs` (`paint_node_with_keyframes`).
   - All stylesheet compilation, selector matching, custom property inheritance, and math evaluation MUST finish at load time / timeline resolution (`apply_project_stylesheets` → `compute_node_styles_with_theme`).
   - Preserve `CSS_SPEC_CACHE` and `evaluate_css_transform_opacity_with_base`.
2. **Strict Workspace Crate Dependency Graph:**
   ```
   j2v-types
     └── j2v-css
           └── j2v-timeline
                 ├── j2v-animation
                 ├── j2v-layout
                 ├── j2v-template
                 └── j2v-render
                       └── j2v-cli / j2v-server / j2v-live-core
   ```
   - `j2v-types` MUST NOT depend on `j2v-css`, `lightningcss`, or `parcel_selectors`.
   - `j2v-css` MAY depend on `j2v-types`, `serde_json`, `lightningcss`, `parcel_selectors`, and `cssparser`.
3. **Dependency Discipline (`Cargo.lock`):**
   - **Phases 1–5:** Zero new external crates in `Cargo.lock`. Only promote `parcel_selectors = "0.28.3"` (already present in `Cargo.lock` as a dependency of `lightningcss 1.0.0-alpha.72`) to `[workspace.dependencies]` in Phase 2. Do not enable `lightningcss`'s `into_owned` feature (it pulls in `static-self`).
   - **Phase 6 only:** Upgrades `taffy` from `"0.7"` to `"0.16"` for native `CalcHandle` layout resolution. No other new external crates.
4. **Structured Errors / No Panics in Library Code:**
   - Never introduce `unwrap()`, `expect()`, or `panic!()` in non-test library code. Malformed CSS must record a `CssDiagnostic` and continue gracefully.
5. **Preserve Serde Contracts:**
   - Keep `#[serde(rename_all = "camelCase")]` and `skip_serializing_if` on all `Style` fields so empty maps/fields are omitted from JSON output and round-trip tests stay clean.
6. **Cascade Precedence Order (Lowest → Highest):**
   1. Tag UA defaults (`ua_text_defaults`) & inherited parent properties
   2. Brand theme (`theme.surfaces[node.surface]` → `theme.roles[node.role]`)
   3. Built-in animation utility sheet (`BUILTIN_ANIMATION_CSS`)
   4. Author stylesheets (`project.styles`): layered rules (declaration order of `@layer`) → unlayered rules; within same layer, sorted by `(specificity, source_order)`
   5. Inline `node.style` (normal declarations)
   6. `!important` author stylesheet rules: unlayered → layered in **reverse** `@layer` order; within same layer, sorted by `(specificity, source_order)`
   7. `!important` inline declarations (if present in inline CSS string)
7. **Ephemeral Artifacts Stay in `.j2v/`:**
   - Never leave `.png`, `.mp4`, `.webm`, `.wav`, or scratch `.json` files outside `.j2v/`.
8. **Pre-Build Doc Gate:**
   - Run `python3 scripts/check-docs.py` before final builds and after any edits under `docs/`.

---

## 4. Standard Per-Phase Handoff Protocol

At the end of every phase, the executing agent must:
1. Run all verification commands listed at the bottom of that phase file.
2. Confirm `git diff --stat` only touches files scoped to that phase.
3. Update the phase status checkbox in this `README.md` (`[ ]` → `[x]`).
4. Leave a concise handoff note summarizing any API signature changes or edge cases discovered so the next phase agent starts cleanly.
