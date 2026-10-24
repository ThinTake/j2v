# Code & Terminal Nodes Reference

J2V includes two native developer presentation nodes: `<rich-code>` (a syntax-highlighted code editor with inline control directives, animated scrolling, humanized typing, and AST token morphing) and `<terminal>` (a high-performance VT100/XTerm emulator supporting scripted command entry, asciicast `.cast` replay, and ANSI truecolor formatting).

Both nodes utilize bundled `Noto Sans Mono` variable fonts and Google Skia vector rasterization, guaranteeing deterministic sub-millisecond frame rendering across Linux, macOS, and Windows with zero headless browser overhead.

---

## 1. Rich Code Node (`<rich-code>`)

The `<rich-code>` node renders syntax-highlighted source code powered by Tree-sitter (`lumis`). It supports comment-based inline directives, line numbers, soft wrapping, animated scrolling, humanized typing reveals, and multi-step code morphs.

### Architecture & Modes

1. **Frameless by Default (`showFrame: false`)**: The node renders raw code text starting 16px below the top boundary. This allows wrapping containers (`<div>`, `<flex>`) or custom CSS gradients to provide bespoke borders, card styling, and glassmorphic backdrops.
2. **Built-in Chrome (`showFrame: true`)**: Renders a macOS-style editor window with a 44px header bar, three traffic-light window controls (close, minimize, zoom), subtle divider border, and filename title.
3. **Execution Modes**:
   - **Single Mode**: Displays a single code block provided in `content` or `attrs.code`. Supports humanized typewriter entry.
   - **Steps Mode**: Activated when `attrs.codeSteps` contains 2 or more code snapshots. Line and token diffs morph smoothly with staggered humanized timing.

---

### `<rich-code>` Attribute Reference (`attrs`)

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `language` / `lang` | string | `"rust"` | Highlighting language. Accepts language names, aliases, and extensions (`rs`, `ts`, `tsx`, `py`, `go`, `sh`, `json`, `sql`, `html`, `css`, `c`, `cpp`, `java`, `swift`, `kotlin`, `zig`, `yaml`, `markdown`). Unknown values fall back to plain text. |
| `theme` | string | `"onedark"` | Lumis/Neovim theme name (over 120 bundled themes: `onedark`, `dracula`, `catppuccin_mocha`, `tokyonight`, `gruvbox`, `nord`). |
| `code` | string | `null` | Code source string (used if node `content` is not set). |
| `showFrame` | boolean | `false` | When `true`, draws editor frame, 44px header bar, traffic light dots, and window title. |
| `title` / `filename` | string | Auto per language | Header title text. Defaults to language idiom (e.g. `main.rs`, `index.ts`, `app.py`). Inert when `showFrame: false`. |
| `fontSize` | number | `20` | Font point size in pixels. Line height computes to `fontSize * 1.55`. |
| `showLineNumbers` | boolean | `true` | Shows left gutter with 1-based line numbers at `0.85×` size. |
| `startLine` | integer | `1` | First visible source line number (1-based). Clamped to source line count. |
| `highlightLines` | integer[] | `[]` | Array of 1-based line numbers to emphasize with cyan background band and 3.5px accent bar. |
| `wrap` | boolean | `true` | Enables soft-wrapping for long lines at the code column boundary. When `false`, lines clip at boundary. |
| `showScrollbar` | boolean | `true` | Draws a translucent pill scrollbar when lines exceed container height. |
| `scrollFrom` | integer | `startLine` | Starting line index for animated vertical scroll. |
| `scrollTo` | integer | `startLine` | Target line index for animated vertical scroll. |
| `scrollDelay` | time string | `"0s"` | Delay before scrolling begins (e.g. `"1s"`, `"500ms"`). |
| `scrollDuration` | time string | `"3s"` | Duration of scroll transition (e.g. `"2.5s"`). |
| `typing` | boolean | `false` | Enables humanized character-by-character typewriter reveal. |
| `typingSpeed` | number | `40` | Typing pace in characters per second. |
| `typingDuration` | time string | `total / 40` | Nominal total typing duration. Last character lands on time. |
| `typingDelay` | time string | `"0s"` | Pause before keystrokes commence. |
| `humanize` | number | `0.7` | Keystroke rhythm jitter (`0.0` = robotic metronome, `1.0` = high variance with punctuation pauses). |
| `typingSeed` | integer | `7` | Mulberry32 PRNG seed ensuring byte-identical keystroke jitter across runs. |
| `caret` | boolean | `true` | Displays active blinking cursor block during typing. |
| `caretColor` | hex string | `"#e3e8f0"` | Fill color of the typing cursor. |
| `codeSteps` | string[] | `null` | Array of 2+ source code snapshots for animated token morphing. |
| `step` | number | `0.0` | Active step index (0-based) for manual or expression-driven interpolation. |
| `stepFrom` / `stepTo` | integer | `0` | Automated morph start and target step indices. |
| `stepDelay` | time string | `"0s"` | Delay before step transition begins. |
| `stepDuration` | time string | `"0.8s"` | Duration of the token morph animation. |
| `morphSeed` | integer | `7` | Stagger seed for token cross-fading. |

---

### Inline Control Directives

`<rich-code>` processes comment-based inline directives. These directives modify the presentation of specific lines or tokens, and are stripped during preprocessing before Tree-sitter parsing so they do not disrupt syntax highlighting.

Directives can be added as **trailing comments** on the code line, or on a **dedicated comment line** immediately preceding the code:

| Directive | Syntax Example | Visual Rendering Effect |
| :--- | :--- | :--- |
| **Highlight Line** | `// [!code highlight]` | Cyan background tint (`#38bdf726`) with a 3.5px solid cyan accent bar on the left gutter edge. |
| **Diff Addition** | `// [!code ++]` | Green background tint (`#22c55e2e`), green accent bar, and green `+` symbol in gutter. |
| **Diff Deletion** | `// [!code --]` | Red background tint (`#ef44442e`), red accent bar, and red `-` symbol in gutter. |
| **Focus Line** | `// [!code focus]` | Focus mode: Lines marked with focus remain 100% opaque, while non-focused lines dim to 32% opacity. |
| **Error Callout** | `// [!code error]` | Red error background tint (`#ef444438`) with red accent bar. |
| **Warning Callout**| `// [!code warning]` | Amber warning background tint (`#f59e0b33`) with amber accent bar. |
| **Word Pill** | `// [!code word:data]` | Draws rounded badge pill behind all occurrences of the specified token on that line. |
| **Word Pill Count**| `// [!code word:ctx:1]` | Draws rounded badge pill behind the first $N$ occurrences of the token. |

#### Directive Comment Styles Supported
Directives are recognized across languages:
- Double slash: `// [!code highlight]`
- Shell / Python / YAML hash: `# [!code ++]`
- SQL / Lua dash: `-- [!code focus]`
- Block comments: `/* [!code error] */`
- XML / HTML comments: `<!-- [!code warning] -->`

---

## 2. Terminal Node (`<terminal>`)

The `<terminal>` node emulates a VT100 / XTerm terminal console with native support for ANSI escapes, 24-bit truecolor, window header chrome, and smooth viewport scrollback.

### Terminal Modes

1. **Scripted Mode (`attrs.commands`)**: Simulates interactive user typing at a command prompt with realistic typing cadence, enter pause, stdout output streaming, and inter-command pauses.
2. **Asciicast Replay Mode (`attrs.events` or `attrs.src`)**: Replays recorded terminal sessions directly from inline `[time, code, data]` event tuples or external `.cast` (v2/v3) recording files.

---

### `<terminal>` Attribute Reference (`attrs`)

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `commands` | object[] | `null` | Array of scripted command objects (`{ cmd, output, pauseAfter }`). |
| `events` | array[] | `null` | Array of asciicast v2 event tuples: `[[time_sec, "o", "text\r\n"], ...]`. |
| `src` | string | `null` | Path or URL to an external asciicast recording file (`.cast`). |
| `prompt` | string | `"$ "` | Shell prompt string printed prior to each typed command. |
| `typingSpeed` | number | `30` | Characters per second for typing commands. |
| `outputSpeed` | number | `240` | Characters per second for streaming stdout lines. |
| `speed` | number | `1.0` | Playback speed multiplier for `.cast` or `events` replay. |
| `theme` | string \| object | `"github-dark"` | Theme preset name (`"github-dark"`, `"dracula"`, `"nord"`, `"monokai"`, `"light"`) or custom `{ fg, bg }` object. |
| `cols` | integer | `72` | Monospace grid column count (allowed: 10 to 300). |
| `rows` | integer | `14` | Visible monospace grid row count (allowed: 3 to 100). |
| `fontSize` | number | `15` | Terminal font size in pixels. Line height computes to `fontSize * 1.35`. |
| `showHeader` | boolean | `true` | Shows 38px macOS header bar with red, yellow, and green traffic light dots. Set `false` for frameless console. |
| `title` | string | `"terminal"` | Title label displayed in the center of the header bar. |
| `cursor` | boolean | `true` | Enables active block cursor with deterministic 2 Hz blinking. |
| `showScrollbar` | boolean | `true` | Shows translucent pill scrollbar when total buffer rows exceed `rows`. |
| `scrollY` | number \| string | `"auto"` | Viewport vertical scroll offset. `"auto"` tracks output bottom. Supports fractional floats for smooth scrolling. |

---

### Terminal Scripted Command Schema (`commands[]`)

```typescript
interface TerminalCommand {
  /** Shell command typed character-by-character */
  cmd: string;
  /** Terminal output displayed after simulated Enter. Supports \n and ANSI escape codes. */
  output?: string;
  /** Pause duration before typing the subsequent command (e.g., "1.2s", "800ms", or 0.8) */
  pauseAfter?: string | number;
}
```

---

### ANSI Formatting & Truecolor Guide

The `<terminal>` node parses standard ANSI control sequences:

- **16 Standard Colors**: SGR `30`–`37` (foreground) and `40`–`47` (background); bright variants `90`–`97` and `100`–`107`.
- **256-Color Palette**: `\x1b[38;5;{color_id}m` (foreground) and `\x1b[48;5;{color_id}m` (background).
- **24-Bit Truecolor RGB**: `\x1b[38;2;{r};{g};{b}m` (e.g. `\x1b[38;2;56;189;248m` for Sky Blue).
- **Text Attributes**:
  - `\x1b[1m`: Bold (drawn with heavy weight).
  - `\x1b[2m`: Dim (drawn with 55% opacity).
  - `\x1b[4m`: Underline (draws 1.5px baseline stroke).
  - `\x1b[7m`: Inverted (swaps cell foreground and background).
  - `\x1b[0m`: Reset all styles.

---

### Intrinsic Dimensions & Layout

Unlike dynamic text paragraphs that require HarfBuzz re-flows, `<terminal>` possesses an exact, deterministic intrinsic size:

$$\text{width} = \text{cols} \times (\text{fontSize} \times 0.6) + 32\text{px}$$
$$\text{height} = \text{rows} \times (\text{fontSize} \times 1.35) + \text{header\_height} + 30\text{px}$$

Where:
- $\text{header\_height} = 38\text{px}$ if `showHeader: true`, or $0\text{px}$ if `false`.
- Horizontal padding = $32\text{px}$ ($16\text{px}$ left + $16\text{px}$ right).
- Vertical padding = $30\text{px}$ ($14\text{px}$ top + $16\text{px}$ bottom).

If `style.width` is specified, the terminal fills the allocated width while preserving its calculated row geometry.

---

## 3. Complete Examples

### Example 1: `<rich-code>` with Directives & Framed Chrome
```json
{
  "tag": "rich-code",
  "id": "editor_demo",
  "attrs": {
    "language": "rust",
    "theme": "dracula",
    "showFrame": true,
    "title": "engine.rs",
    "fontSize": 20,
    "showLineNumbers": true,
    "wrap": true
  },
  "content": "use j2v_render::context::RenderContext;\n\npub fn render_frame(ctx: &mut RenderContext) -> Result<(), Error> {\n    let surface = ctx.acquire_surface(); // [!code highlight]\n    if surface.is_null() {               // [!code --]\n    if !surface.is_valid() {              // [!code ++]\n        return Err(Error::SurfaceFault); // [!code error]\n    }\n    ctx.paint();                         // [!code focus] [!code word:paint]\n    Ok(())\n}\n",
  "style": {
    "position": "absolute",
    "top": "120px",
    "left": "160px",
    "width": "1100px",
    "boxShadow": "0 25px 50px rgba(0, 0, 0, 0.6)"
  }
}
```

### Example 2: `<rich-code>` with Humanized Typing Reveal
```json
{
  "tag": "rich-code",
  "id": "typing_code",
  "start": "0.5s",
  "duration": "4.5s",
  "attrs": {
    "language": "typescript",
    "theme": "catppuccin_mocha",
    "showFrame": false,
    "typing": true,
    "typingSpeed": 38,
    "humanize": 0.85,
    "typingSeed": 42,
    "caret": true,
    "caretColor": "#38bdf8"
  },
  "content": "import { VideoProject } from '@j2v/core';\n\nconst project = new VideoProject({\n  width: 1920,\n  height: 1080,\n  fps: 60,\n});\n",
  "style": {
    "width": "900px",
    "padding": "32px",
    "backgroundColor": "#181825",
    "borderRadius": "16px",
    "border": "1px solid #313244"
  }
}
```

### Example 3: `<terminal>` Scripted Git Deployment Session
```json
{
  "tag": "terminal",
  "id": "deploy_terminal",
  "attrs": {
    "theme": "dracula",
    "title": "production-cluster — zsh",
    "prompt": "deploy@us-east-1:~$ ",
    "typingSpeed": 28,
    "outputSpeed": 200,
    "fontSize": 18,
    "cols": 80,
    "rows": 12,
    "cursor": true,
    "commands": [
      {
        "cmd": "cargo check --workspace --release",
        "output": "   Compiling j2v-render v0.1.0\n   Compiling j2v-cli v0.1.0\n    Finished release profile in 1.42s",
        "pauseAfter": "1.0s"
      },
      {
        "cmd": "j2v render project.json -o out.mp4",
        "output": "[INFO] Probed hardware encoder: nvenc\n[INFO] 180 frames rendered in 1.14s (157.8 fps)\n\u001b[32m✔ Render complete: out.mp4 (4.2 MB)\u001b[0m",
        "pauseAfter": "2.0s"
      }
    ]
  },
  "style": {
    "position": "absolute",
    "top": "140px",
    "left": "140px",
    "width": "1120px",
    "boxShadow": "0 20px 60px rgba(0, 0, 0, 0.5)"
  }
}
```

### Example 4: `<terminal>` Asciicast Event Stream Replay
```json
{
  "tag": "terminal",
  "id": "asciicast_terminal",
  "attrs": {
    "theme": "nord",
    "title": "k8s-pod-status",
    "fontSize": 17,
    "cols": 76,
    "rows": 10,
    "speed": 1.2,
    "events": [
      [0.2, "o", "kubectl get pods -n production\r\n"],
      [0.6, "o", "NAME                         READY   STATUS    RESTARTS   AGE\r\n"],
      [1.0, "o", "video-worker-7f4b89-a1       1/1     \u001b[32mRunning\u001b[0m   0          42m\r\n"],
      [1.4, "o", "video-worker-7f4b89-b2       1/1     \u001b[32mRunning\u001b[0m   0          38m\r\n"],
      [1.8, "o", "tts-synthesizer-9c2e-x0      1/1     \u001b[32mRunning\u001b[0m   0          2h\r\n"]
    ]
  },
  "style": {
    "position": "absolute",
    "top": "160px",
    "left": "160px",
    "width": "1000px"
  }
}
```
