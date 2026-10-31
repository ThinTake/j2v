# Phase 5: Asset Manager, Drag-and-Drop Ingestion, and Template Library

Phase 5 equips creators with a modern asset management system and an extensible component palette, allowing them to drag and drop media files and pre-built components directly into their videos.

---

## 1. Objectives & Scope

1. **Integrated Media Asset Manager**:
   - Visual media browser scanning the project folder for images, videos, audio, SVGs, Lottie animations, and custom fonts.
   - Rich previews: Video hover scrubbing, audio waveform playback, SVG rendering, and font sample text.
2. **Seamless Drag-and-Drop Ingestion**:
   - Dragging media files from the OS desktop/file manager directly into the editor.
   - Automatically organizing files into the project's `assets/` folder with clean relative paths.
3. **Canvas & Timeline Insertion**:
   - Dragging an asset from the browser onto the canvas creates the corresponding node at drop coordinates.
   - Dragging an audio file onto the timeline creates a synchronized audio track.
4. **Built-In Component Palette**:
   - One-click insertion of rich J2V primitives: `<chart>`, `<terminal>`, `<rich-code>`, `<callout>`, `<compare>`, `<qrcode>`, `<progress>`, `<counter>`.
5. **Template Library & Custom Fonts**:
   - Palette of project-defined custom templates (e.g. `<ui-card>`, `<leaderboard>`).
   - Project font manager: Adding local TTF/OTF fonts with instant SkParagraph reload.

---

## 2. User Interface Wireframe

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│ ASSET MANAGER & PALETTE (Left Sidebar Drawer)                                    │
│ [📁 Media Assets (14)]  [🧩 Components (10)]  [🔤 Fonts (6)]  [+ Import Asset]   │
├──────────────────────────────────────────────────────────────────────────────────┤
│ 🔍 Search assets...                                      [Grid View ▼]           │
│                                                                                  │
│ ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐           │
│ │ [Image Thumb]│  │ [Video 00:15]│  │ [Audio 00:08]│  │ [SVG Vector] │           │
│ │ logo.png     │  │ intro.mp4    │  │ bgm.mp3      │  │ icon-star.svg│           │
│ └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘           │
│         │                                                                        │
│         ╰────────────────────────┐ (Drag-and-Drop Gesture)                       │
│                                  ▼                                               │
│ ┌──────────────────────────────────────────────────────────────────────────────┐ │
│ │ VIEWPORT CANVAS                                                              │ │
│ │                     ┌──────────────────────────┐                             │ │
│ │                     │  [+ Drop Image Here]     │                             │ │
│ │                     │  Created: <image         │                             │ │
│ │                     │   src="assets/logo.png"> │                             │ │
│ │                     └──────────────────────────┘                             │ │
│ └──────────────────────────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Media Asset Ingestion Pipeline

When media files are dragged into the editor from the OS:

```mermaid
flowchart TD
    A["File Dropped from OS Explorer"] --> B{"File Type?"}
    B -->|Image: PNG, JPG, WebP| C["Copy to assets/images/ & create <image>"]
    B -->|Video: MP4, WebM| D["Copy to assets/videos/ & probe resolution/fps"]
    B -->|Audio: MP3, WAV, AAC| E["Copy to assets/audio/ & probe duration/channels"]
    B -->|Font: TTF, OTF, WOFF2| F["Copy to fonts/ & register with FontRegistry"]
    B -->|Animation: Lottie JSON| G["Copy to assets/lottie/ & create <lottie>"]
    
    C --> H["Generate RFC 6902 Patch: Insert Node at Cursor Position"]
    D --> H
    E --> I["Generate RFC 6902 Patch: Insert Audio Node in Active Scene"]
    F --> J["Reload Skia Font Collections (< 2ms)"]
    G --> H
```

---

## 4. Built-in Component Palette

The component drawer provides ready-to-use widgets that can be dragged into any scene:

| Tag | Component Name | Default Inserted Template |
| :--- | :--- | :--- |
| `<chart>` | **Data Visualizer** | Pre-configured bar/line/donut chart with dummy data series and animations. |
| `<rich-code>` | **Syntax Highlighting** | Syntax-highlighted code snippet with theme picker and line highlight markers. |
| `<terminal>` | **Terminal Cast** | Animated CLI recording chrome with simulated command output. |
| `<callout>` | **Annotation Callout** | Stylized pointer box with auto-calculated border geometry. |
| `<compare>` | **Split Before/After** | Interactive slider split-view comparing two scenes or images. |
| `<qrcode>` | **QR Code** | ISO/IEC 18004 QR code matrix with custom brand color and center logo slot. |
| `<counter>` | **Animated Number** | Animated numeric counter with easing and custom prefix/suffix ($ or %). |
| `<progress>` | **Progress Bar/Ring** | Animated progress bar or circular ring with dynamic percentage binding. |

---

## 5. Custom Font Management

1. **Auto-Discovery**: J2V auto-discovers font files placed in the project root or `./fonts/` directory.
2. **Font Registry Synchronization**:
   - `j2v-render::FontRegistry` reloads font collections under `fonts::font_lock`.
   - The Flutter typography inspector dropdown immediately populates with newly detected font family names.
   - Text nodes using the new font are shaped with SkParagraph glyph fallback immediately.

---

## 6. Verification & Acceptance Criteria

1. **Drag-and-Drop Reliability**:
   - Dropping an image directly onto a `<box>` flex container adds it as a child in correct DOM order.
2. **Asset Path Portability**:
   - All imported assets use clean relative paths (`assets/...`), preserving project portability when shared.
3. **Font Glyph Shaping**:
   - Adding a custom Arabic, Devanagari, or CJK font immediately renders proper bidirectional complex text shaping without restarting the editor.
