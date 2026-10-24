# Rich Code Node (`<rich-code>`)

Syntax-highlighted code editor with support for inline control directives, tree-sitter highlighting via `lumis`, soft wrapping, humanized typewriter animation, animated vertical scrolling, and token-level code morphs. The editor frame is optional: by default the node renders code only, so a CSS background can supply the backdrop. Bundled with Noto Sans Mono — zero browser overhead, zero network fonts.

- Example project: `examples/rich-code-demo.json`
- Implementation: `crates/j2v-render/src/code_node.rs` (window, inline directives, single mode), `crates/j2v-render/src/code_morph.rs` (steps morph), `crates/j2v-animation/src/typing.rs` (human-typing cost model)

---

## 1. Minimal usage

```json
{
    "tag": "rich-code",
    "attrs": { "language": "rust" },
    "content": "fn main() {\n    println!(\"hi\");\n}\n",
    "style": { "x": "140px", "y": "130px", "width": "1000px", "height": "500px" }
}
```

The code source lives in `content` or `attrs.code` (animated `content` is preferred when present). Position comes from `style` (`x`, `y`); `width`/`height` are optional. When omitted the engine auto-sizes the box from the code itself: width shrink-to-fits the widest line (gutter + mono advance, clamped to the parent when `wrap` is on) and height fits every line plus frame/body chrome (clamped to the parent so long files scroll instead of overflowing). Explicit `width`/`height` always win when set. Tabs expand to 4 spaces, `\r\n` normalizes to `\n`.

By default the node is frameless (`showFrame: false`): it paints no editor background, border, header, traffic lights, or title. The code body starts 16px below the node's top edge. This lets a CSS `background`, `borderRadius`, or a surrounding container own the look:

```json
{
    "tag": "rich-code",
    "attrs": { "language": "typescript" },
    "content": "export const answer = 42;\n",
    "style": {
        "x": "140px",
        "y": "130px",
        "width": "1000px",
        "height": "500px",
        "borderRadius": "16px",
        "background": "linear-gradient(135deg, #1e293b 0%, #0b1220 100%)"
    }
}
```

Set `"showFrame": true` to draw the built-in editor chrome: 16px rounded rect (`#121624f2` fill, subtle border), 44px header (`#0d0f1afa`) with macOS traffic lights, divider line, and a title (see §4). Body text starts below the header plus 16px padding. Body text is Noto Sans Mono 500 at `fontSize` (default `20`), line height 1.55×. Line numbers are Noto Sans Mono at 0.85× size.

---

## 2. Inline Control Directives

`<rich-code>` supports comment-based inline directives that alter the visual presentation of code lines and individual words. Directives are preprocessed and stripped before passing clean code to Tree-sitter, so syntax highlighting remains clean and no comment noise appears in your rendered video.

### Directives Reference

| Directive | Syntax | Effect |
|---|---|---|
| **Highlight** | `// [!code highlight]` | Highlights line background with a cyan tint (`#38bdf726`) and a 3.5px accent bar. |
| **Diff Add** | `// [!code ++]` | Diff addition: green tinted background (`#22c55e2e`), green accent bar, and green `+` marker in gutter. |
| **Diff Delete** | `// [!code --]` | Diff deletion: red tinted background (`#ef44442e`), red accent bar, and red `-` marker in gutter. |
| **Focus** | `// [!code focus]` | Focus mode: lines with focus stay fully opaque (100%), while other lines in the block dim to 32% opacity. |
| **Error** | `// [!code error]` | Error call-out: red tinted background (`#ef444438`) and red accent bar. |
| **Warning** | `// [!code warning]` | Warning call-out: amber tinted background (`#f59e0b33`) and amber accent bar. |
| **Word Pill** | `// [!code word:<name>]` | Draws a rounded pill box behind all occurrences of `<name>` on the line. |
| **Word Pill (Count)** | `// [!code word:<name>:<count>]` | Draws a rounded pill box behind up to `<count>` occurrences of `<name>` on the line. |

### Trailing Comments vs Dedicated Comment Lines

Directives can be added either as trailing comments on the line they modify:

```typescript
const config = defineConfig({
    title: 'My Library' // [!code highlight]
});

export default {
    preprocess: [vitePreprocess()],             // [!code --]
    preprocess: [vitePreprocess(), docsmith()], // [!code ++]
};
```

Or as dedicated comment lines immediately preceding the target code line:

```typescript
// [!code focus]
function setup() {
    // [!code error]
    const bad = readFile();
    return bad;
}
```

Dedicated comment lines are consumed during preprocessing and do not appear as empty rows or shift line numbering.

### Multiple Directives

Multiple directives can be combined on a single line:

```typescript
const result = transform(data); // [!code ++] [!code focus] [!code word:data]
```

### Supported Comment Formats

Directives are recognized across all standard comment styles:
- Single-line slashes: `// [!code focus]`
- Shell / Python / YAML hashes: `# [!code highlight]`
- SQL / Lua dashes: `-- [!code ++]`
- C / CSS block comments: `/* [!code error] */`
- HTML / XML comments: `<!-- [!code warning] -->`

---

## 3. Attr reference

| Attr | Type | Default | Applies to | Meaning |
|---|---|---|---|---|
| `language` / `lang` | string | `"rust"` | both | Highlight language; names, aliases, extensions (`rs`, `ts`, `tsx`, `jsx`, `sh`, `yml`, `md`, `.rs`). Unknown → `PlainText`, no error (§5). |
| `theme` | string | `"onedark"` | both | lumis theme name (`themes::get`). 120+ bundled Neovim themes. Unknown → `onedark` (§6). |
| `showFrame` | bool | `false` | both | Draw the editor background, border, header, traffic lights, and title. `false` = code only; CSS can supply the backdrop. |
| `title` / `filename` | string | per language (§4) | both | Header title text. Silently ignored when `showFrame` is `false`. |
| `fontSize` | number | `20` | both | Code point size. Line height = `fontSize × 1.55`. |
| `showLineNumbers` | bool | `true` | both | Gutter with true source numbers. `false` leaves a 20px pad. |
| `highlightLines` | int[] | `[]` | both | 1-based source lines with a highlight band + accent bar. |
| `wrap` | bool | `true` | both | Soft-wrap long lines (§7). `false` = classic single-line clipping. |
| `showScrollbar` | bool | `true` | both | Scrollbar thumb when content overflows (§8). |
| `startLine` | int (1-based) | `1` | both | First visible source line. Clamped to `[1, total]`. |
| `scrollFrom` / `scrollTo` | int (1-based) | `startLine` | both | Animated scroll endpoints (§8). |
| `scrollDelay` | time string | `"0s"` | both | Wait before the scroll starts. |
| `scrollDuration` | time string | `"3s"` | both | Scroll length. Grammar: `"5s"`, `"500ms"`, `"90f"`. |
| `typing` | bool | `false` | single only | Typewriter reveal (§9). **Ignored in steps mode**. |
| `typingSpeed` | chars/sec | `40` | single only | Explicit pace; wins over `typingDuration`. |
| `typingDuration` | time string | `total / 40` | single only | Nominal duration; the last char lands exactly on time. |
| `typingDelay` | time string | `"0s"` | single only | Wait before typing starts. |
| `humanize` | 0–1 | `0.7` | single / steps | `0` = metronome / lockstep, `1` = full human ripple (§9, §10). |
| `typingSeed` | int | `7` | single only | Deterministic jitter seed. |
| `caret` | bool | `true` | single only | Block caret while typing is in progress. |
| `caretColor` | `#rrggbb` / `#rgb` | `#e3e8f0` | single only | Caret fill. |
| `codeSteps` | string[] | — | steps only | 2+ source snapshots to morph between (§10). Presence of non-empty array switches the node into steps mode. |
| `step` | float | `0` | steps only | Static/animated step selector, 0-based, clamped to `[0, n-1]` (§10). |
| `stepFrom` / `stepTo` | int (0-based) | `step` | steps only | Timed morph endpoints. |
| `stepDelay` | time string | `"0s"` | steps only | Wait before the morph starts. |
| `stepDuration` | time string | `"0.8s"` | steps only | Morph length. |
| `morphSeed` | int | `typingSeed` → `7` | steps only | Stagger seed. |

---

## 4. Title

Only rendered when `showFrame` is `true`; with the default frameless node `title`/`filename` is silently inert (no validator warning), so the same attrs can be reused in both modes.

Explicit `title` (or `filename`) wins. Otherwise a per-language default:

```json
{ "tag": "rich-code", "attrs": { "showFrame": true, "language": "python" }, "content": "..." }
```

renders the header as `app.py`. Other defaults: `main.rs`, `index.ts`, `script.js`, `Cargo.toml`, `config.yaml`, `run.sh`, `index.html`, `style.css`, `App.svelte`, `App.vue`, `main.go`, `query.sql`, `README.md`, `main.c`, `main.cpp`, `Main.java`, `main.swift`, `Main.kt`, `main.zig`, `app.rb`, `index.php`, `main.lua`, `data.xml`, `Dockerfile` — anything else gets `code`.

---

## 5. Languages

Resolution is case-insensitive, strips a leading dot, and goes through lumis `FromStr`:

```json
{ "attrs": { "language": "rs" } }
{ "attrs": { "language": "tsx" } }
{ "attrs": { "lang": ".py" } }
```

`language` and `lang` are interchangeable (`language` wins if both are present). Over 40 languages are bundled. Unknown values fall back to `PlainText` without failing.

---

## 6. Themes

```json
{ "attrs": { "language": "rust", "theme": "dracula" } }
```

Default is `onedark`. Over 120 bundled Neovim themes are supported (`dracula`, `catppuccin_mocha`, `tokyonight`, `gruvbox`, `nord`). Unknown theme names silently keep `onedark`.

---

## 7. Wrapping

```json
{ "attrs": { "wrap": true } }
{ "attrs": { "wrap": false } }
```

Default `true`: each source line lays out at code-column width and soft-wraps with highlighting intact. Bands, scroll math, and line numbers follow the wrapped rows.

---

## 8. Scrolling

Vertical animated scrolling smoothly shifts the visible lines:

```json
{
    "tag": "rich-code",
    "attrs": {
        "language": "rust",
        "fontSize": 18,
        "scrollFrom": 1,
        "scrollTo": 45,
        "scrollDuration": "5s"
    }
}
```

---

## 9. Human typing (`typing: true`)

```json
{
    "tag": "rich-code",
    "attrs": {
        "language": "rust",
        "typing": true,
        "typingSpeed": 45,
        "humanize": 0.9,
        "typingDelay": "0.5s"
    }
}
```

Setting `typing: true` reveals code with seeded human typing jitter, punctuation pauses, and a blinking cursor.

---

## 10. Step morphs (`codeSteps`)

```json
{
    "tag": "rich-code",
    "attrs": {
        "language": "rust",
        "codeSteps": [
            "fn greet(name: &str) -> String {\n    format!(\"hi, {}!\", name)\n}\n",
            "fn greet(name: &str, loud: bool) -> String {\n    let msg = format!(\"hi, {}!\", name);\n    if loud { msg.to_uppercase() } else { msg }\n}\n"
        ],
        "stepFrom": 0,
        "stepTo": 1,
        "stepDuration": "1.5s",
        "humanize": 0.8
    }
}
```

A non-empty `codeSteps` array triggers token-level morphing with humanized stagger between code iterations.

---

## 11. CLI Usage

```bash
# Preview frame at timestamp
./target/debug/j2v frame project.json --time 2.5s -o preview.png

# Render complete video
./target/debug/j2v render project.json -o out.mp4
```
