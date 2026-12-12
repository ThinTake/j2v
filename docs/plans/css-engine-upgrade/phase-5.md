# Phase 5: Documentation, Skill Sync, Visual Regression & Benchmarks

**Prerequisites:** Phases 1–4 complete and green.  
**Goal:** Document every new CSS capability in both human reference docs and agent docs, regenerate synced skill files, verify end-to-end rendering visually in `.j2v/`, confirm zero hot-path performance regression, and pass `scripts/selfcheck.sh`.

---

## 1. Documentation & Skill Updates

### Step 5.1 — Update Reference Docs (`docs/reference/css-styles.md`)
Update the existing sections (do NOT break existing anchors or remove the 12 built-in `.animate-*` class entries checked by `j2v-css`'s `builtin_utility_classes_are_documented` unit test!):
1. **Units & Math Functions:** Document `calc()`, `min()`, `max()`, and `clamp()`, including supported units (`px`, `em`, `rem`, `vw`, `vh`, `vmin`, `vmax`, `%`, `deg`/`rad`/`turn`), same-unit rules, and division-by-zero safety.
2. **CSS Custom Properties (`--*` & `var()`):** Document `:root { --token: value; }`, tree inheritance, per-node overrides, `var(--token, fallback)` (including nested fallbacks), and usage in inline objects, inline strings, stylesheets, and `@keyframes`.
3. **Global Stylesheets (`project.styles`):**
   - Replace the old "Pseudo-classes, attributes, and sibling combinators are skipped" note with the full supported Selectors Level 4 list (`+`, `~`, `[attr]` operators including `[role="..."]` / `[surface="..."]`, `:root`, `:empty`, `:first-child`, `:last-child`, `:only-child`, `:nth-child()`, `:nth-last-child()`, `:nth-of-type()`, `:not()`, `:is()`, `:where()`).
   - Document unsupported interactive pseudo-classes (`:hover`, `:focus`, `:active`) and pseudo-elements (`::before`, `::after`) which emit diagnostics and never match statically.
   - Document CSS Nesting (`&` and implicit descendant nesting), `@media` (evaluated against `meta.width` / `meta.height` / `orientation` / `aspect-ratio`), `@supports`, `@layer`, and `!important` precedence.
4. **CSS `@keyframes` Animations:**
   - Add the newly animatable paint properties (directional borders, `textShadow`, `textStrokeColor`/`Width`, `textDecorationColor`/`Thickness`, `wordSpacing`, `backgroundPosition`/`Size`, `maskPosition`/`Size`, discrete `visibility`/`mixBlendMode`/`borderStyle`).
   - Document `animationComposition` (`add` default vs `replace`) and `:root` `var()` inside `@keyframes`.

### Step 5.2 — Update Agent Cheatsheet (`docs/agent/css-styles.md`)
- Mirror the new capabilities concisely in `docs/agent/css-styles.md` (keeping all `.animate-*` class listings intact).
- Check if `docs/agent/SKILL.md` mentions any outdated selector or `var()` limitation; if so, update `docs/agent/SKILL.md` (never edit `skills/` directly!).

### Step 5.3 — Sync Skills & Run Pre-Build Doc Integrity Gate
```bash
cargo build -p j2v-cli
./target/debug/j2v skill install --skill all --force
python3 scripts/check-docs.py
```
Confirm `check-docs.py` exits with code `0` and zero warnings/errors.

---

## 2. End-to-End Visual Smoke Test (Scratch Outputs Only in `.j2v/`)

Create `.j2v/css-upgrade-smoke.json` (remember `.j2v/` is git-ignored — NEVER place scratch files in `examples/` or repo root!) exercising every new Phase 1–4 feature in one 1920×1080 3-second scene:

1. `:root { --brand: #2563eb; --accent: #f97316; --gap: 24px; }`
2. `@layer base, theme;` verifying `theme` overrides `base` even with lower specificity.
3. `@media (orientation: landscape) and (min-width: 1200px)` applying a dark card grid layout.
4. CSS Nesting: `.deck { padding: calc(2rem + 8px); & > .card:nth-child(even) { border-color: var(--accent); } }`.
5. Attribute selector `[data-featured="true"]` and sibling combinator `.card + .card`.
6. Typography with `font-size: clamp(24px, 3vw, 56px)`.
7. `@keyframes` using `var(--accent)` on `border-top-color` and `box-shadow`, plus layered `animation: float 2s ease-in-out infinite, wiggle 1s ease-in-out infinite;` alongside a second card using `animation-composition: replace`.

Run validation and render a contact sheet:
```bash
mkdir -p .j2v
./target/debug/j2v validate .j2v/css-upgrade-smoke.json --json
./target/debug/j2v strip .j2v/css-upgrade-smoke.json -n 6 -c 3 -o .j2v/css-upgrade-strip.png
```
Verify:
- `j2v validate` returns zero errors and zero unexpected warnings.
- `.j2v/css-upgrade-strip.png` generates cleanly without panics.

---

## 3. Performance Regression & Full Self-Check

1. Run render profiling on an existing benchmark example to confirm zero hot-path slowdown:
   ```bash
   J2V_PROFILE=1 ./target/debug/j2v render examples/text-showcase-test.json -o .j2v/profile.mp4
   ```
2. Run the full workspace test suite and repository self-check:
   ```bash
   python3 scripts/check-docs.py
   cargo test --workspace
   bash scripts/selfcheck.sh
   ```
3. Inspect `git status` and `git diff Cargo.lock`:
   - Confirm zero untracked files outside `.j2v/`.
   - Confirm `Cargo.lock` has zero newly downloaded external crates (only workspace dependency links).
   - Mark Phase 5 `[x]` in `docs/plans/css-engine-upgrade/README.md`.
