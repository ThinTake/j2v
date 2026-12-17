# Audio & Text-to-Speech (TTS) Reference

> **Agent summary:** `'narrator'` lives in a scene: set `text` + `model="service:model", lang, voice, pace 0.5–2` (OMIT `src` — `src*` is ONLY for pre-recorded audio and disables TTS synthesis). One node per idea — sync to words (`vo@word:forty`, `#2`, `#last`, `word:12`, `~end`), never split narration. `preview_voice` is strictly for previewing a model's voice/language selection (never use its WAV path as `src`). Timing = stored `assets/tts/` WAV length, else `words/2.5/pace`. Mix: voice `1.0`, music `0.18–0.25`, SFX `0.8–0.9`. Karaoke: `captions` + `audioId` + `wordHighlight`. Fast path: `j2v docs show agent/sound-and-voice`. MCP: `get_doc {id:"agent/sound-and-voice"}`.

This document specifies the audio mixing architecture, track definitions, audio decoding, resampling pipelines, and pluggable Text-to-Speech (TTS) providers in the J2V engine.

---

## 1. Master Audio Clock Invariant

The J2V audio subsystem (`j2v-audio`) operates on a strict **master audio clock invariant**:

```
Master Clock: 48,000 Hz | 32-bit Float (f32) | Stereo Interleaved Bus
```

### Architectural Guarantees
- **Zero Double-Resampling**: Every source asset (WAV, MP3, AAC, FLAC, OGG, or video soundtrack) is decoded once and resampled **exactly once** to 48 kHz.
- **Zero Generation Loss / Headroom**: All audio mixing and track accumulation occurs in 32-bit floating-point (`f32`) space, avoiding integer truncation or quantization noise before final encoding.
- **DAC Hard-Clipping**: After summing all active tracks, the interleaved stereo bus is clamped to `[-1.0, 1.0]` to prevent digital wrap-around distortion.
- **Lossless Hand-off**: The rendered mix bus writes directly to an uncompressed 32-bit float WAV file or streams to FFmpeg for high-bitrate AAC (`-b:a 320k`) or Opus encoding.

---

## 2. Project-Level `audio[]` Tracks

Project-level audio tracks run on the global timeline across scene boundaries. They are typically used for background music (BGM), ambient soundscapes, or global voiceovers.

```json
{
  "audio": [
    {
      "id": "soundtrack",
      "src": "assets/audio/background-beat.mp3",
      "start": "0s",
      "duration": "120s",
      "volume": 0.25,
      "pan": 0.0,
      "loop": true,
      "offset": 4.5,
      "muted": false
    }
  ]
}
```

### Schema Specification

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `id` | `string` | `None` | Optional identifier for track targeting. |
| `src` | `string` | *(required)* | Source asset: local file path, absolute path, HTTP/HTTPS URL, or `data:audio/...;base64,...` URI. |
| `start` | `number \| string` | `0.0` | Global video start timestamp (e.g. `0`, `"1.5s"`, `"45f"`). |
| `duration` | `number \| string` | *(total video)* | Playback window length. When omitted, plays until the end of the video. |
| `volume` | `number` | `1.0` | Linear volume gain clamped to `[0.0, 1.0]`. |
| `pan` | `number` | `0.0` | Stereo position clamped to `[-1.0, 1.0]`. Uses equal-power panning. |
| `loop` | `boolean` | `false` | When `true`, loops the audio clip to fill `duration`. |
| `offset` | `number` | `0.0` | Initial seek offset into the source asset in seconds. |
| `muted` | `boolean` | `false` | When `true`, mutes the track completely. |

### Equal-Power Stereo Panning

J2V implements the constant-power law curve ($\cos^2\theta + \sin^2\theta = 1$) to keep perceived sound loudness flat across the stereo field:

$$\theta = (pan + 1) \times \frac{\pi}{4}$$
$$\text{gain}_{\text{left}} = \cos(\theta), \quad \text{gain}_{\text{right}} = \sin(\theta)$$

---

## 3. Node-Level `audio` and `video` Elements

Audio elements placed within scenes run relative to scene start time and can anchor dynamically to neighboring visual elements.

```json
{
  "id": "sfx_pop",
  "tag": "audio",
  "triggerBy": "card@start + 0.1s",
  "attrs": {
    "src": "assets/audio/pop.wav",
    "volume": 0.8,
    "pan": -0.2,
    "playbackRate": 1.0,
    "loop": false,
    "playing": true,
    "muted": false,
    "offset": 0
  }
}
```

### Node Audio Attributes (`attrs`)

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `src` | `string` | *(required unless `sfx`)* | Audio asset path, HTTP URL, or Data URI. |
| `sfx` | `string` | *(required unless `src`)* | Procedural effect name — see §3b. `src` wins if both are set (warning). |
| `volume` | `number` | `1.0` | Volume gain from `0.0` (silent) to `1.0` (full). |
| `pan` | `number` | `0.0` | Stereo panning from `-1.0` (left) to `1.0` (right). |
| `playbackRate`| `number` | `1.0` | Playback speed multiplier clamped to `[0.1, 10.0]`. J2V uses linear fractional interpolation during mixing. |
| `loop` | `boolean` | `false` | Repeats source audio to fill the node lifespan. |
| `playing` | `boolean` | `true` | When `false`, contributes silence without reading samples. |
| `muted` | `boolean` | `false` | When `true`, skips mix accumulation. |
| `offset` | `number \| string`| `0.0` | Seek offset into audio asset (e.g. `1.5`, `"500ms"`, `"30f"`). |
| `pitch` | `number` | `1.0` | SFX-only: frequency multiplier clamped to `[0.25, 4.0]` (never changes duration). |
| `seed` | `integer` | *(name hash)* | SFX-only: deterministic synthesis seed. |
| `cps` | `number` | `14` | SFX-only (`typing`): ticks per second, clamped to `[1, 60]`. |
| `syncTo` | `string` | `null` | SFX-only (`typing`): node id whose typing reveal the ticks sync to (sample-accurate; falls back to `cps` metronome when unset). |
| `humanize` | `number` | `0.7` | SFX-only (`typing`): timing jitter `0..1`. |
| `duration` | `number` | *(catalog default)* | SFX-only: clip-length override in seconds, clamped to `[0.01, 5.0]`. |

### 3b. Procedural UI Sound Effects (`attrs.sfx`)

No audio files needed: the engine synthesizes UI sounds deterministically, offline, straight into the 48 kHz mix bus (peak-normalized to −6 dBFS; `volume` scales from there).

```json
{ "tag": "audio", "start": "vo@word:launch", "attrs": { "sfx": "whoosh", "volume": 0.55 } }
{ "tag": "audio", "start": "feature-card@start + 0.15s", "attrs": { "sfx": "pop", "volume": 0.45 } }
{ "tag": "audio", "start": "code-1@start", "duration": "3s",
  "attrs": { "sfx": "typing", "syncTo": "code-1", "volume": 0.3 } }
```

| Name | Character | Default length | Aliases |
| :--- | :--- | :--- | :--- |
| `click` | Crisp UI button click | 0.06s | `button-click` |
| `pop` | Soft bubble pop (card entrances) | 0.10s | — |
| `tick` | Tiny keyboard/UI tick | 0.025s | — |
| `typing` | Humanized key-tick pattern | 1.0s (`cps`/`syncTo`) | `keyboard` |
| `whoosh` | Airy left-to-right sweep | 0.40s | — |
| `chime` | Soft bell/chime | 1.0s | — |
| `success` | Two-note positive motif | 0.65s | `positive` |
| `error` | Low buzz/error tone | 0.22s | `negative` |
| `thud` | Low impact/land thump | 0.16s | — |
| `shutter` | Camera shutter click-clack | 0.15s | `camera` |
| `swoosh` | Fast bright sweep (snappy transitions) | 0.28s | — |
| `ding` | Short notification ding | 0.50s | — |
| `riser` | Rising tension sweep (build-ups) | 1.20s | `rise` |
| `notification` | Bell + high sparkle (alerts) | 0.80s | `notify` |
| `keypress` | Single mechanical keypress grain | 0.03s | `key` |
| `soft_pop` | Soft entrance pop (auto-foley mounts) | 0.10s | `softpop` |
| `soft_click` | Soft UI click (auto-foley taps) | 0.05s | `softclick` |
| `pen_scratch` | Pen scratch (auto-foley ink/annotate strokes) | 0.30s | `penscratch`, `scratch` |
| `subtle_whoosh` | Subtle whoosh (auto-foley camera moves/transitions) | 0.50s | `subtlewhoosh`, `soft_whoosh`, `softwhoosh` |

Rules: with no explicit node `duration`, the segment lasts the clip's own length; with a `duration`, the clip plays into that window (`loop` repeats). Discover/audition: `j2v sfx list [--json]`, `j2v sfx preview <name> [-o .j2v/sfx/<name>.wav]`, MCP `list_sfx` / `preview_sfx` (returns the WAV path, never a binary blob). Full example: `examples/sfx-demo.json`. The four `soft_*`/`pen_*`/`subtle_*` presets are voiced for **auto-foley** (§3c) but work as manual `attrs.sfx` too.

### 3c. Auto-Foley / Motion-Linked Micro-SFX (`autoSfx`)

Set one project-level block and the engine schedules subtle procedural cues from visual events automatically — no per-card `<audio>` boilerplate. Absent `autoSfx` (or `"enabled": false`) means zero cues.

```json
{
  "autoSfx": {
    "enabled": true,
    "style": "subtle-editorial",
    "gainDb": -18.0,
    "minGapMs": 180
  }
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `enabled` | `boolean` | `true` | Master switch. `false` emits zero cues. |
| `style` | `string` | `"subtle-editorial"` | `"subtle-editorial"` (default) \| `"crisp-tech"` (1.12× brighter pitch) \| `"minimal"` (0.7× quieter). |
| `gainDb` | `number` | `-18.0` | Output gain in dB (stays under narration; mixed peaks land below −12 dBFS). |
| `minGapMs` | `number` | `180` | Debounce window in ms: same-type cues closer than this are dropped (staggers never machine-gun). |

**Event extraction rules** (times are global seconds on the resolved timeline):
- Node with `animationIn` (`popIn`/`scaleIn`/`fadeInUp`) mounting at `t > 0.05s` → `soft_pop` at `global_start`.
- `cursor` waypoint with `click`/`doubleClick`/`tap` action, or `presenter` action with `tap`/`click` verb → `soft_click` at the action time.
- `presenter` `circle`/`underline`/`box`/`connect` action, or any node carrying `<mark annotate>` (`attrs.annotate*` / `annotate` in content) → `pen_scratch` stretched to `min(action.duration, 0.5s)`.
- `camera` node whose animated `zoom` delta exceeds `0.12`, or any scene with a non-`cut` transition (`duration > 0`) → `subtle_whoosh`.

**Post-pass**: cues sort chronologically; same-type cues inside `minGapMs` are dropped; survivors get deterministic ±4% pitch jitter (sorted-index seeded × style mult). Every cue ducks −6 dB (`≈0.501` gain, 0.05s attack / 0.2s release) while any `narrator` segment is active. Audition: render once and listen — `j2v render auto-foley-demo.json -o .j2v/auto-foley-demo.mp4`. Full example: `examples/auto-foley-demo.json` (ships with a two-scene voiceover so you can hear the cues duck under speech).

### Audio from `video` Nodes
`video` nodes automatically demux their embedded audio tracks. If a video asset has no audio stream, J2V skips audio mixing silently without logging errors or failing the render.

---

## 4. Decoding & Resampling Pipeline

The J2V audio pipeline is built on **Symphonia** (multi-format decoding) and **Rubato** (sinc FFT resampling).

```mermaid
flowchart LR
    Source["Audio Source (WAV, MP3, AAC, FLAC, OGG, Video, Data URI)"] --> CacheNative["AudioCache (Native PCM)"]
    CacheNative --> Resampler["Rubato FFT Resampler (1024-chunk sinc)"]
    Resampler --> Cache48k["AudioCache (48kHz Stereo f32)"]
    Cache48k --> Mixer["Mix Segments (Equal-Power Pan, Volume, Rate)"]
    Mixer --> ClampedBus["Clamped Stereo Bus [-1.0, 1.0]"]
    ClampedBus --> Encoder["FFmpeg AAC / Opus Pipe"]
```

### 1. Multi-Format Decoding (Symphonia)
- Supports WAV, MP3, AAC/M4A, OGG Vorbis, FLAC, ALAC, and MP4/WebM embedded audio.
- Bit-exact native decoding to 32-bit floating-point planar PCM (`channels × frames`).
- Mono sources are automatically duplicated into dual-channel stereo.

### 2. High-Fidelity Resampling (Rubato)
- Resamples sources whose native sample rate differs from 48,000 Hz (e.g. 44.1 kHz, 22.05 kHz, 16 kHz).
- Configured with `Fft::<f32>::new` using `FixedSync::Both` and a 1024-sample FFT window, preventing spectral aliasing.

### 3. Content-Addressed Caching (`AudioCache`)
- Thread-safe memory cache (`Mutex<HashMap>`).
- Caches both the native decoded PCM and the resampled 48kHz stereo clip.
- Identical audio assets referenced multiple times across a video are decoded and resampled only once.

---

## 5. Config-Driven Text-to-Speech (TTS) Architecture

The `narrator` node synthesizes voiceovers programmatically. Each narrator pins an explicit model via a strict **`model="service:model"`** attribute (e.g. `model="sarvam:bulbul:v4-flash"`); when omitted, the global/project **`tts.defaultModel`** applies. `lang` is forwarded to the provider API and used to validate the voice — it never selects the service.

```mermaid
flowchart TD
    Node["'narrator' Node (model, voice, text, lang, pace)"] --> Registry["TtsRegistry (strict service:model + defaults)"]
    Registry --> CheckCache{"Disk Cache Exists?"}
    CheckCache -->|Yes| ReadCache["Read <tts-cache-dir>/<sha256>.wav"]
    CheckCache -->|No| Synthesize["Call Protocol Driver (openaiCompatible / sarvam / elevenlabs)"]
    Synthesize --> WriteCache["Write WAV to Cache"]
    WriteCache --> ExactDur["Read Exact Sample Duration from WAV Header"]
    ReadCache --> ExactDur
    ExactDur --> DAGUpdate["Reconcile DAG (Inject into _tts_duration)"]
```

### TTS config schema

```jsonc
"tts": {
  "defaultModel": "supertonic-local:supertonic-3", // strict "service:model" fallback
  "defaultVoice": "M1",                            // default voice id within the active model
  "services": {
    "sarvam": {
      "kind": "sarvam",                 // optional; inferred from the service id — "openaiCompatible" | "sarvam" | "elevenlabs"
      "enabled": true,                 // defaults to true; false hides the service without deleting it
      "baseUrl": "https://api.sarvam.ai",
      "apiKeyEnv": "SARVAM_API_KEY",    // env name; process env wins over apiKey
      "timeoutMs": 30000,
      "defaultModel": "bulbul:v4-flash",
      "models": [{ "name": "bulbul:v4-flash", "defaultVoice": "aparna_hi_customer",
                   "languages": ["hi-IN", "en-IN", "..."], "voices": [...] }]
    },
    "eleven": {                         // model declaring speech audio tags
      "kind": "elevenlabs",
      "apiKeyEnv": "ELEVENLABS_API_KEY",
      "defaultModel": "eleven_v3",
      "models": [{
        "name": "eleven_v3",
        "defaultVoice": "rachel",
        "languages": ["en"],
        "voices": [...],
        "audioTags": [
          "laugh",
          { "tag": "whisper", "category": "delivery", "description": "Soft whispered speech", "example": "[whisper] Watch closely." }
        ]
      }]
    },
    "heygen": {                         // pcm-only provider behind OpenRouter
      "kind": "openaiCompatible",
      "baseUrl": "https://openrouter.ai/api/v1",
      "apiKeyEnv": "OPENROUTER_API_KEY",
      "defaultModel": "heygen/heygen-voice-1-turbo:free",
      "responseFormat": "pcm",          // "wav" (default) | "mp3" | "pcm"
      "pcmSampleRate": 44100,           // sample rate of the headerless pcm stream
      "pcmChannels": 1,                 // channel count of the headerless pcm stream
      "sendSpeed": false,               // HeyGen has no speed control (non-1 speed is a 400)
      "sendLanguage": false,            // HeyGen detects the language from `input`
      "models": [{ "name": "heygen/heygen-voice-1-turbo:free", "defaultVoice": "nadine",
                   "languages": ["en", "hi", "..."], "voices": [...] }]
    }
  }
}
```

### Resolution rules (no language routing)

1. **Model**: node `attrs.model` (strict `"service:model"`, split on the first `:`), else `tts.defaultModel`. Anything else is a hard error.
2. **Voice**: node `attrs.voice`, else the model's `defaultVoice`, else `tts.defaultVoice`. Unknown voice ids pass through with a warning (custom/cloned voices); known voices are validated against their language list (`*` matches all, otherwise exact or base-tag match).
3. **Service**: must be `enabled`; referencing a disabled/unknown service or model is an explicit error naming the available `service:model` pairs.
4. **`lang`**: forwarded to the provider (`language_code` for Sarvam, `lang` for OpenAI-compatible unless `sendLanguage: false`) and used only for voice validation — never for service selection.

### Defaults cascade

Global config (`~/.j2v/config.json`) ← local project config (`.j2v/config.json`) ← explicit `--config` file ← project `tts` block, deep-merged per service and per model. When a project defines no `services`, the built-in catalog (`crates/j2v-types/data/default-tts.json`) supplies the Sarvam + Supertonic-local catalogs offline.

---

## 6. Protocol Drivers (3 — raw HTTP, no vendor SDKs)

### 1. `openaiCompatible` — OpenAI `/audio/speech`

Covers OpenAI, OpenRouter, local Supertonic/Kokoro endpoints. `POST {baseUrl}/audio/speech` with `{ model, input, voice, response_format, speed, lang }` and `Authorization: Bearer <apiKey>`. `pitch` is ignored (warned once).

Optional service fields tune the request per provider:

| Field | Default | Meaning |
| :--- | :--- | :--- |
| `responseFormat` | `"wav"` | `"wav"` \| `"mp3"` \| `"pcm"`. Unknown values fall back to `"wav"`. |
| `pcmSampleRate` | `44100` | Sample rate used to wrap a headerless `pcm` response into WAV. |
| `pcmChannels` | `1` | Channel count used to wrap a headerless `pcm` response into WAV. |
| `sendSpeed` | `true` | Forward narrator `pace` as `speed`. |
| `sendLanguage` | `true` | Forward narrator `lang` as `lang`. |

**PCM providers.** Some models (e.g. `heygen/heygen-voice-1-turbo:free` on OpenRouter) only return headerless signed 16-bit little-endian PCM and reject `wav`/`mp3`. Set `responseFormat: "pcm"` and the driver prepends a 44-byte RIFF/WAVE header at `pcmSampleRate`/`pcmChannels`, so the disk cache, duration probing, and mixer stay on the WAV path. A provider that answers with a real WAV container despite the `pcm` request is passed through untouched (never double-wrapped). HeyGen also has no speed control (a `speed` other than `1` is a `400`) and detects the language from the text, so its service entry sets `sendSpeed: false` and `sendLanguage: false`.

### 2. `sarvam` — Sarvam AI `/text-to-speech`

`POST {baseUrl}/text-to-speech` with `{ text, language_code, model, speaker (=voice), pitch (−0.5–0.5), pace (0.5–2.0), loudness: 1.0, speech_sample_rate: 48000, enable_preprocessing: true }` and `api-subscription-key` header. Base64 `audios[0]` decoded to WAV. Auth: `SARVAM_API_KEY` (or `tts.services.sarvam.apiKey`).

### 3. `elevenlabs` — ElevenLabs `/text-to-speech/{voice_id}` (raw `reqwest`)

`POST {baseUrl}/text-to-speech/{voice_id}` with `{ text, model_id (=model name), voice_settings: { stability, similarity_boost, speed (=pace) } }`, `xi-api-key` header, `Accept: audio/wav`. Auth: `ELEVENLABS_API_KEY` (or `tts.services.<id>.apiKey`).

> Voice catalogs are **not** documented here — they are generated from config. Run `j2v voices --list-languages` / `j2v voices --language hi-IN --json` (or MCP `list_languages` / `list_voices`) for the live catalog.

---

## 7. Disk Caching (`TtsCache`)

Synthesized speech audio is cached on disk to enable offline rendering and eliminate duplicate network requests.

### Cache Key Computation
The cache key is computed as a SHA-256 hash of the normalized request parameters:
$$\text{key} = \text{SHA-256}(\text{service} : \text{model} : \text{lang} : \text{voice} : \text{pace} : \text{pitch} : \text{trimmed\_text})$$

- **File Path & Naming**: `<tts-cache-dir>/<nodeId>-hash_<hash16>.wav` (where `<hash16>` is the first 16 hex characters of the SHA-256 above, and `<nodeId>` defaults to `narrator` when omitted). The directory resolves as: `J2V_TTS_CACHE_DIR` env > `tts.cacheDir` (project/global/local config) > `<project_dir>/assets/tts/` (project-local persistent storage, so generated speech travels with the project across machines and remains available offline even if a TTS provider goes down). Relative `cacheDir` values resolve against the project directory.
- **Node ID Rename Reuse**: If a narrator's `node.id` changes while `text` and TTS parameters stay the same, J2V resolves any existing `*-hash_<hash16>.wav` in the TTS directory and reuses it without re-calling the TTS API, materializing `<newNodeId>-hash_<hash16>.wav`.
- **Unused File Pruning**: After a successful full `render` / `render_video`, J2V prunes unreferenced J2V-managed `*-hash_<hex>.wav` files (and stale `align/*.words.json` sidecars when alignment ran) from `<project_dir>/assets/tts/`. Manual user files and any external shared `J2V_TTS_CACHE_DIR` / `tts.cacheDir` outside the project directory are never pruned.
- **Cache Invalidation**: Changing model, voice, pace, pitch, or text changes the SHA-256 hash and triggers re-synthesis.
- **Forced Bypass**: Setting `"noCache": true` in `project.tts` forces fresh synthesis.

---

## 8. Voice & Language Discovery Tools

Voice catalogs live in config — never hardcode them. Query the live catalog:

### CLI Commands

```bash
# List all supported languages across enabled services
j2v voices --list-languages

# List voices, optionally filtered (all flags optional)
j2v voices --language hi-IN
j2v voices --service sarvam --model bulbul:v4-flash --gender female --query customer

# Output as machine-readable JSON (includes service, model, kind per voice)
j2v voices --language hi-IN --json

# Include disabled services
j2v voices --list-languages --include-disabled

# List configured models and supported speech audio tags ([laugh], [whisper], ...)
j2v voices --audio-tags
j2v voices --audio-tags --service eleven --json
j2v voices --audio-tags --category delivery --query whisper
```

### Model Context Protocol (MCP) Tools
AI pair-programming agents can query voices and audio tags programmatically using MCP:
- **`list_languages`**: Returns all supported languages with their owning `service`/`model`.
- **`list_voices`**: Returns filtered voice objects plus per-model `models[]` summaries (`supportsAudioTags`, `audioTags`).
- **`list_audio_tags`**: Lists configured models and their supported `[tag]` speech audio tags (`service`, `model`, `category`, `query`, `includeDisabled` filters).

### Speech Audio Tags Behavior
- **Tag syntax**: English words or short phrases in square brackets inside `narrator` `attrs.text` (e.g. `[laugh]`, `[clears throat]`, `[whisper]`). Escape literal brackets with `\[...\]`. Numeric brackets like `[2024]` are ignored.
- **Model gating**: Models with non-empty `audioTags` receive the raw `[tag]` markers in TTS requests. Models without `audioTags` emit a `j2v validate` warning and automatically strip `[tag]` markers before TTS synthesis and cache-key hashing so tags are never read aloud.
- **Alignment & Subtitles**: `[tag]` markers are stripped before `estimate_narrator_duration`, forced word alignment, `@word:` indexing, and `<captions audioId="...">` subtitle synthesis. Standalone `.srt`/`.vtt` files are untouched.

---

## 9. Word-Level Timing (Pluggable Forced Alignment)

A `narrator` can drive sync at word granularity (`vo@word:engine#2`)
while narrating one continuous sentence. Word tables are resolved per
narrator **before** the timeline DAG, from the first available source:

1. **Alignment sidecar cache** — `<tts-cache-dir>/align/<sha256>.words.json` (defaults to `<project_dir>/assets/tts/align/<sha256>.words.json`; written by `render`, reused by `frame`/`strip`/`duration`/`inspect`, portable across `node.id` renames).
2. **HTTP aligner** — your own forced-alignment service (e.g. an
   MMS-300m container), called only on cache misses.
3. **Proportional estimator** — deterministic heuristic, always available,
   flagged `estimated: true`.

Nothing runs when the project has no `@word:` references (auto-detect):
no HTTP, no model, no extra I/O.

### Configuration (`tts.align`)

```jsonc
"tts": {
  "align": {
    "mode": "auto",       // "auto" | "off" | "required" | "estimate"
    "provider": "auto",   // "auto" | "http" | "estimate" ("local" reserved)
    "endpoint": "http://127.0.0.1:8000/align",
    "apiKey": "${ALIGN_API_KEY}",
    "modelId": "mms-300m-1130-forced-aligner-ONNX-int8",
    "timeoutSecs": 60
  }
}
```

Environment overrides: `J2V_ALIGN_MODE`, `J2V_ALIGN_ENDPOINT`,
`J2V_ALIGN_API_KEY`, `J2V_ALIGN_TIMEOUT`. CLI overrides: `render
--align-mode/--align-endpoint/--align-timeout`,
`frame`/`strip`/`duration`/`inspect --align-mode`.

- `mode: "auto"` (default) aligns only when `@word:` refs exist.
- `mode: "off"` never aligns (word refs become a validation error).
- `mode: "required"` fails loudly when the aligner is unreachable instead
  of falling back to the estimator.
- `mode: "estimate"` always uses the heuristic (fast previews, CI, offline).

> [!TIP]
> **Draft with `"estimate"`, render with `"auto"`.** During iteration —
> `validate`, `frame`, `strip`, `inspect`, or MCP `validate_project` /
> `capture_frame` before TTS audio exists — set `"tts": {"align":
> {"mode": "estimate"}}` (or pass `--align-mode estimate` /
> `J2V_ALIGN_MODE=estimate`). Word timings then resolve instantly from
> conversational-pace heuristics (~150 WPM) with no TTS audio, aligner
> service, or cache. Switch back to `"auto"` for the final render so word
> sync matches the real voiceover. If you see *"word-level alignment is
> required for narrator ... but narrator audio is unavailable"*, it means
> pre-render validation ran before synthesis — this mode flag (not a network
> fix) is the intended remedy.

### HTTP aligner contract

```text
POST {endpoint}  Content-Type: application/json
{ "audioWavBase64": "<wav bytes>", "text": "...", "lang": "en", "model": "..." }
→ 200 { "words": [{ "text": "the", "start": 0.12, "end": 0.34, "score": 0.91 }] }
```

Times are **source-audio seconds**; `score` is optional. A reference
server stub lives under `examples/align-server/`.

> [!CAUTION]
> **Weights are yours.** J2V never bundles aligner weights — notably the
> `mms-300m` family, which is **CC-BY-NC-4.0** (non-commercial only). Run
> your own container or point at per-language Apache-2.0 models.

### Debugging

```bash
j2v validate project.json            # word-target validation (narrator-only)
j2v inspect project.json --timings   # dump every narrator's word table
```
