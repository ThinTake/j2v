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

- **Project-Default TTS**: The `narrator` node (`j2v_promo_vo`) intentionally omits `model` and `voice`, so it inherits your host project's `tts.defaultModel` and `tts.defaultVoice` (or global `~/.j2v/config.json` defaults). Embedded scenes therefore stay voice-agnostic; the two standalone `*.project.json` wrappers ship with HeyGen pinned (next section).
- **Self-Contained Vectors**: The official J2V icon (`assets/icons/j2v-icon.svg`) and ThinTake wordmark (`thintake-logo-light.svg`) are embedded inline, so `$ref` works from any project directory without broken relative asset paths.
- **Typography**: Uses ThinTake v1.1 fonts (`Plus Jakarta Sans`, `Inter`, `JetBrains Mono`). Include them in your host project's `fonts[]` array for exact brand typography (falls back cleanly to bundled `Google Sans` / `Noto Sans Mono` if omitted).
- **CTAs**: Directs viewers to `https://thintake.in` (with scannable QR code) and WhatsApp `91-8003355507`.

## Voiceover (HeyGen via OpenRouter)

Both standalone project wrappers ship a self-contained `tts` block that pins **HeyGen Voice Turbo** through OpenRouter, so no global config edit is needed — only an API key:

```powershell
$env:OPENROUTER_API_KEY = "sk-or-..."
$j2v = "C:\rust\target\debug\j2v.exe"
& $j2v render assets/promo/j2v-credit-horizontal.project.json -o .j2v/promo/j2v-credit-horizontal-heygen.mp4
& $j2v render assets/promo/j2v-credit-vertical.project.json   -o .j2v/promo/j2v-credit-vertical-heygen.mp4
```

| Setting | Value | Why |
| :--- | :--- | :--- |
| `defaultModel` | `heygen:heygen/heygen-voice-1-turbo:free` | OpenRouter model `heygen/heygen-voice-1-turbo:free` (the paid id needs a non-zero key spend limit) |
| `defaultVoice` | `sabrina` | Upbeat, lively female read — the ad/social-promo character |
| `responseFormat` | `pcm` (44100 Hz, mono) | HeyGen's OpenRouter endpoint is PCM-only; `wav`/`mp3` return `400`. The driver wraps the headerless PCM into WAV, so cache, duration and the 48 kHz mix bus stay on the normal path |
| `sendSpeed` | `false` | HeyGen rejects `speed != 1`; the narrator's `pace: 1.25` is kept only for offline duration estimates |

All ten voices exposed by the model are listed in the wrappers:

- **Female**: `sabrina` (ad/upbeat), `nadine` (calm narration), `tabitha` (conversational), `noelle` (soft/wellness), `meredith` (news/formal)
- **Male**: `vincent` (documentary), `bram` (calm/corporate), `gareth` (warm/podcast), `lucian` (casual demo), `weston` (friendly onboarding)

Swap voices with one line in either wrapper (or per narrator via `attrs.voice`):

```jsonc
"tts": { "defaultVoice": "bram" }
```

Natural HeyGen pacing makes the scene ~9.3 s (8.8 s of speech + tail) — longer than the ~7.7 s Supertonic default, which the timeline absorbs automatically because the scene duration is `until:j2v_promo_vo@end + 0.45s` and the SFX anchors (`@word:fast`, `@word:powered`, `@word:message`) track real word timings.
