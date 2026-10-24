# How-To: Use Google Fonts and Custom Fonts

This guide demonstrates how to apply Google Fonts automatically without manual downloads, register local TTF/OTF fonts, load remote custom font URLs, and manage the J2V font cache.

---

## 1. Automatic Google Fonts Discovery (Zero Setup)

J2V includes a native Google Fonts loader. You do not need to download TTF/OTF binaries or install fonts on your host operating system.

Simply reference any valid Google Font family in your CSS `style.fontFamily`:

```json
{
  "tag": "text",
  "content": "Crafted with Playfair Display",
  "style": {
    "fontFamily": "Playfair Display, serif",
    "fontSize": "48px",
    "fontWeight": 700,
    "color": "#ffffff"
  }
}
```

### How Automatic Discovery Works:
1. During project load, J2V inspects all `fontFamily` strings across the scene tree.
2. If the font family is not a generic system family (such as `sans-serif`, `serif`, `monospace`), J2V checks the local disk cache.
3. If not cached, it queries the Google Fonts CSS2 API, downloads the requested weights (e.g. 400, 600, 700), stores them atomically in the disk cache, and registers them directly into Google Skia's `FontCollection`.

---

## 2. Declaring Fonts at the Project Level (`project.fonts`)

You can explicitly declare font families at the top of your `project.json` under `fonts`.

### A. Simple Google Font Declarations
```json
{
  "version": "1.0",
  "meta": { "title": "Fonts Demo" },
  "fonts": [
    "Inter",
    "Fira Code",
    "Merriweather"
  ],
  "scenes": []
}
```

### B. Local TTF/OTF Font Files
To bundle custom proprietary or brand fonts located in your project repository:

```json
{
  "version": "1.0",
  "meta": { "title": "Custom Brand Fonts" },
  "fonts": [
    {
      "family": "BrandSans",
      "src": "assets/fonts/BrandSans-Bold.otf",
      "weight": 700,
      "style": "normal"
    },
    {
      "family": "BrandSans",
      "src": "assets/fonts/BrandSans-Regular.ttf",
      "weight": 400,
      "style": "normal"
    }
  ],
  "scenes": []
}
```

### C. Remote Font URLs
You can also supply direct HTTP/HTTPS URLs to font binaries:

```json
{
  "fonts": [
    {
      "family": "CorporateType",
      "src": "https://cdn.example.com/fonts/CorporateType-Medium.woff2"
    }
  ]
}
```
Remote files are fetched once, validated for minimum size (>1 KB), and cached under `<cache_dir>/custom/<hash>.ttf`.

---

## 3. Font Cache Directory & Configuration

To prevent repeated network requests across video renders, J2V caches downloaded fonts on disk.

### Default Cache Locations:
- **Windows**: `%LOCALAPPDATA%\j2v\fonts` (e.g., `C:\Users\<user>\AppData\Local\j2v\fonts`)
- **macOS**: `~/.cache/j2v/fonts` or `$HOME/Library/Caches/j2v/fonts`
- **Linux**: `$XDG_CACHE_HOME/j2v/fonts` or `~/.cache/j2v/fonts`

### Overriding the Cache Location:
Set the `J2V_FONT_CACHE_DIR` environment variable before executing J2V:

```bash
# PowerShell (Windows)
$env:J2V_FONT_CACHE_DIR = "C:\my_shared_cache\fonts"
j2v render project.json -o output.mp4

# Bash (Linux/macOS)
export J2V_FONT_CACHE_DIR="/tmp/shared_font_cache"
j2v render project.json -o output.mp4
```

---

## 4. Complete Recipe: Multi-Font Typography Showcase

Save the following project as `typography-demo.json`:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Typography Showcase",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0b0f19"
  },
  "fonts": [
    "Plus Jakarta Sans",
    "JetBrains Mono"
  ],
  "scenes": [
    {
      "id": "scene-typography",
      "duration": "4s",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "alignItems": "flex-start",
            "justifyContent": "center",
            "padding": "120px",
            "gap": "32px",
            "width": "100%",
            "height": "100%"
          },
          "children": [
            {
              "tag": "text",
              "content": "ELEGANT HEADINGS",
              "style": {
                "fontFamily": "Plus Jakarta Sans, sans-serif",
                "fontSize": "56px",
                "fontWeight": 800,
                "color": "#ffffff",
                "letterSpacing": -1
              }
            },
            {
              "tag": "text",
              "content": "Body typography rendered with Google's Inter font family, demonstrating balanced kerning and crisp SkParagraph text shaping.",
              "style": {
                "fontFamily": "Inter, sans-serif",
                "fontSize": "24px",
                "fontWeight": 400,
                "color": "#94a3b8",
                "lineHeight": 1.6,
                "maxWidth": "900px"
              }
            },
            {
              "tag": "div",
              "style": {
                "backgroundColor": "#1e293b",
                "padding": "16px 24px",
                "borderRadius": "8px",
                "border": "1px solid #334155"
              },
              "children": [
                {
                  "tag": "text",
                  "content": "const engine = await J2V.init({ hwaccel: true });",
                  "style": {
                    "fontFamily": "JetBrains Mono, monospace",
                    "fontSize": "20px",
                    "fontWeight": 500,
                    "color": "#38bdf8"
                  }
                }
              ]
            }
          ]
        }
      ]
    }
  ]
}
```

---

## 5. Verification & Troubleshooting

### Test Render Single Frame:
```bash
j2v frame typography-demo.json -t 1.0s -o test-font.png
```

Check the terminal output. On the first run, you will see J2V downloading the fonts:
```text
[j2v-render] Fetching Google Font 'Plus Jakarta Sans' (weights: [400, 700, 800])...
[j2v-render] Cached font 'Plus Jakarta Sans' to C:\Users\user\AppData\Local\j2v\fonts\Plus_Jakarta_Sans
```
On subsequent runs, it loads instantly from disk cache:
```text
[j2v-render] Loaded font 'Plus Jakarta Sans' from cache (3 faces)
```

### Common Gotchas:
1. **Offline / Air-Gapped Environments**:
   - If rendering in a container without internet access, copy pre-downloaded fonts into `assets/fonts/` and declare them via `project.fonts` with local file paths.
2. **Generic Fallbacks**:
   - Generic names (`sans-serif`, `serif`, `monospace`) bypass Google Fonts and map to native operating system fonts (Segoe UI on Windows, Roboto / DejaVu Sans on Linux, SF Pro on macOS).
3. **Thread Safety**:
   - Skia paragraph text shaping uses internal synchronization (`fonts::font_lock`). All parallel render workers safely share shaped glyph caches (`ParagraphCache`).
