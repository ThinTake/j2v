# Narration & Voiceover (J2V TTS)

Narration is **on by default** for brag videos. A narrator node gives the edit a
human spine, makes 15–25 seconds feel intentional, and lets visuals lock to
spoken words instead of guessed timestamps. Use `--no-voice` only when the user
asks for a music-only cut or when no TTS provider can be reached.

> **Never leave silent narrator nodes in a final render.** A `narrator` node
> with no reachable provider contributes timing but no voice audio. If TTS
> fails, either switch providers or remove narration and tell the user.

## 1. Pick a service:model, then discover its voices

Each narrator pins a strict `model="service:model"` (or inherits
`tts.defaultModel`); the live service catalog is exposed through tools.
**Never hardcode voice IDs** — services add/remove speakers and models, and a
future service should work without editing this skill.

Discover in this order:

- **MCP (local `j2v mcp` and the remote J2V server)**: `list_languages` →
  `list_voices` → `preview_voice`, passing `projectId` on the remote server or
  `projectPath` on local MCP. `list_voices` takes optional `service`,
  `model`, `language`, `gender`, `query`; `preview_voice` takes `text`,
  `lang`, `model`, `voice`, `pace`, `pitch`.
- **CLI**:
  ```powershell
  j2v voices --list-languages
  j2v voices -l <lang> --project project.json --json
  j2v voices -l <lang> --project project.json --query "upbeat" --json
  j2v assets preview-voice --text "..." --lang <lang> --voice <voice-id> `
    --project project.json --out .j2v --json
  ```
- **Older remote servers without voice-listing tools**: run the same
  `j2v voices` / `j2v assets preview-voice` commands locally against the same
  `project.json`. The local CLI and the server use the same provider registry
  and project TTS routing. If neither is available, use
  `get_doc("agent/sound-and-voice")` only as a fallback — do not invent a voice ID.

`list_languages` reports the owning `service`/`model` for each language;
use it to confirm which service will actually serve the voice. Choose
from the returned `description`, `useCases`, `gender`, and `model` fields, not
from memorized IDs. `preview_voice` returns `narratorAttrs`; paste those values
verbatim into the narrator node.

### 1a. Ask the user to pick the voice

If the user did **not** name a voice — or the cut needs more than one voice (one
per language, or one per character/role) and any of them is unnamed — **stop and
ask before writing narrator nodes.** Voice character changes the whole edit, so
silently picking one is not a neutral default.

Ask once per unnamed voice, in a single message when possible:

- Offer **3–5 real candidates** from `list_voices` / `j2v voices`, each with its
  `id`, its `service:model`, gender, and one line of character/use-case taken
  from `description` / `useCases`. Never invent or guess IDs.
- Lead with your recommendation and why it fits the tone (see `tones.md` →
  "Narration voice" for the character to look for).
- Say which language/role each voice is for when the video needs several
  ("English narrator", "Hindi narrator", "product character"), and how many
  distinct voices the cut needs before you ask.
- Optional but encouraged: synthesize 3–5 short `preview_voice` samples and show
  the `narratorAttrs` you would use for each, so "the second one" is unambiguous.
- Wait for the answer, then pin exactly that voice.

Only choose for the user when they explicitly delegate ("you pick", "any voice",
"surprise me") or the run is non-interactive/headless. Then take the top
tone-matched candidate and report which voice you used and why. Do not re-ask
later unless the user changes the tone or adds a language.

### What to look for by tone

| Tone | Voice character to search for | Pace |
| :--- | :--- | :--- |
| `default` | Lively, upbeat, confident, or bright/cheerful | 1.05–1.10 |
| `polished` | Polished, authoritative, calm, professional | 0.95–1.0 |
| `yc-parody` | Deep, calm, serious, authoritative | 0.98–1.02 |
| `chaotic` | Youthful, energetic, bright, playful | 1.12–1.18 |
| `deadpan` | Deep, calm, composed, minimal | 0.92–0.98 |
| `cinematic` | Deep, broadcast-ready, dramatic | 0.95–1.0 |
| `app-store` | Clear, professional, feature-benefit | 1.0–1.05 |

Use `query`/keyword filters (`upbeat`, `calm`, `announcer`, `narration`,
`conversational`) and `gender`/`model` filters to narrow the list. The tone
table describes what to pick, not which ID to pick.

## 2. Preview before writing the whole script

Do not write ten narrator nodes and discover the provider is unreachable.

- **MCP**: call `list_languages` → `list_voices` → `preview_voice` (local
  `j2v mcp` and the remote J2V server both expose them). Reuse the returned
  `narratorAttrs`.
- **Older remote servers without `preview_voice`**: call
  `check_connected_services()` to see which service is reachable, then run the
  local CLI preview below against the same `project.json`.
- **Local CLI**:
  ```powershell
  j2v voices --list-languages
  j2v voices -l <lang> --project project.json --json
  j2v assets preview-voice --text "You built it. Now brag about it." `
    --lang <lang> --model <service:model> --voice <voice-id> --project project.json --out .j2v --json
  ```
  **Always pass `--project`** so the preview uses the project's TTS config
  instead of the machine's global config. The returned `narratorAttrs` are the
  exact values to paste into the narrator node.

If the preview fails:
1. Pick another configured service and discover a voice for **that**
   service (`j2v voices -l <lang> --project project.json`).
2. If no provider works, run with `--no-voice`, keep music + SFX, and tell the
   user narration was unavailable. Do not silently ship a silent narrator.

## 3. Project TTS config

The project config must pin `tts.defaultModel` (strict `"service:model"`).
Each narrator uses its own `model` attr or inherits the default; `voice`
likewise falls back to the model/global default voice. There is no language
routing. The shape is service-agnostic:

```json
"tts": {
  "defaultModel": "supertonic-local:supertonic-3",
  "defaultVoice": "M1",
  "services": {
    "<service-id>": { "kind": "sarvam", "enabled": true, "apiKeyEnv": "SARVAM_API_KEY" }
  }
}
```

Supertonic example:

```json
"tts": {
  "defaultModel": "supertonic-local:supertonic-3",
  "defaultVoice": "M1",
  "services": {
    "supertonic-local": { "kind": "openaiCompatible", "baseUrl": "http://127.0.0.1:7788/v1" }
  }
}
```

Sarvam English:

```json
"tts": {
  "defaultModel": "sarvam:bulbul:v4-flash",
  "defaultVoice": "simran_en_customer",
  "services": {
    "sarvam": { "kind": "sarvam", "apiKeyEnv": "SARVAM_API_KEY" }
  }
}
```

Sarvam Indic (Hindi example):

```json
"tts": {
  "defaultModel": "sarvam:bulbul:v4-flash",
  "defaultVoice": "aparna_hi_customer",
  "services": {
    "sarvam": { "kind": "sarvam", "apiKeyEnv": "SARVAM_API_KEY" }
  }
}
```

Omit `cacheDir` in these examples on purpose: WAVs default to the shared OS
cache dir (`j2v/tts`), reused across projects and working directories. Set
`tts.cacheDir` (relative = project-relative) or `J2V_TTS_CACHE_DIR` only to
pin a location.

These are examples. Any TTS service registered in J2V works the same way: set
`defaultModel` to its `service:model`, add its service block, and
discover its voices with the tools. Do not add a service-specific voice table
to this skill.

Never put the API key in `project.json`; use `SARVAM_API_KEY` or the machine
config.

## 4. Narrator node placement and attrs

Put narrators **inside `scene.nodes[]`**, never at project root. One narrator
per idea or scene beat (1–3 sentences). Do not split one sentence across nodes;
prosody breaks.

```json
{
  "id": "vo-hook",
  "tag": "narrator",
  "start": "0.2s",
  "attrs": {
    "text": "You built it. Now brag about it in one command.",
    "lang": "en",
    "model": "<service:model>",
    "voice": "<voice-id>",
    "pace": 1.05,
    "pitch": 0.0,
    "volume": 1.0
  }
}
```

- `text` or `content` — the spoken script.
- `src` — optional pre-recorded WAV/MP3 instead of TTS.
- `lang` — `en`, `hi-IN`, `ta-IN`, etc.
- `model` — strict `service:model`; omit to inherit `tts.defaultModel`.
- `voice` — the exact id returned by `preview_voice` / `j2v voices`.
- `pace` — `0.9`–`1.25`; `1.05`–`1.12` for energetic tones.
- `pitch` — `-1..1`; keep `0.0` unless the tone needs a character.
- `volume` — `1.0`; voice stays dominant.

## 5. Narration drives the clock

Let the narrator determine scene length instead of hardcoding durations:

```json
{
  "id": "scene-01-hook",
  "duration": "until:vo-hook@end + 0.4s",
  "nodes": [
    { "id": "vo-hook", "tag": "narrator", "attrs": { "...": "..." } }
  ]
}
```

- J2V resolves the narrator's real WAV duration during the timeline pass and
  shifts downstream scenes. `until:vo@end + 0.4s` leaves a short settle handle.
- For a 15–25s video, budget roughly **40–60 spoken words** at 2.4–2.8 words/s.
  Punctuation and pauses cost time; when in doubt, cut words.
- After wiring narrators, run `get_duration` / `j2v duration`. If speech pushes
  past 25s, tighten the script — do not stretch the video.
- `estimate` alignment mode is for offline framing. It synthesizes word timings
  but **no audio**; final renders must use a real TTS service.

## 6. Word-level anchors

Every narrator gets a word-timestamp table. Anchor visual beats to words:

```json
{
  "tag": "counter",
  "id": "metric",
  "triggerBy": "vo-hook@word:one",
  "animations": [
    { "trigger": "vo-hook@word:one", "duration": "1.2s", "easing": "easeOutCubic",
      "properties": { "attrs.value": { "from": 0, "to": 128 } } }
  ]
}
```

Selectors:
- `vo@word:token` — start of the word.
- `vo@word:token~end` — end of the word.
- `vo@word:token~50%` — midpoint.
- Duplicate words: `vo@word:the#2`, `vo@word:the#last`, quoted phrase
  `vo@word:"half a millisecond"`, or 0-based index `vo@word:7`.
- `vo@start + 0.8s` / `until:vo@end` — speech-relative fallbacks.

Every `@word:` token must appear verbatim in that narrator's `text`.
Run `inspect_narrator_tokens` (remote) or `j2v inspect` (local) when punctuation
or duplicate words are ambiguous. Never guess a synonym.

## 7. Captions

Captions are **required** on vertical (9:16) when narration is on, optional on
16:9. They must bind the narrator:

```json
{
  "id": "captions",
  "tag": "captions",
  "triggerBy": "vo-hook@start",
  "duration": "until:vo-hook@end",
  "style": { "width": "100%", "height": "120px" },
  "attrs": {
    "audioId": "vo-hook",
    "wordHighlight": true,
    "highlightColor": "#FF4F00",
    "maxLines": 2
  }
}
```

- Without `audioId` (or explicit `cues`) captions render nothing.
- Keep them inside the platform-safe vertical band (`y: 180–1480px`).
- Keep them off 16:9 landscape unless the scene is quote-driven.

## 8. Mixing

- Voiceover: `1.0`.
- Music: `0.12–0.16` with ducking under the voice.
- SFX: `0.55–0.85`, short and sparse; duck music under voice.

```json
"audio": {
  "src": "assets/music/happy-beats-business-moves-vol-10-by-ende-dot-app.mp3",
  "volume": 0.16,
  "loop": true,
  "ducking": { "depth": 0.15, "attack": 0.3, "release": 0.8 }
}
```

`ducking` requires at least one narrator in the project or `validate` warns.

## 9. Tone → narration direction

| Tone | Voice character to search for | Pace | Direction |
| :--- | :--- | :--- | :--- |
| `default` | Lively, upbeat, confident, or bright/cheerful | 1.05-1.10 | Warm, conversational, one idea per sentence |
| `polished` | Polished, authoritative, calm, professional | 0.95-1.0 | Measured, confident, no hype |
| `yc-parody` | Deep, calm, serious, authoritative | 0.98-1.02 | Deadpan, matter-of-fact, zero winking |
| `chaotic` | Youthful, energetic, bright, playful | 1.12-1.18 | Short bursts, punchy, no filler |
| `deadpan` | Deep, calm, composed, minimal | 0.92-0.98 | Sparse, dry, long pauses |
| `cinematic` | Deep, broadcast-ready, dramatic | 0.95-1.0 | Declarative, trailer-scale |
| `app-store` | Clear, professional, feature-benefit | 1.0-1.05 | Feature-benefit, present tense |

Match the *script* voice to the tone too: `tones.md` describes the writing
personality; this table only picks the TTS persona.

## 10. Failure modes

| Symptom | Cause | Fix |
| :--- | :--- | :--- |
| `Speaker '<id>' is not recognized` / `Unknown voice` | A voice from the wrong model was used (e.g. a Supertonic ID sent to Sarvam) | Discover a voice for the active `service:model`; pin `model` on the narrator |
| Preview resolves to an unexpected service | Missing narrator `model` + machine-global `tts.defaultModel` | Pin `model` on the narrator; pass `--project` to every preview/list command |
| Supertonic connection error | Local daemon not running | Start the Supertonic daemon, or fall back to Sarvam / `--no-voice` |
| Sarvam 401/403 | Missing or invalid API key | Set `SARVAM_API_KEY` or config `tts.services.sarvam.apiKey`, or use Supertonic |
| Video has timings but no voice | `align.mode=estimate` or TTS failed | Final render must use a real service; check preview first |
| Captions blank | No `audioId`/`cues` | Add `attrs.audioId` |
| `ducking` warning | No narrator in project | Add narration or remove `ducking` |
| Speech overruns 25s | Script too long | Cut words/wording, not the duration |

## 11. Minimal narrated project skeleton

```json
{
  "version": "1.0",
  "meta": { "title": "Brag", "width": 1080, "height": 1920, "fps": 30, "background": "#0A0A0C" },
  "tts": {
    "defaultModel": "supertonic-local:supertonic-3",
    "defaultVoice": "M1"
  },
  "audio": {
    "src": "assets/music/<track>.mp3",
    "volume": 0.16,
    "loop": true,
    "ducking": { "depth": 0.15, "attack": 0.3, "release": 0.8 }
  },
  "scenes": [
    {
      "id": "scene-01-hook",
      "duration": "until:vo-hook@end + 0.4s",
      "nodes": [
        { "id": "vo-hook", "tag": "narrator", "start": "0.2s",
          "attrs": { "text": "You built it. Now brag about it in one command.",
                     "lang": "en", "model": "<service:model>", "voice": "<voice-id>", "pace": 1.05, "volume": 1.0 } },
        { "id": "headline", "tag": "h1", "content": "You built it.",
          "style": { "fontSize": "84px", "fontWeight": 800, "color": "#F7F7F5" },
          "animationIn": { "preset": "fadeInUp", "duration": "0.55s",
                           "easing": "easeOutCubic", "distance": 28 } },
        { "id": "captions", "tag": "captions",
          "triggerBy": "vo-hook@start", "duration": "until:vo-hook@end",
          "style": { "width": "100%", "height": "120px" },
          "attrs": { "audioId": "vo-hook", "wordHighlight": true, "maxLines": 2 } }
      ]
    }
  ]
}
```
