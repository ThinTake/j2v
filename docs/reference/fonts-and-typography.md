# Fonts & Typography Reference

J2V includes a native typography engine built directly on **Google Skia**, **SkParagraph**, and **HarfBuzz**. It provides sub-pixel glyph rasterization, complex bidirectional text shaping, intrinsic layout measurement, inline HTML styling, and automatic font fetching with cross-platform disk caching.

---

## 1. Bundled Fonts

J2V embeds 10 TrueType/OpenType font families directly within its asset distribution. These fonts are loaded at engine startup and registered into Skia's `TypefaceFontProvider`.

### Bundled Font Inventory

| Font Family | File Name | Type / Variable Axes | Supported Scripts / Features | Engine Fallback Aliases |
| :--- | :--- | :--- | :--- | :--- |
| **Google Sans** | `GoogleSans-VariableFont_GRAD,opsz,wght.ttf`<br>`GoogleSans-Italic-VariableFont_GRAD,opsz,wght.ttf` | Variable font<br>`wght`: 100–900<br>`opsz`: 6–144pt<br>`GRAD`: -200–150 | Latin, Latin-Extended, Greek, Cyrillic. Default primary UI and body typeface. | `sans-serif`, `system-ui`, `ui-sans-serif` |
| **Noto Sans Mono** | `NotoSansMono-VariableFont_wdth,wght.ttf` | Variable font<br>`wght`: 100–900<br>`wdth`: 62.5%–100% | Monospace code, terminal output, tabular data, ASCII art. | `monospace`, `ui-monospace` |
| **Noto Color Emoji** | `NotoColorEmoji-Regular.ttf` | OpenType CBDT/CBLC bitmap glyphs | Full Unicode 15.0 emoji set with multi-person skin tone modifiers and ZWJ sequences. | None (auto-resolved by Skia emoji fallback) |
| **Noto Sans JP** | `NotoSansJP-VariableFont_wght.ttf` | Variable font<br>`wght`: 100–900 | Japanese Kanji, Hiragana, and Katakana glyph sets. | `sans-serif` (when glyph missing in Latin) |
| **Noto Sans KR** | `NotoSansKR-VariableFont_wght.ttf` | Variable font<br>`wght`: 100–900 | Korean Hangul syllables and Hanja ideographs. | `sans-serif` (when glyph missing in Latin) |
| **Noto Sans SC** | `NotoSansSC-VariableFont_wght.ttf` | Variable font<br>`wght`: 100–900 | Simplified Chinese Hanzi (GB 18030 / standard Han characters). | `sans-serif` (when glyph missing in Latin) |
| **Noto Sans TC** | `NotoSansTC-VariableFont_wght.ttf` | Variable font<br>`wght`: 100–900 | Traditional Chinese Hanzi (Taiwan / Hong Kong Big5 standard). | `sans-serif` (when glyph missing in Latin) |
| **Noto Sans Symbols** | `NotoSansSymbols-VariableFont_wght.ttf` | Variable font<br>`wght`: 100–900 | Mathematical operators, geometric shapes, Braille, technical symbols. | None (symbol fallback) |
| **Noto Sans Symbols 2** | `NotoSansSymbols2-Regular.ttf` | Static TrueType | Extended symbols, arrows, transport icons, pictographic characters. | None (symbol fallback) |
| **KaTeX Math** | Bundled via `j2v-math` (`ratex-katex-fonts`) | TrueType | Native LaTeX equations, scripts, integrals, delimiters, matrices, and fraction bars. | Exposed by the math plugin and registered as Skia typefaces on demand |

### Asset Discovery Hierarchy

When J2V boots, `crates/j2v-render/src/asset_fonts.rs` searches for the bundled fonts directory using the following priority order:

1. `J2V_FONTS_DIR` environment variable.
2. `J2V_ASSETS_DIR` environment variable (resolves `<J2V_ASSETS_DIR>/fonts`).
3. Adjacent to running binary:
   - `<exe_dir>/assets/fonts/`
   - `<exe_dir>/fonts/`
   - `<exe_dir>/../assets/fonts/`
   - `<exe_dir>/../../assets/fonts/`
4. Development workspace: `<manifest_dir>/../../assets/fonts/`.
5. User data directories:
   - Linux: `$XDG_DATA_HOME/j2v/fonts` or `~/.local/share/j2v/fonts`
   - Windows: `%LOCALAPPDATA%/j2v/fonts`

### Zero-Copy Memory Mapping

Bundled font binaries are mapped into process memory using OS memory-mapping (`skia_safe::Data::from_filename`). The engine pages only requested character sub-tables into physical RAM on demand, keeping base memory consumption under 25 MB even when supporting full CJK and emoji sets.

---

## 2. Automatic Google Fonts Resolution

When a project references any non-bundled font family in a style (e.g., `fontFamily: "Inter"`, `"Playfair Display"`, `"Fira Code"`, or `"Montserrat"`), J2V downloads, caches, and registers the font automatically.

### Resolution Lifecycle

```mermaid
flowchart TD
    A["Node Style Declares fontFamily: 'Inter'"] --> B{"Is Generic / Bundled?"}
    B -- Yes --> C["Map to Bundled Face (Google Sans / Mono)"]
    B -- No --> D{"Found in Disk Cache?"}
    D -- Yes --> E["Load TTF from Disk Cache into Skia FontCollection"]
    D -- No --> F["Query Google Fonts CSS2 API"]
    F --> G["Parse @font-face CSS to extract TTF binary URLs"]
    G --> H["Download TTFs Concurrently"]
    H --> I["Write to Cache via Atomic Temp File (.tmp -> .ttf)"]
    I --> E
```

### 1. Style Scanning & Weight Collection
Prior to rendering, `collect_project_fonts()` recursively scans all scenes, nodes, and `node.animations` (e.g., interpolating `fontWeight` from 300 to 700). It constructs a unified map of required font families, weights, and posture variants (`normal`, `italic`).

### 2. Google Fonts CSS2 API Query
If the font is missing from the local disk cache, the engine formats an authenticated HTTP GET request to the Google Fonts CSS2 endpoint:

```http
GET https://fonts.googleapis.com/css2?family=Playfair+Display:ital,wght@0,300;0,400;0,700;1,400;1,700&display=swap
User-Agent: J2V-FontFetcher/1.0 (Skia Graphics Engine)
```

If variable-axis parameters fail (for fixed-weight or single-style fonts), J2V automatically retries with a simplified query (`https://fonts.googleapis.com/css2?family={family}&display=swap`).

### 3. CSS Parsing & Concurrent TrueType Fetching
J2V parses `@font-face` blocks using regex to extract:
- `font-family`
- `font-style` (`normal`, `italic`)
- `font-weight` (e.g., `400`, `700`)
- `src` URL targeting the TrueType (`.ttf`) binary

The engine then downloads all required font files concurrently using `reqwest` and registers the resulting buffers into Skia's `FontCollection`.

---

## 3. Disk Caching Architecture

Font files are permanently cached on local storage to ensure instantaneous startup on subsequent renders and deterministic offline rendering in CI/CD pipelines.

### Cache Directory Hierarchy

`crates/j2v-render/src/fonts.rs` resolves the cache directory using the following priority order:

| Priority | Environment Variable / Path | Platform | Description |
| :---: | :--- | :--- | :--- |
| **1** | `J2V_FONT_CACHE_DIR` | All | Explicit directory override. |
| **2** | `$XDG_CACHE_HOME/j2v/fonts` | Linux / BSD | XDG Base Directory specification. |
| **3** | `$HOME/.cache/j2v/fonts` | macOS / Linux | Standard user home cache directory. |
| **4** | `%LOCALAPPDATA%/j2v/fonts` | Windows | `C:\Users\<User>\AppData\Local\j2v\fonts`. |
| **5** | `<TempDir>/j2v/fonts` | All | Fallback if user directories are unwritable. |

### Cache Directory Layout

```
j2v/fonts/
├── Inter/
│   ├── Inter-normal-300.ttf
│   ├── Inter-normal-400.ttf
│   ├── Inter-normal-700.ttf
│   └── Inter-italic-400.ttf
├── Playfair_Display/
│   ├── Playfair_Display-normal-400.ttf
│   └── Playfair_Display-normal-700.ttf
└── custom/
    ├── a1b2c3d4e5f60718.ttf      # Hash of remote URL: https://example.com/font.ttf
    └── f9e8d7c6b5a43210.ttf
```

### Atomic File Writes

To prevent file corruption during parallel renders or sudden process termination, fonts are saved using atomic filesystem semantics:

1. Font bytes are written to a temporary sibling file: `<filename>.tmp`.
2. Upon write verification, `fs::rename()` atomically replaces the target `<filename>.ttf`.
3. Font files smaller than 1024 bytes are rejected as corrupt downloads.

### Offline Behavior

Once cached, J2V operates completely offline. If the network is unavailable during a render:
- Cached Google Fonts load directly from disk with zero network requests.
- Uncached, offline fonts log a diagnostic notice (`[j2v-render] Notice: ...`) and fall back cleanly to `Google Sans`.

---

## 4. Custom Font Declarations

Custom local font files or remote URLs can be explicitly declared in the project's root `"fonts"` array.

### Project Schema Definition

```typescript
type FontDefinition = 
  | string // Google Font family name
  | {
      family: string;
      src?: string;             // Local file path or http(s) URL
      weight?: number;          // Single weight (e.g. 700)
      weights?: number[];       // Multiple weights (e.g. [400, 600, 700])
      style?: string;           // "normal" | "italic"
      styles?: string[];        // ["normal", "italic"]
    };
```

### JSON Project Examples

#### 1. Local Font Files

Local file paths are resolved relative to the JSON project file's directory:

```json
{
  "fonts": [
    {
      "family": "BrandGrotesk",
      "src": "assets/fonts/brand-grotesk-bold.ttf",
      "weight": 700,
      "style": "normal"
    },
    {
      "family": "BrandSerif",
      "src": "fonts/BrandSerif-Regular.otf",
      "weight": 400
    }
  ]
}
```

#### 2. Remote Custom URLs

Remote `.ttf` or `.otf` files served over `http://` or `https://` are downloaded and cached permanently under the `custom/<hash>.ttf` directory:

```json
{
  "fonts": [
    {
      "family": "CorporateSans",
      "src": "https://cdn.example.com/fonts/corporate-sans.woff2",
      "weights": [400, 700]
    }
  ]
}
```

#### 3. Shorthand Google Fonts Pre-fetching

Explicitly listing font families pre-warms the cache during project loading:

```json
{
  "fonts": [
    "Inter",
    "Space Grotesk",
    "Fira Code"
  ]
}
```

---

## 5. Rich Inline HTML Typography

J2V supports inline HTML formatting tags directly within any text content (`p`, `span`, `h1`–`h6`, `ticker`, `captions`, `rich-code`, `terminal`, and table cells).

### Supported HTML Tags

| Tag | Rendered Effect | Skia / SkParagraph Implementation |
| :--- | :--- | :--- |
| `<b>`, `<strong>` | **Bold text** | Sets font weight to `700` (`Weight::BOLD`). |
| `<i>`, `<em>` | *Italic text* | Sets font slant to `Slant::ITALIC`. |
| `<u>` | <u>Underlined text</u> | Applies `TextDecoration::UNDERLINE` with baseline-relative stroke placement. |
| `<s>`, `<del>`, `<strike>` | ~~Strikethrough text~~ | Applies `TextDecoration::LINE_THROUGH` at glyph mid-height. |
| `<mark>` | Highlighted accent | Applies yellow highlight color (`#fef088`) with bold weight (`700`). |
| `<span>` | Custom inline coloring | Accepts `color` attribute (`<span color="#38bdf8">` or `<span color="rgba(255,100,50,0.8)">`). |
| `<code>`, `<samp>`, `<tt>` | `Inline monospace code` | Switches to `Noto Sans Mono`, reduces font size slightly, and paints an underlying rounded background pill. |
| `<kbd>` | <kbd>Keyboard key</kbd> | Monospace, bold (`700`), and paints a pill with a darker border/backdrop. |
| `<pre>` | Preformatted monospace | Monospace, full size, literal whitespace preserved without background pill. |
| `<sub>` | Subscript ($X_2$) | Scales font size down (`font_size * 0.75`) and offsets baseline downward (`+0.35em`). |
| `<sup>` | Superscript ($X^2$) | Scales font size down (`font_size * 0.75`) and offsets baseline upward (`-0.45em`). |
| `<small>` | Small text | Reduces font size by $20\%$ (`font_size * 0.8`). |
| `<br>`, `<br/>` | Hard line break | Advances layout to a new paragraph line box. |

### HTML Character Entity Decoding

J2V automatically decodes named and numeric character entities:

- **Named XML Entities**: `&amp;` (`&`), `&lt;` (`<`), `&gt;` (`>`), `&quot;` (`"`), `&apos;` (`'`).
- **Typographic Entities**: `&nbsp;` (non-breaking space), `&mdash;` (`—`), `&ndash;` (`–`), `&copy;` (`©`), `&reg;` (`®`), `&hellip;` (`…`).
- **Decimal Entities**: `&#8250;` (`›`), `&#8599;` (`↗`), `&#10003;` (`✓`).
- **Hexadecimal Entities**: `&#x2192;` (`→`), `&#x26A0;` (`⚠`).

### Inline Markup Example

```json
{
  "tag": "p",
  "content": "Press <kbd>Ctrl</kbd> + <kbd>C</kbd> to copy.<br>Water is H<sub>2</sub>O and Einstein wrote E = mc<sup>2</sup>.<br>Visit <span color=\"#38bdf8\"><b>our documentation</b></span> for details.",
  "style": {
    "fontSize": "32px",
    "lineHeight": 1.5,
    "color": "#f8fafc"
  }
}
```

---

## 6. Layout & Text Shaping Engine

### Intrinsic Text Measurement

Unlike web browsers that require a DOM reflow cycle, J2V calculates natural text metrics directly within the Rust process via HarfBuzz shaping:
1. `crates/j2v-layout` bridges node styles to Taffy layout boxes.
2. If a node contains text, `measure_text_node()` constructs a Skia paragraph and invokes `layout(available_width)`.
3. The paragraph reports its natural `max_intrinsic_width`, `min_intrinsic_width`, and `height`.
4. These dimensions feed into Taffy's Flexbox and CSS Grid solver before rendering starts.

### Multi-Line Kinetic Wrapping

J2V provides advanced wrapping and truncation controls via CSS properties:

- **`textWrap: "balance"`**: Equalizes line lengths across multi-line headings to prevent single trailing words ("orphans").
- **`lineClamp: <number>`**: Restricts text to $N$ lines, appending a localized ellipsis (`…`) at the end of the final line.
- **`whiteSpace: "nowrap"`**: Disables line wrapping; text continues horizontally until clipped.
- **`wordBreak: "break-all"`**: Splits words at arbitrary character boundaries for URLs or compact layouts.

### Thread Safety and Font Locking

Skia font management and underlying fontconfig/DirectWrite lookups are **not thread-safe** across parallel worker threads. J2V enforces the following engine invariants:

- **`fonts::font_lock`**: Skia text shaping passes hold `fonts::font_lock()` during initial paragraph creation.
- **`ParagraphCache`**: Shaped paragraphs are memoized in an FxHash cache keyed by text content, font family, size, weight, and available width.
- Read operations from the paragraph cache occur lock-free during multi-threaded rasterization, sustaining linear scaling across CPU cores.
