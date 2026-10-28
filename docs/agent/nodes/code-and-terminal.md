# Code & Terminal

```json
{
  "tag": "rich-code",
  "triggerBy": "voice@start + 0.15s",
  "duration": "until:voice@end",
  "style": {"width": "100%", "height": "420px", "fontSize": "22px"},
  "attrs": {
    "language": "rust",
    "theme": "dracula",
    "showFrame": true,
    "title": "engine.rs",
    "showLineNumbers": true,
    "typing": true,
    "typingSpeed": 34,
    "caret": true
  },
  "content": "pub fn render_scene(scene: &Scene) -> Frame {\n    let mut surface = Surface::new(1920, 1080);\n    scene.rasterize(&mut surface);\n    surface.to_yuv420p()\n}"
}
```

```json
{
  "tag": "terminal",
  "triggerBy": "voice@start + 0.2s",
  "duration": "until:voice@end",
  "style": {"width": "100%", "height": "380px", "fontSize": "22px"},
  "attrs": {
    "prompt": "$ ",
    "typingSpeed": 30,
    "cols": 72,
    "rows": 10,
    "showHeader": true,
    "title": "j2v-cli — zsh",
    "commands": [
      {"cmd": "j2v validate project.json --json", "output": "{\"valid\": true, \"errors\": 0, \"warnings\": 0}", "pauseAfter": "0.8s"},
      {"cmd": "j2v render project.json -o .j2v/out.mp4", "output": "Rendered 360 frames at 159 FPS (2.26s)"}
    ]
  }
}
```

## Critical Layout & Engine Rules

1. **PIN `<terminal>` DURATION**: A scripted `<terminal>` unmounts automatically when its typing script finishes (~3–4s), leaving the screen empty! **Always** set `"duration": "until:voice@end"` (or the last phrase in the scene) on `<terminal>`.
2. **READABLE FONT FLOOR**: Default 15px terminal/code text is illegible in video. Always set `"fontSize": "20px"` to `"24px"` in `style`.
3. **NO HALF-EMPTY WINDOWS**: Match container `height` (`340px–440px`) and `rows` (`8–12`) to the actual line count of your snippet, and place a telemetry/output summary row below so the window doesn't sit 60% blank.
4. **ENTRANCE RULE**: `typing: true` already animates reveal — pair with a simple `fadeIn` (`0.3s`) or mount at `t=0`, never `slideIn` or `popIn` (double animation).
5. **CODE MORPHING**: Use `attrs.codeSteps: [{"time": "0s", "code": "..."}, {"time": "2.5s", "code": "..."}]` to morph code in place rather than mounting/unmounting separate editors.
