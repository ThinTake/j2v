# J2V Intro Video

Self-contained J2V project for the 53-second J2V launch intro (11 scenes, 1920×1080 @ 30fps) covering both JSON-to-Video and JSON-to-Image (`images[]`).

The rendered `brag.mp4` / `brag.jpg` are build outputs and are not committed.

## Render locally

Requires `j2v` 0.1.21+ with the `j2v_3d` extension available (bundled in portable releases) and FFmpeg on `PATH` for MP4 output. Fonts (`Outfit`, `Inter`, `JetBrains Mono`, `Noto Sans Devanagari`) are fetched/cached by J2V on first use.

Run from **this directory** with an **absolute** project path (Windows `$ref` containment check and the 3D node's CWD-relative `src` both rely on this):

```powershell
cd examples\j2v-intro
j2v validate "$PWD\project.json" --json
j2v frame "$PWD\project.json" -t "scene-3d@85%" -o preview.png
j2v render "$PWD\project.json" -o ..\..\brag-output\j2v-intro.mp4 --fps 30 --crf 18
j2v images "$PWD\poster-images.json" -o ..\..\brag-output
```

## Structure

- `project.json` — palette variables, fonts, TTS defaults, music bed + ducking, styles, global progress overlay, template registration, 11 scene `$ref`s
- `poster-images.json` — companion `images[]` pack that batch-renders the README video thumbnail (`brag.jpg`, 1280×720 JPEG) and social Open Graph card (`og-card.png`, 1200×630 PNG) with zero FFmpeg
- `scenes/` — Hook, Meet J2V, JSON-to-Image (`03-images.json`), Built-in Nodes & CSS Bento (`04-rich-nodes.json`), Native Speed, Word-Synced Timeline, Agent-Native, Multilingual (EN / हिन्दी / ES), Templates + Rhai, Real 3D, Outro
- `templates/pulse-card.json` + `pulse-card.rhai` + `hooks/bar_pulse.rhai` — typed props, slots, `fragment()` loop, load-time `{{ }}`, stateful Rhai `onFrame` spring hook
- `assets/agy/` — generated key art (`hero_portal.png`, `engine_city.png`, `play_core.png`)
- `assets/models/` — `j2v_core.glb` and self-contained `j2v_core.gltf`, a custom emblem built with Three.js + `GLTFExporter` (26,124 tris, 19,785 verts, 0 textures, 0 extensions)
- `assets/shaders/` — SkSL-compatible GLSL backgrounds (`aurora.glsl`, `blueprint.glsl`, `ribbons.glsl` vocal-ribbon waves)
- `assets/voice/` — 11 aligned narrator WAVs (English, Hindi, Spanish)
- `assets/music/` and `assets/sfx/` — music bed and CC0 sound effects
- `assets/brand/` — official J2V mark and ThinTake wordmark (ThinTake branding appears in the hook, engine reveal, and outro lockup)

## Feature coverage

- Nodes: `shader`, `img`, `svg` (SMIL), `particles`, `waveform`, `terminal`, `rich-code`, `chart`, `math` (RaTeX), `table`, `qrcode`, `icon` (`lucide`/`tabler`/`simple`), `cursor`, `counter`, `ticker`, `diagram`, `3d`, bundled `browser`/`iphone`/`bento-grid`/`bento-card` templates, plus `$ref` modular scenes and 3 custom `pulse-card` template instances
- Narrative: 13 narrators with word alignment (`@word:` anchors, including Devanagari via 1-based indices)
- Motion: `camera`, `morph` / `blockReveal` / `zoomIn` / wipes, CSS keyframes, audio-reactive halo via `audioSrc` + `{{ }}`
- Audio: ducked music bed, timed SFX, 48kHz voice clips

## Asset credits

- **Key art & 3D model:** original assets created for this project (images generated in-house; 3D emblem modeled procedurally with Three.js).
- **Voice:** AI-synthesized clips (HeyGen Voice, voice `sabrina`) routed through J2V; check provider terms before redistribution.
- **Music:** “Happy Beats Business Moves Vol. 10” by Sascha Ende (ende.app), CC BY 4.0, bundled with the `j2v-brag` skill.
- **SFX:** Kenney.nl (CC0) and Keyboard Soundpack #1 by unicae_games (CC0), bundled with the `j2v-brag` skill.
- **Brand marks:** J2V icon from this repository’s `assets/icons/`; ThinTake wordmark from ThinTake’s brand kit (thintake.in), owned by ThinTake (OPC) Private Limited.
- **Shader inspiration:** `ribbons.glsl` adapts the harmonic audio-ribbon backdrop from the downloaded `j2v-intro` reference workspace (`04-audio-aurora.glsl`).
