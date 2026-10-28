# Extension: Coding Tutorial, Devtool & Terminal Walkthrough (`coding-tutorial`)

Use for programming tutorials, CLI tool demos, git workflows, and API integration walkthroughs (`1920x1080`, 45–180s).

## 1. Narrative Arc & Pacing

- **Act Structure**: Goal & Architecture → Step-by-Step Code/Command Execution → Output Verification.
- **Narration**: Pair-programmer persona, imperative and exact (*"Pass `--json` to inspect the schema output"*), ~125 WPM (`pace: 0.95`). Hold every typed command/snippet on screen for **≥ 3.0s** after typing completes.
- **Audio Mix**: Low BGM (`0.08–0.10`) so technical speech is crystal clear.

## 2. Palette & Typography Rules

- **Palette**: Obsidian Midnight (`bg: "#090D16"`, `surface: "#131C2E"`, `surfaceAlt: "#1B263B"`, `text: "#F8FAFC"`, `muted: "#94A3B8"`, `accent: "#22D3EE"`, `accent2: "#A3E635"`).
- **Theme Matching**: Syntax theme (`dracula` or `github-dark`) must match the dark scene surface. Never drop a blinding white code block onto a dark scene.
- **Font Floors**: Code & terminal `fontSize: "20px"` to `"24px"` (`JetBrains Mono`). Never leave `<terminal>` at its 15px default.

## 3. Full-Stage Code + Terminal Layout Blueprint (Zero Half-Empty Boxes)

Never place a 6-line snippet inside a 500px-tall empty box, and never leave 500px of blank canvas below two short boxes. Use either:
- **Layout A (60/40 Split Stage)**: Left column (`560px`) holds step header, explanation, and flag callouts; right column (`flex: 1`, `height: "680px"`) stacks `<rich-code>` (`height: "380px"`) above `<terminal>` output (`height: "270px"`).
- **Layout B (3-Tier Dual Pane)**: Tier 1 Header + Tier 2 Side-by-Side Code & Terminal (`height: "480px"`, 10–14 lines of code) + Tier 3 Bottom Command Flag / Status Bar (`height: "130px"`).

```json
{
  "tag": "div",
  "id": "right-code-terminal-stack",
  "style": {"flex": "1 1 0%", "height": "680px", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween", "gap": "24px"},
  "children": [
    {
      "tag": "rich-code",
      "id": "editor-pane",
      "start": "0s",
      "duration": "until:voice@end",
      "style": {"width": "100%", "height": "390px", "fontSize": "22px"},
      "attrs": {
        "language": "rust", "theme": "dracula", "showFrame": true, "title": "src/main.rs",
        "showLineNumbers": true, "typing": true, "typingSpeed": 36, "caret": true
      },
      "content": "pub fn render_scene(scene: &Scene) -> Result<Frame> {\n    let mut surface = Surface::new(1920, 1080)?;\n    scene.rasterize(&mut surface);\n    Ok(surface.to_yuv420p())\n}"
    },
    {
      "tag": "terminal",
      "id": "term-pane",
      "triggerBy": "voice@start + 0.2s",
      "duration": "until:voice@end",
      "style": {"width": "100%", "height": "266px", "fontSize": "22px"},
      "attrs": {
        "prompt": "$ ", "typingSpeed": 32, "cols": 68, "rows": 7,
        "showHeader": true, "title": "j2v — zsh",
        "commands": [
          {"cmd": "j2v validate project.json --json", "output": "{\"valid\": true, \"errors\": 0}", "pauseAfter": "0.6s"},
          {"cmd": "j2v render project.json -o .j2v/out.mp4", "output": "✓ Encoded 360 frames at 159 FPS"}
        ]
      }
    }
  ]
}
```

## 4. Coding Tutorial Engine Traps (Mandatory)

1. **PIN `<terminal>` DURATION**: Scripted `<terminal>` nodes automatically unmount as soon as their last command finishes typing! You **MUST** set `"duration": "until:voice@end"` on every `<terminal>` node so it stays on screen until the scene ends.
2. **MOUNT BOTH PANES EARLY**: In a Code + Terminal scene, mount both window frames at `0s` / `voice@start + 0.2s` so half the screen isn't blank during the first half of the voiceover.
3. **IN-PLACE `codeSteps`**: For multi-step edits to the same file, use `attrs.codeSteps` on one persistent `<rich-code>` pane rather than tearing down and recreating the editor.
