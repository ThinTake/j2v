# Extension: Coding Tutorial, Devtool & Architecture Walkthrough (`coding-tutorial`)

Use for programming tutorials, CLI tool demos, system architecture walkthroughs, and API guides (`1920x1080`, 45–180s).

## 1. Warm Espresso / Catppuccin Identity (Zero Grid Lines!)

- **LOCKED PALETTE (Catppuccin Mocha / Warm Espresso — No `#090d16` Blue Grid!)**:
  ```json
  "fonts": ["Inter", "JetBrains Mono"],
  "variables": {
    "bg": "#181825", "surface": "#1E1E2E", "surfaceAlt": "#313244",
    "text": "#CDD6F4", "muted": "#A6ADC8", "accent": "#FAB387",
    "accent2": "#A6E3A1", "accent3": "#89B4FA", "border": "#45475A"
  }
  ```
- **Visual Variety Across Scenes**:
  - Don't just show a static code box for 60 seconds! Pair code with a native **`<diagram>` / `<flow>`** architecture topology (`get_node diagram`, supporting `LR`/`TB`, `steps` reveals, and `#arch:node` `<presenter>` targets) or an **inline `svg` Data-Flow / AST / Memory Diagram** for custom artwork, use `attrs.codeSteps` to morph code in place on `@word:` triggers, point `callout` leader lines to specific lines of code, and execute the CLI verification in a pinned `terminal` (`duration: "until:voice@end + 0.5s"`).

## 2. Complete Architecture Schematic + Live Code + Terminal Blueprint

```json
{
  "tag": "div",
  "id": "dev-tutorial-shell",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "64px 104px", "display": "flex", "flexDirection": "row",
    "justifyContent": "spaceBetween", "alignItems": "center", "gap": "48px"
  },
  "children": [
    {
      "tag": "div",
      "style": {"flex": "0 0 600px", "height": "760px", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"},
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "column", "gap": "14px"},
          "children": [
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 800, "letterSpacing": "2px", "color": "#FAB387"}, "content": "RUST ENGINE INTERNALS · STEP 02"},
            {"tag": "h1", "style": {"fontSize": "58px", "fontWeight": 800, "lineHeight": 1.04, "letterSpacing": "-1.5px", "color": "#CDD6F4"}, "content": "Zero-Copy YUV420p Frame Pipe"},
            {"tag": "p", "style": {"fontSize": "24px", "lineHeight": 1.45, "color": "#A6ADC8"}, "content": "Workers convert RGBA surfaces to planar YUV in parallel before writing to FFmpeg stdin."}
          ]
        },
        {
          "tag": "div",
          "style": {
            "backgroundColor": "#1E1E2E", "borderRadius": "16px", "padding": "22px",
            "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#45475A",
            "display": "flex", "flexDirection": "column", "gap": "12px"
          },
          "children": [
            {"tag": "p", "style": {"fontSize": "15px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#A6E3A1"}, "content": "MEMORY PIPELINE TOPOLOGY"},
            {
              "tag": "svg",
              "style": {"width": "100%", "height": "220px", "objectFit": "contain"},
              "content": "<svg viewBox='0 0 540 200' xmlns='http://www.w3.org/2000/svg'><rect width='540' height='200' rx='12' fill='#181825'/><rect x='24' y='50' width='135' height='100' rx='10' fill='#313244' stroke='#89B4FA' stroke-width='3'/><text x='91' y='95' text-anchor='middle' fill='#CDD6F4' font-family='JetBrains Mono' font-size='16' font-weight='700'>Skia Surface</text><text x='91' y='122' text-anchor='middle' fill='#89B4FA' font-family='Inter' font-size='14' font-weight='700'>RGBA Premul</text><line x1='159' y1='100' x2='202' y2='100' stroke='#FAB387' stroke-width='4'/><rect x='202' y='50' width='135' height='100' rx='10' fill='#313244' stroke='#FAB387' stroke-width='3'/><text x='269' y='95' text-anchor='middle' fill='#CDD6F4' font-family='JetBrains Mono' font-size='16' font-weight='700'>YUV Worker</text><text x='269' y='122' text-anchor='middle' fill='#FAB387' font-family='Inter' font-size='14' font-weight='700'>Planar 4:2:0</text><line x1='337' y1='100' x2='380' y2='100' stroke='#A6E3A1' stroke-width='4'/><rect x='380' y='50' width='136' height='100' rx='10' fill='#313244' stroke='#A6E3A1' stroke-width='3'/><text x='448' y='95' text-anchor='middle' fill='#CDD6F4' font-family='JetBrains Mono' font-size='16' font-weight='700'>FFmpeg Pipe</text><text x='448' y='122' text-anchor='middle' fill='#A6E3A1' font-family='Inter' font-size='14' font-weight='700'>1MB Stdin Buf</text></svg>"
            }
          ]
        },
        {
          "tag": "div",
          "id": "flag-callout",
          "start": "0s",
          "duration": "until:voice1@end + 0.5s",
          "style": {"backgroundColor": "#1E1E2E", "borderRadius": "14px", "padding": "22px 26px", "borderLeft": "6px solid #FAB387"},
          "animations": [
            {
              "triggerBy": "voice1@word:terminal",
              "duration": "0.5s",
              "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
              "properties": {
                "opacity": {"from": 0.35, "to": 1.0},
                "transform": {"from": "scale(0.96)", "to": "scale(1.02)"}
              }
            }
          ],
          "children": [
            {"tag": "p", "style": {"fontFamily": "JetBrains Mono", "fontSize": "20px", "fontWeight": 700, "color": "#FAB387"}, "content": "j2v validate --json && j2v render"}
          ]
        }
      ]
    },
    {
      "tag": "div",
      "style": {"flex": "1 1 0%", "height": "760px", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween", "gap": "24px"},
      "children": [
        {
          "tag": "rich-code",
          "id": "code-pane",
          "start": "0s",
          "duration": "until:voice1@end + 0.5s",
          "style": {"width": "100%", "height": "430px", "fontSize": "22px"},
          "attrs": {
            "language": "rust", "theme": "dracula", "showFrame": true, "title": "src/yuv_pipe.rs",
            "showLineNumbers": true, "typing": true, "typingSpeed": 38, "caret": true
          },
          "content": "pub fn stream_frame(surface: &mut Surface, pipe: &mut ChildStdin) -> Result<()> {\n    let yuv = rgba_to_yuv420p(surface.peek_pixels())?;\n    pipe.write_all(&yuv.y_plane)?;\n    pipe.write_all(&yuv.u_plane)?;\n    pipe.write_all(&yuv.v_plane)?;\n    Ok(())\n}"
        },
        {
          "tag": "terminal",
          "id": "term-pane",
          "start": "0s",
          "duration": "until:voice1@end + 0.5s",
          "style": {"width": "100%", "height": "300px", "fontSize": "22px"},
          "attrs": {
            "prompt": "$ ", "typingSpeed": 34, "cols": 68, "rows": 7, "showHeader": true, "title": "zsh — j2v",
            "commands": [
              {"cmd": "j2v validate project.json --json", "output": "{\"valid\": true, \"errors\": 0}", "pauseAfter": "0.5s"},
              {"cmd": "j2v render project.json -o .j2v/out.mp4", "output": "✓ Streamed 450 YUV420p frames at 159 FPS"}
            ]
          }
        }
      ]
    }
  ]
}
```
