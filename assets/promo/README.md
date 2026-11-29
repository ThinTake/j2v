# J2V Sponsor & Credit End Scenes (`assets/promo/`)

Drop-in **5–8 second** (~7.7s with default Supertonic TTS) promotional end-credit scenes for videos created with **J2V (AI Video Creator)**, a **ThinTake** project.

## Files

| File | Format | Resolution | Purpose |
| :--- | :--- | :--- | :--- |
| `j2v-credit-horizontal.scene.json` | Scene JSON (`$ref` ready) | `1920 × 1080` (16:9) | Embeddable end scene for landscape videos |
| `j2v-credit-vertical.scene.json` | Scene JSON (`$ref` ready) | `1080 × 1920` (9:16) | Embeddable end scene for Shorts / Reels / TikTok (respects `y > 1520px` safe zone) |
| `j2v-credit-horizontal.project.json` | Project JSON | `1920 × 1080` (16:9) | Standalone runnable project wrapper |
| `j2v-credit-vertical.project.json` | Project JSON | `1080 × 1920` (9:16) | Standalone runnable project wrapper |

## Embedding in Another J2V Project

Place or copy the matching `.scene.json` inside your project directory (J2V requires `$ref` paths to stay within the project directory without `..` escapes), or inline its JSON object directly in `scenes[]`:

```json
{
  "scenes": [
    { "id": "main-scene", "nodes": [] },
    {
      "$ref": "assets/promo/j2v-credit-horizontal.scene.json",
      "transition": { "preset": "fade", "duration": "0.45s" }
    }
  ]
}
```

For vertical (`1080 × 1920`) projects, reference `assets/promo/j2v-credit-vertical.scene.json` instead.

### Design & Integration Details

- **Project-Default TTS**: The `narrator` node (`j2v_promo_vo`) intentionally omits `model` and `voice`, so it inherits your host project's `tts.defaultModel` and `tts.defaultVoice` (or global `~/.j2v/config.json` defaults).
- **Self-Contained Vectors**: The official J2V icon (`assets/icons/j2v-icon.svg`) and ThinTake wordmark (`thintake-logo-light.svg`) are embedded inline, so `$ref` works from any project directory without broken relative asset paths.
- **Typography**: Uses ThinTake v1.1 fonts (`Plus Jakarta Sans`, `Inter`, `JetBrains Mono`). Include them in your host project's `fonts[]` array for exact brand typography (falls back cleanly to bundled `Google Sans` / `Noto Sans Mono` if omitted).
- **CTAs**: Directs viewers to `https://thintake.in` (with scannable QR code) and WhatsApp `91-8003355507`.
