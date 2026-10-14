# Code Node

Syntax-highlighted editor window in the Rust (`j2v`) engine. Tree-sitter highlighting via `lumis`, set in bundled Noto Sans Mono — no browser, no network fonts.

- Example project: `examples/code-node-demo.json`
- Rendered demo (60s, 720p, 9 scenes, every feature labeled on screen): `examples/assets/code-node-demo.mp4`
- Implementation: `crates/j2v-render/src/code_node.rs` (window, single mode), `crates/j2v-render/src/code_morph.rs` (steps morph), `crates/j2v-animation/src/typing.rs` (human-typing cost model)

## 1. Minimal usage

```json
{
    "tag": "code",
    "attrs": { "language": "rust" },
    "content": "fn main() {\n    println!(\"hi\");\n}\n",
    "style": { "x": "140px", "y": "130px", "width": "1000px", "height": "500px" }
}
```

The source lives in `content` (or animated `content` — painter prefers the animated value when present). Position and size come from `style` like every other node: `x`, `y`, `width`, `height`. There is no intrinsic size — always give an explicit rect. Tabs expand to 4 spaces, `\r\n` normalizes to `\n`.

The window chrome is fixed: 16px rounded rect (`#121624f2` fill, subtle border), 44px header (`#0d0f1afa`) with macOS traffic lights, divider line, and a title (see §3). Body text is Noto Sans Mono 500 at `fontSize` (default `20`), line height 1.55×. Line numbers are Noto Sans Mono at 0.85× size.

## 2. Attr reference

| Attr | Type | Default | Applies to | Meaning |
|---|---|---|---|---|
| `language` / `lang` | string | `"rust"` | both | Highlight language; names, aliases, extensions (`rs`, `ts`, `tsx`, `jsx`, `sh`, `yml`, `md`, `.rs`). Unknown → `PlainText`, no error (§4). |
| `theme` | string | `"onedark"` | both | lumis theme name (`themes::get`). 120+ bundled Neovim themes. Unknown → `onedark` (§5). |
| `title` / `filename` | string | per language (§3) | both | Header title text. |
| `fontSize` | number | `20` | both | Code point size. Line height = `fontSize × 1.55`. |
| `showLineNumbers` | bool | `true` | both | Gutter with true source numbers. `false` leaves a 20px pad. |
| `highlightLines` | int[] | `[]` | both | 1-based source lines with a highlight band + accent bar (§6). |
| `wrap` | bool | `true` | both | Soft-wrap long lines (§7). `false` = classic single-line clipping. |
| `showScrollbar` | bool | `true` | both | Scrollbar thumb when content overflows (§8). |
| `startLine` | int (1-based) | `1` | both | First visible source line. Clamped to `[1, total]`. |
| `scrollFrom` / `scrollTo` | int (1-based) | `startLine` | both | Animated scroll endpoints (§8). |
| `scrollDelay` | time string | `"0s"` | both | Wait before the scroll starts. |
| `scrollDuration` | time string | `"3s"` | both | Scroll length. Same grammar as everywhere: `"5s"`, `"500ms"`, `"90f"`. |
| `typing` | bool | `false` | single only | Typewriter reveal (§9). **Ignored in steps mode** — the reveal and the morph fight over the same entering tokens. |
| `typingSpeed` | chars/sec | `40` | single only | Explicit pace; wins over `typingDuration`. |
| `typingDuration` | time string | `total / 40` | single only | Nominal duration; the last char lands exactly on time either way. |
| `typingDelay` | time string | `"0s"` | single only | Wait before typing starts. |
| `humanize` | 0–1 | `0.7` | single: typing jitter; steps: morph stagger | `0` = metronome / lockstep, `1` = full human ripple (§9, §10). |
| `typingSeed` | int | `7` | single only | Deterministic jitter seed. Same project + same frame = byte-identical pixels. |
| `caret` | bool | `true` | single only | Block caret while typing is in progress. |
| `caretColor` | `#rrggbb` / `#rgb` | `#e3e8f0` | single only | Caret fill. |
| `codeSteps` | string[] | — | steps only | 2+ source snapshots to morph between (§10). Presence of a non-empty array switches the node into steps mode. |
| `step` | float | `0` | steps only | Static/animated step selector, 0-based, clamped to `[0, n-1]` (§10). |
| `stepFrom` / `stepTo` | int (0-based) | `step` | steps only | Timed morph endpoints. |
| `stepDelay` | time string | `"0s"` | steps only | Wait before the morph starts. |
| `stepDuration` | time string | `"0.8s"` | steps only | Morph length. |
| `morphSeed` | int | `typingSeed` → `7` | steps only | Stagger seed; falls back to `typingSeed`, then `7`. |

Time strings everywhere reuse the timeline grammar (`"0.5s"`, `"500ms"`, `"24f"`).

## 3. Title

Explicit `title` (or `filename`) wins. Otherwise a per-language default:

```json
{ "tag": "code", "attrs": { "language": "python" }, "content": "..." }
```

renders the header as `app.py`. Other defaults: `main.rs`, `index.ts`, `script.js`, `Cargo.toml`, `config.yaml`, `run.sh`, `index.html`, `style.css`, `App.svelte`, `App.vue`, `main.go`, `query.sql`, `README.md`, `main.c`, `main.cpp`, `Main.java`, `main.swift`, `Main.kt`, `main.zig`, `app.rb`, `index.php`, `main.lua`, `data.xml`, `Dockerfile` — anything else gets `code`.

```json
{ "tag": "code", "attrs": { "language": "rust", "title": "demo — step 2" }, "content": "..." }
```

## 4. Languages

Resolution is case-insensitive, strips a leading dot, and goes through lumis `FromStr` — names, aliases, and extensions all work:

```json
{ "attrs": { "language": "rs" } }
{ "attrs": { "language": "tsx" } }
{ "attrs": { "lang": ".py" } }
```

`language` and `lang` are interchangeable (`language` wins if both are present). The build enables the web / system / backend bundles plus toml, yaml, markdown, svelte, vue, swift, dockerfile, scss, xml, lua (~40 languages). Common values: `rust rs typescript ts tsx javascript js jsx mjs python py go bash sh zsh json json5 toml yaml yml markdown md svelte vue html css scss swift kotlin java c cpp ruby php lua sql dockerfile xml`.

Unknown values fall back to `PlainText` — default-foreground text, no error, no warning:

```json
{ "attrs": { "language": "cobol-gibberish" } }
```

## 5. Themes

```json
{ "attrs": { "language": "rust", "theme": "dracula" } }
```

Default is `onedark`. Any name `lumis::themes::get` knows works (120+ bundled Neovim themes, e.g. `dracula`, `catppuccin_mocha`, `tokyonight`, `gruvbox`, `nord` — enumerate with `themes::available_themes()`). Token colors come from the theme's `fg` per tree-sitter scope; unstyled spans use the onedark `fg` `#abb2bf`. Bold/italic come from the theme style for the scope. Unknown theme names silently keep `onedark`.

## 6. Line numbers and highlight bands

```json
{
    "attrs": {
        "language": "typescript",
        "highlightLines": [6, 7],
        "fontSize": 20
    }
}
```

Numbers show true 1-based source lines — scrolling, wrapping, typing, and morphs never renumber them. The gutter auto-widens with digit count (floored at the classic 56px, so files under ~1000 lines look identical); numbers right-align 14px inside the gutter and vertically center on their row. Wrapped continuation rows repeat no number. `showLineNumbers: false` drops the column entirely.

A highlighted line gets a translucent cyan band (`#38bdf726`) spanning the full window width plus a 3.5px accent bar on the left edge; its number brightens. Bands span the full visual height of the line, including wrapped rows.

## 7. Wrapping

```json
{ "attrs": { "wrap": true } }
{ "attrs": { "wrap": false } }
```

Default `true`: each source line lays out as one paragraph at the code-column width and soft-wraps with highlighting intact — band height, scroll math, and numbers all follow the wrapped rows. `false` lays out at 100 000px, so long lines run past the window edge and clip (classic behavior). In steps mode `wrap` feeds the morph's measured word layout instead, but the contract is the same: settled steps render bit-identical to single mode at the same width.

## 8. Scrolling

Vertical only (there is no horizontal scroll — `wrap: false` clips). The window shows a 16:9-style viewport: 44px header + 16px pad + rows until 10px above the bottom edge. Anything taller gets a scrollbar and a scroll position.

Static jump:

```json
{ "attrs": { "language": "rust", "startLine": 40, "fontSize": 18 } }
```

Animated glide (float line position, smooth sub-row pixels, linear ramp):

```json
{
    "attrs": {
        "language": "rust",
        "fontSize": 18,
        "scrollFrom": 1,
        "scrollTo": 45,
        "scrollDuration": "5s"
    }
}
```

`scrollFrom` defaults to `startLine` (itself default 1); `scrollTo` defaults to `scrollFrom`. Both clamp to `[1, totalLines]`. `scrollDelay` holds the start position first. Either key being present selects animated mode; otherwise `startLine` is the whole story. Without a clock (unit tests, static previews) animated scrolls render settled at `scrollTo`… in practice the `frame`/`render` path always supplies one.

Scrollbar: 5px rounded track (`white @ 12%`) inset 12px from the right edge, thumb (`white @ 35%`) sized `avail² / total` (min 24px) and positioned by scrolled fraction. Hidden when everything fits or `showScrollbar: false`.

## 9. Human typing (single mode only)

```json
{ "attrs": { "language": "bash", "typing": true, "typingSpeed": 60 } }
```

```json
{
    "attrs": {
        "language": "rust",
        "typing": true,
        "typingSpeed": 45,
        "humanize": 0.9,
        "typingDelay": "0.5s"
    }
}
```

Setting `typing: true` reveals the block through a seeded human cost model (`crates/j2v-animation/src/typing.rs`, a bit-exact port of the JS `typing.ts` `hash01` — verified against JS vectors):

- **Jitter.** Every char costs a base unit scaled by deterministic `hash01(index, seed)` jitter (±40% at full humanize). No RNG anywhere — frame-exact across runs.
- **Pauses.** After newlines ~6×, after `. , ; : ! ?` ~3×, at word starts ~1.4× — each scaled by `humanize`. `humanize: 0` keeps mild jitter but drops all pauses (metronome).
- **Normalization.** The budget is normalized so the **last char lands exactly** at the effective duration regardless of pauses.

Pacing knobs: `typingSpeed` (chars/sec, default 40) wins when positive; otherwise `typingDuration` (default `chars / 40`); `typingDelay` holds an empty window first. `typingSeed` (default 7) re-rolls the jitter pattern. Static renders (no clock) show the final state.

While typing is in progress a block caret (`fontSize × 0.55` wide, full line height) sits at the end of the revealed text, blinking at 1.6Hz on the **timeline clock** (`caret_visible_at`, so it freezes with pause/scrub — never wall-clock). `caret: false` hides it, `caretColor` recolors it. Typing auto-follows: unless you authored an explicit scroll, the window advances just enough to keep the caret visible.

Deliberate limits: typing and `codeSteps` morphs are mutually exclusive — `typing*` attrs are ignored in steps mode (the reveal gate and the morph phase fight over the same entering tokens; the morph won). Typing is char-based, so multibyte text survives; newlines cost nothing in the reveal itself because the pauses live in the cost model.

## 10. Step morphs (`codeSteps`)

```json
{
    "tag": "code",
    "attrs": {
        "language": "rust",
        "codeSteps": [
            "fn greet(name: &str) -> String {\n    format!(\"hi, {}!\", name)\n}\n",
            "fn greet(name: &str, loud: bool) -> String {\n    let msg = format!(\"hi, {}!\", name);\n    if loud { msg.to_uppercase() } else { msg }\n}\n",
            "fn greet(user: &User) -> String {\n    let msg = format!(\"hi, {}!\", user.name);\n    log::info!(\"greeted {}\", user.id);\n    msg\n}\n"
        ],
        "stepFrom": 0,
        "stepTo": 2,
        "stepDelay": "1s",
        "stepDuration": "3s"
    },
    "style": { "x": "140px", "y": "130px", "width": "1000px", "height": "500px" }
}
```

A non-empty `codeSteps` array switches the node into steps mode. Each step is highlighted independently, split into keyed word tokens (`scope + text + occurrence`, matched greedily in order with occurrence-qualified keys so repeated `x`s pair up correctly), and animated shiki-magic-move style:

- **Movers** (in both steps) glide position and lerp color across the whole morph.
- **Leavers** (only in `from`) fade + slide down 10px, finishing in the **first 40%**.
- **Enterers** (only in `to`) fade + slide up 10px, starting at **60%**.

Geometry is measured, not queried: every token width comes from a single-run Skia paragraph in Noto Sans Mono, rows flow greedily at the `wrap` width, and overlong tokens row-split by measured width — exact for the monospace face including emoji/CJK fallbacks. The manual layout runs even when settled, so morph boundaries never pop: a settled step renders **bit-identical** to the same source in single mode (regression-verified, diff 0).

Step selector: `step` is a direct float in `[0, n-1]` (0-based, clamped) — fractional values freeze mid-morph, which is how `frame --time` inspects them. `stepFrom`/`stepTo` (+ `stepDelay`/`stepDuration`, default `0.8s`) animate through it instead; presence of either key selects timed mode. Integers mean settled. The midpoint of a 0→2 morph passes through step 1 — by design, not interpolation error. `step` also accepts animated values from the animation system (`animated_attrs`), so keyframed step drives work.

Humanized stagger: `humanize` (default 0.7) + `morphSeed` (default `typingSeed`, then 7) give each token its own staggered sub-window via the same seeded `hash01`, so morphs ripple instead of moving in lockstep. Spread caps at 35% of the duration; `humanize: 0` recovers the uniform morph. `p = 0` and `p = 1` always render the exact endpoints regardless of stagger.

Scroll, numbers, bands, and scrollbar all follow the **target** layout during a morph. `typing*`/`caret*` attrs are ignored here.

Ripple example:

```json
{
    "attrs": {
        "language": "rust",
        "codeSteps": ["fn a() {}\n", "fn a(x: i32) -> i32 {\n    x * 2\n}\n"],
        "stepFrom": 0,
        "stepTo": 1,
        "stepDelay": "0.5s",
        "stepDuration": "1.5s",
        "humanize": 0.9
    }
}
```

## 11. Markup and special characters

Code text is embedded into inline markup (`<span color>`, `<b>`, `<i>`) for the paragraph builder. The span parser has no entity decoding, so `&` and `>` pass through raw — write `a&b`, `x < y > z`, generics, and HTML samples literally. The only rewrite: a `<` that would open a *known* formatting tag (`b i span br strong em u s del strike mark`) gets a zero-width space so the parser no longer recognizes it but nothing visible changes. `<main>`, `<div>`, `</span>` in sample code are therefore safe: unknown tags round-trip literally, known ones render as literal text. Alpha travels in 8-digit span colors (`#rrggbbaa`) — that is how token fades work.

## 12. Using the code node from the CLI

```bash
# Inspect any timestamp (mid-typing, mid-scroll, mid-morph)
./target/debug/j2v frame project.json --time 51.2s -o morph-mid.png

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: typing jitter, stagger, and highlighting are all seeded — the same timestamp renders byte-identical pixels every run. `frame` PNG export can feel slow on detailed code frames; that is the debug-build PNG encoder, not the renderer — the MP4 path is unaffected.

## 13. Authoring tips

1. **Size the window before tuning text.** `fontSize` 18–22 at a 1000px-wide window is the demo sweet spot; `fontSize: 18` buys ~15% more rows for long files.
2. **Keep punchlines out of the scroll gutter.** With `startLine`/`scrollFrom`, the first row clips fractionally mid-glide — lead with context, land on the payoff.
3. **Typing duration is a budget, not a speed limit.** Long file + short `typingDuration` = frantic burst; prefer `typingSpeed: 40–60` and let duration follow the text.
4. **One morph idea per step pair.** 0→1→2 reads better as two short morphs than one long 0→2 pass-through (the midpoint *is* step 1).
5. **Ripple is seasoning.** `humanize: 0.9` on morphs and typing alike; `0` when the code should feel mechanical.
6. **Highlight sparingly.** One or two `highlightLines` guide the eye; five is wallpaper.

## 14. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| No colors, all gray text | Unknown `language` fell back to `PlainText`, or unknown `theme` fell back to `onedark` with an unstyled scope. Check spelling (`typescript`, not `Typescript` — though case is normalized, typos are not). |
| `typing: true` does nothing in a `codeSteps` node | By design (§9): typing attrs are ignored in steps mode. |
| Morph midpoint shows unexpected code | `stepFrom: 0, stepTo: 2` passes *through* step 1 at 50%. Split into two morphs if you want A→B→C as distinct beats. |
| `startLine` shows the wrong line | Clamped to `[1, total]` — a `startLine` past EOF lands on the last line. Numbers are always true source numbers; check `wrap`, which changes rows-per-line but never numbers. |
| Long lines vanish on the right | `wrap: false` clips. Either widen the window or drop the flag (default `true`). |
| `<b>` in my code sample disappears | It renders as literal `<b>` text via the ZWSP break (§11) — if you see nothing, the issue is elsewhere (scroll window, typing budget). |
| Same timestamp, different pixels across runs | Should never happen — everything seeded. File it with the project JSON and timestamp. |
