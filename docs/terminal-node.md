# Terminal Node (`<terminal>`)

A high-performance terminal emulator and command-line showcase node in the Rust (`j2v`) video engine. Renders animated scripted typing workflows, asciicast `.cast` replay streams, macOS-style window chrome, and full 16/256/24-bit truecolor ANSI escape sequences with sub-millisecond frame rendering.

- **Tag**: `<terminal>`
- **Example project**: [`examples/terminal-demo.json`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust/examples/terminal-demo.json)
- **Rendered video**: `/tmp/terminal-demo.mp4`
- **Monospace Consistency**: Employs bundled `Noto Sans Mono` variable fonts directly inside the Skia render pipeline, guaranteeing identical character grid metrics across Linux, macOS, and Windows without OS font dependencies.

---

## 1. Quick Start

### Scripted Typing Workflow
Simulate a developer running commands with natural typing speed, stdout output, and pauses:

```json
{
  "tag": "terminal",
  "attrs": {
    "theme": "dracula",
    "title": "workstation — zsh",
    "prompt": "dev@linux:~/j2v$ ",
    "typingSpeed": 26,
    "outputSpeed": 160,
    "fontSize": 20,
    "cols": 78,
    "rows": 12,
    "commands": [
      {
        "cmd": "cargo check --workspace",
        "output": "   Compiling j2v-render v0.1.0\n    Finished dev profile in 1.28s",
        "pauseAfter": "1s"
      },
      {
        "cmd": "git status -s",
        "output": "M crates/j2v-render/src/terminal_node.rs",
        "pauseAfter": 0.8
      }
    ]
  },
  "style": {
    "position": "absolute",
    "top": "160px",
    "left": "100px",
    "width": "1100px"
  }
}
```

### Asciicast Event Stream Replay
Replay recorded terminal sessions via raw `events` tuples or external `.cast` files:

```json
{
  "tag": "terminal",
  "attrs": {
    "theme": "nord",
    "title": "build-logs",
    "speed": 1.2,
    "fontSize": 18,
    "cols": 80,
    "rows": 10,
    "events": [
      [0.2, "o", "Connecting to cluster...\r\n"],
      [0.8, "o", "\u001b[32m✔ Connected to node-01\u001b[0m\r\n"],
      [1.4, "o", "Deploying release v2.4.0...\r\n"]
    ]
  },
  "style": {
    "position": "absolute",
    "top": "160px",
    "left": "100px",
    "width": "1100px"
  }
}
```

---

## 2. Properties & Attributes Reference

### Node Attributes (`attrs`)

| Attribute | Type | Default | Description |
|---|---|---|---|
| `commands` | `array` | `null` | Scripted command sequence (§3). Enables scripted typing mode. |
| `events` | `array` | `null` | Inline asciicast event tuples `[[time, code, data], ...]` (§4). |
| `src` | `string` | `null` | URL or path to an asciicast v2/v3 `.cast` recording file. |
| `prompt` | `string` | `"$ "` | Shell prompt string printed before each typed command in scripted mode. |
| `typingSpeed` | `number` | `30` | Characters per second for simulated human typing. |
| `outputSpeed` | `number` | `240` | Characters per second for stdout streaming. |
| `speed` | `number` | `1.0` | Playback speed multiplier for `.cast` or `events` replay mode. |
| `theme` | `string` \| `object` | `"github-dark"` | Theme preset name (§5) or custom `{ "fg": "...", "bg": "..." }` override. |
| `cols` | `number` | `72` | Number of terminal columns in the monospace character grid (10 to 300). |
| `rows` | `number` | `14` | Number of visible terminal rows in the monospace character grid (3 to 100). |
| `fontSize` | `number` | `15` | Terminal monospace body text font size in pixels. |
| `title` | `string` | `"terminal"` | Text displayed in the center of the macOS-style window header bar. |
| `showHeader` | `boolean` | `true` | Show window header bar with traffic light buttons. Set `false` for frameless console. |
| `cursor` | `boolean` | `true` | Show the active block cursor with deterministic timeline blinking. |
| `showScrollbar` | `boolean` | `true` | Show macOS-style translucent scrollbar track & pill thumb when content exceeds `rows`. |
| `scrollY` | `number` \| `string` | `"auto"` | Vertical line offset to scroll viewport (e.g. `0`, `5.5`, or `-2` from bottom). |

### Container Styling (`style`)

| Style Property | Type | Default | Description |
|---|---|---|---|
| `width` | `number` \| `string` | *Auto grid width* | Terminal container width in pixels/points. Defaults to `cols * char_advance + 32px`. |
| `height` | `number` \| `string` | *Auto grid height* | Terminal container height. Defaults to `rows * line_height + header_h + 30px`. |
| `borderRadius` | `number` | `10` | Corner rounding radius for the window frame. |
| `boxShadow` | `string` | `null` | Outer drop shadow (e.g. `"0 16px 48px rgba(0, 0, 0, 0.45)"`). |
| `position` | `string` | `"relative"` | Flexbox or absolute positioning mode. |
| `transform` | `string` | `null` | 2D/3D CSS transforms (e.g. `"scale(1.02)"`, `"perspective(800px) rotateY(-5deg)"`). |

---

## 3. Scripted Mode (`attrs.commands`)

In scripted mode, the terminal executes an array of command objects sequentially.

### Command Object Schema

```typescript
interface TerminalCommand {
  /** Command line typed character-by-character after the prompt */
  cmd: string;
  /** Command output printed after simulated Enter (supports \n and ANSI escapes) */
  output?: string;
  /** Pause duration before typing the next command (e.g. "1.2s", "800ms", or 0.8) */
  pauseAfter?: string | number;
}
```

### Example
```json
"commands": [
  {
    "cmd": "npm run build",
    "output": "vite v5.1.0 building for production...\n✓ 42 modules transformed.\ndist/index.js  142.6 kB",
    "pauseAfter": "1.2s"
  },
  {
    "cmd": "git commit -m 'release v1.0'",
    "output": "[main 4a1bc92] release v1.0\n 3 files changed, 48 insertions(+)",
    "pauseAfter": 0.8
  }
]
```

---

## 4. Asciicast Replay Mode (`attrs.events` & `attrs.src`)

The terminal supports native playback of **asciicast v2** sessions:

### Inline Event Tuples (`attrs.events`)
Each event is a 3-element tuple `[time_seconds, code, data]`:
- `time_seconds`: Float timestamp relative to the start of the recording.
- `code`: `"o"` (standard output) or `"i"` (user input).
- `data`: Raw terminal string including ANSI escape codes and line breaks (`\r\n`).

```json
"events": [
  [0.0, "o", "$ python train.py\r\n"],
  [1.0, "o", "Epoch 1/10 [======>.....] loss: 0.412\r"],
  [2.0, "o", "Epoch 1/10 [============>] loss: 0.284\r\n"]
]
```

### External `.cast` Files (`attrs.src`)
Point `attrs.src` to an external asciicast recording:

```json
{
  "tag": "terminal",
  "attrs": {
    "src": "assets/deploy.cast",
    "speed": 1.5
  }
}
```

---

## 5. Themes & Custom Palettes

### Built-in Presets

| Theme Name | Background (`bg`) | Foreground (`fg`) | Header Background (`headerBg`) | Description |
|---|---|---|---|---|
| **`dracula`** | `#282a36` | `#f8f8f2` | `#343746` | Classic dark purple theme with vivid pastels. |
| **`nord`** | `#2e3440` | `#eceff4` | `#3b4252` | Elegant arctic, north-bluish clean dark palette. |
| **`github-dark`** | `#0d1117` | `#e6edf3` | `#161b22` | Official GitHub dark editor and terminal palette. |
| **`monokai`** | `#272822` | `#f8f8f2` | `#3e3d32` | High-contrast code editor palette with bright accents. |
| **`light`** | `#ffffff` | `#24292f` | `#f6f8fa` | Clean light paper theme for light-mode video scenes. |

### Custom `{ fg, bg }` Overrides
You can pass custom hex colors directly to `attrs.theme`:

```json
"theme": {
  "fg": "#22c55e",
  "bg": "#020a04"
}
```

---

## 6. ANSI Escape Sequences & Truecolor Guide

The `<terminal>` node implements a VT100 / XTerm terminal parser supporting rich ANSI escape formatting:

### 16 System Colors (SGR 30–37 & 90–97)
- Foreground: `\x1b[31m` (Red), `\x1b[32m` (Green), `\x1b[33m` (Yellow), `\x1b[34m` (Blue), `\x1b[35m` (Magenta), `\x1b[36m` (Cyan), `\x1b[37m` (White).
- Bright variants: `\x1b[90m` to `\x1b[97m`.
- Background: `\x1b[40m` to `\x1b[47m` and `\x1b[100m` to `\x1b[107m`.
- Reset: `\x1b[0m`.

### 256-Color Palette (XTerm-256)
- Foreground: `\x1b[38;5;{color_id}m` (e.g. `\x1b[38;5;208m` for vibrant Orange).
- Background: `\x1b[48;5;{color_id}m`.

### 24-Bit Truecolor RGB
- Foreground: `\x1b[38;2;{r};{g};{b}m` (e.g. `\x1b[38;2;56;189;248m` for Sky Blue).
- Background: `\x1b[48;2;{r};{g};{b}m` (e.g. `\x1b[48;2;30;41;59m` for Slate background).

### Text Attributes
- `\x1b[1m`: **Bold** (renders with heavier font weight).
- `\x1b[2m`: Dim (renders with reduced opacity).
- `\x1b[4m`: Underline.
- `\x1b[7m`: Inverted (swaps cell foreground and background colors).

### Cursor, Line & Scroll Controls
- `\r`: Carriage return to column 0.
- `\n`: Line feed (down 1 row, scrolling if at bottom).
- `\x1b[K`: Clear line from cursor to end.
- `\x1b[2J`: Clear entire screen buffer.
- `\x1b[nS`: Scroll Up (`SU`) — shifts lines up by `n`, pushes blank lines at bottom.
- `\x1b[nT`: Scroll Down (`SD`) — shifts lines down by `n`, inserts blank lines at top.
- `\x1bM`: Reverse Index (`RI`) — moves cursor up 1 line; scrolls down if at top margin.
- `\x1b[s` / `\x1b[u`: Save and restore active cursor position.

---

## 7. Scrolling & Viewport Control

The `<terminal>` node provides an active scrollback buffer and modern visual scrollbar:

### Auto-Scroll Tracking
By default, as long outputs are streamed or typed, the viewport smoothly tracks the active output cursor at the bottom.

### Explicit Scroll Offset (`attrs.scrollY` / `attrs.scrollTop`)
- **Top of buffer**: `"scrollY": 0` displays lines from the very start of the session.
- **Specific line**: `"scrollY": 12` displays lines starting at line index 12.
- **Smooth sub-pixel animation**: `"scrollY"` supports fractional values (e.g. `12.5`), enabling frame-deterministic smooth scrolling interpolated with keyframes or expressions.
- **Relative to bottom**: Negative numbers (e.g. `"scrollY": -3`) position the viewport 3 lines above the bottom.

### Visual Scrollbar (`attrs.showScrollbar`)
- Automatically drawn on the right edge whenever total content lines exceed `attrs.rows`.
- Features a subtle semi-transparent track and a proportional rounded pill thumb reflecting the exact visible portion of the buffer.
- Can be explicitly disabled with `"showScrollbar": false`.

---

## 8. Monospace Typography & Font Fallback Chain

To ensure developer prompts, CLI symbols (such as `➜`, `✔`, `✖`), box-drawing characters, and emojis render without missing glyph tofu boxes (`□`), `<terminal>` employs an automatic multi-tier typeface resolution engine:

1. **Primary Typeface**: `Noto Sans Mono` (bundled variable font, guaranteed monospace width).
2. **Symbols Tier 1**: `Noto Sans Symbols 2` (providing prompt arrows `➜`, geometric shapes, math symbols).
3. **Symbols Tier 2**: `Noto Sans Symbols` (extended symbols, technical glyphs).
4. **Color Emoji Tier**: `Noto Color Emoji` (native full-color SVG/OpenType emojis e.g. `🚀`, `✨`, `🔥`).
5. **CJK Fallbacks**: `Noto Sans JP`, `Noto Sans SC`, `Noto Sans KR`, `Noto Sans TC`.
6. **System Fallbacks**: Local OS font manager lookup.

When non-monospace glyphs (like wide symbols or emojis) are drawn, the terminal measures their natural advance and proportionally downscales and centers them within the fixed monospace cell column, guaranteeing that terminal columns never drift or misalign.

---

## 9. Practical Recipes & Examples

### 1. Minimal Frameless REPL Console

```json
{
  "tag": "terminal",
  "id": "python_repl",
  "attrs": {
    "showHeader": false,
    "theme": "nord",
    "prompt": ">>> ",
    "fontSize": 22,
    "cols": 52,
    "rows": 8,
    "cursor": true,
    "commands": [
      {
        "cmd": "import torch",
        "pauseAfter": 0.5
      },
      {
        "cmd": "torch.cuda.is_available()",
        "output": "True",
        "pauseAfter": 1.0
      }
    ]
  },
  "style": {
    "position": "absolute",
    "top": "200px",
    "left": "160px",
    "width": "800px",
    "boxShadow": "0 20px 50px rgba(0,0,0,0.5)"
  }
}
```

### 2. Matrix Phosphor Green Hacker Terminal

```json
{
  "tag": "terminal",
  "id": "matrix_terminal",
  "attrs": {
    "theme": {
      "fg": "#22c55e",
      "bg": "#020a04"
    },
    "title": "operator@neb — secure terminal",
    "prompt": "operator:~$ ",
    "typingSpeed": 32,
    "outputSpeed": 220,
    "fontSize": 18,
    "cols": 74,
    "rows": 12,
    "commands": [
      {
        "cmd": "nmap -sV -p 22,80,443 192.168.1.1",
        "output": "Starting Nmap 7.94 scan...\nPORT   STATE SERVICE VERSION\n22/tcp open  ssh     OpenSSH 9.3\n80/tcp open  http    nginx 1.24.0",
        "pauseAfter": 1.0
      }
    ]
  },
  "style": {
    "position": "absolute",
    "top": "180px",
    "left": "120px",
    "width": "1000px"
  }
}
```

### 3. Light Mode Clean Terminal for Documentation Videos

```json
{
  "tag": "terminal",
  "id": "light_terminal",
  "attrs": {
    "theme": "light",
    "title": "bash",
    "prompt": "user@laptop:~$ ",
    "fontSize": 18,
    "cols": 68,
    "rows": 10,
    "commands": [
      {
        "cmd": "bun add @j2v/core",
        "output": "+ @j2v/core@0.1.0\n[14ms] installed 1 package",
        "pauseAfter": "1.5s"
      }
    ]
  },
  "style": {
    "position": "absolute",
    "top": "180px",
    "left": "120px",
    "width": "920px",
    "borderWidth": 1.0,
    "borderColor": "#e2e8f0"
  }
}
```

---

## 10. Intrinsic Dimensions & Layout

Unlike raw text nodes that require paragraph re-flows, `<terminal>` has an exact intrinsic size computed from its grid:

$$\text{width} = \text{cols} \times (\text{fontSize} \times 0.6) + 32\text{px}$$
$$\text{height} = \text{rows} \times (\text{fontSize} \times 1.35) + \text{header\_height} + 30\text{px}$$

Where:
- `header_height` is `38px` if `showHeader: true`, or `0px` if `false`.
- The horizontal padding is `32px` (`16px` left + `16px` right).
- The vertical padding is `30px` (`14px` top + `16px` bottom).

If you specify `style.width` (e.g. `"1100px"`), the terminal automatically scales horizontally while preserving the calculated intrinsic height, guaranteeing that terminal windows never collapse to zero height in flexbox layouts.
