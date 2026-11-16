# Audio & Text-to-Speech (TTS) Reference

> **Agent summary:** `'narrator'` lives in a scene: `text|src*, lang, voice, pace 0.5–2`. One node per idea — sync to words (`vo@word:forty`, `#2`, `#last`, `word:12`, `~end`), never split narration. Timing = warm-cache WAV length, else `words/2.5/pace`. Mix: voice `1.0`, music `0.18–0.25`, SFX `0.8–0.9`. Karaoke: `captions` + `audioId` + `wordHighlight`. Fast path: `j2v docs show agent/sound-and-voice`. MCP: `get_doc {id:"agent/sound-and-voice"}`.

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

Rules: with no explicit node `duration`, the segment lasts the clip's own length; with a `duration`, the clip plays into that window (`loop` repeats). Discover/audition: `j2v sfx list [--json]`, `j2v sfx preview <name> [-o .j2v/sfx/<name>.wav]`, MCP `list_sfx` / `preview_sfx` (returns the WAV path, never a binary blob). Full example: `examples/sfx-demo.json`.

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

## 5. Pluggable Text-to-Speech (TTS) Architecture

The `narrator` node synthesizes voiceovers programmatically. Crucially, **`narrator` nodes are completely decoupled from backend service names**. The node declares speech attributes (`text`, `lang`, `voice`, `pace`, `pitch`), while project configuration (`project.tts`) routes languages to the appropriate provider.

```mermaid
flowchart TD
    Node["'narrator' Node (text, lang, voice, pace)"] --> Router["RoutedTtsService (Language Matcher)"]
    Router --> CheckCache{"Disk Cache Exists?"}
    CheckCache -->|Yes| ReadCache["Read .j2v/cache/tts/<sha256>.wav"]
    CheckCache -->|No| Synthesize["Call Provider (Sarvam AI / Supertonic 3)"]
    Synthesize --> WriteCache["Write WAV to Cache"]
    WriteCache --> ExactDur["Read Exact Sample Duration from WAV Header"]
    ReadCache --> ExactDur
    ExactDur --> DAGUpdate["Reconcile DAG (Inject into _tts_duration)"]
```

---

## 6. TTS Providers

### 1. Sarvam AI (Indic Languages & Hinglish)

Optimized for Indian languages with support for conversational personas, regional dialects, and Hinglish.

- **Authentication**: `SARVAM_API_KEY` environment variable or `project.tts.sarvam.apiKey`.
- **Base URL**: `https://api.sarvam.ai` (configurable via `project.tts.sarvam.baseUrl`).
- **Models**:
  - `bulbul:v4-flash` (Default): 200+ persona voices in `voice_language_style` format.
  - `bulbul:v3`: Required for Malayalam (`ml-IN`) and Odia (`od-IN`), or classic voices.

#### Popular Sarvam Voice Catalog (`bulbul:v4-flash`)

| Voice ID | Name | Gender | Language | Recommended Use Cases |
| :--- | :--- | :--- | :--- | :--- |
| `aparna_hi_customer` | Aparna | Female | `hi-IN` | Customer care, explainers, announcements. |
| `shubh_hi_customer` | Shubh | Male | `hi-IN` | Financial services, tech guides, customer care. |
| `simran_en_customer` | Simran | Female | `en-IN` | Product explainers, software demos, support. |
| `shubh_enhi_ads` | Shubh | Male | `hi-IN`, `en-IN` | Hinglish conversational ads, promotional videos. |
| `simran_enhi_customer` | Simran | Female | `hi-IN`, `en-IN` | Hinglish e-commerce, walkthroughs. |
| `roopa_bn_conversational`| Roopa | Female | `bn-IN` | Bengali educational guides, explainers. |
| `bhavik_gu_conversation` | Bhavik | Male | `gu-IN` | Gujarati storytelling, business walkthroughs. |
| `chaitra_kn_conversation`| Chaitra| Female | `kn-IN` | Kannada educational content, announcements. |
| `ishita_mr_conversational`| Ishita | Female | `mr-IN` | Marathi presentations, commercials. |
| `anand_pa_conversation` | Anand | Male | `pa-IN` | Punjabi promotional videos, cultural content. |
| `gokul_ta_narration` | Gokul | Male | `ta-IN` | Tamil documentaries, educational content. |
| `kavitha_te_conversation`| Kavitha| Female | `te-IN` | Telugu walkthroughs, e-learning. |

---

### 2. Supertonic 3 (Multilingual & On-Device)

Ultra-fast neural speech synthesis across 31 global languages running locally via the Supertonic daemon.

- **Endpoint**: `http://127.0.0.1:7788/v1/tts` (configurable via `SUPERTONIC_ENDPOINT` or `project.tts.supertonic.endpoint`).
- **Supported Languages**: 31 ISO codes (`en`, `ko`, `ja`, `es`, `fr`, `de`, `it`, `ar`, `bg`, `cs`, `da`, `el`, `et`, `fi`, `hi`, `hr`, `hu`, `id`, `lt`, `lv`, `nl`, `pl`, `pt`, `ro`, `ru`, `sk`, `sl`, `sv`, `tr`, `uk`, `vi`).

#### Supertonic 3 Voice Catalog

| Voice ID | Name | Gender | Characteristics | Recommended Use Cases |
| :--- | :--- | :--- | :--- | :--- |
| `M1` | M1 | Male | Lively, upbeat energy, confident tone. | Promotional videos, tutorials, tech announcements. |
| `M2` | M2 | Male | Deep, grounded, calm, and serious. | Corporate content, documentaries, formal guidance. |
| `M3` | M3 | Male | Polished, authoritative, executive tone. | Business presentations, investor briefings. |
| `M4` | M4 | Male | Gentle, friendly, and approachable. | Educational content, onboarding guides. |
| `M5` | M5 | Male | Warm, soft-spoken storytelling quality. | Audiobooks, bedtime stories, emotional narration. |
| `F1` | F1 | Female | Calm, composed, steady delivery. | Customer support, guided instructions, meditation. |
| `F2` | F2 | Female | Bright, cheerful, lively, and spirited. | Social media shorts, playful marketing ads. |
| `F3` | F3 | Female | Articulate announcer, broadcast-ready. | Commercials, news-style narration, presentations. |
| `F4` | F4 | Female | Crisp, distinct, expressive delivery. | Product announcements, pitch decks, training. |
| `F5` | F5 | Female | Kind, soothing, and empathetic. | Supportive messages, healthcare, wellness guides. |

---

## 7. Language Routing Rules

The `RoutedTtsService` resolves the target provider using priority fallback rules:

1. **Exact Locale Match**: If `tts.languages["hi-IN"]` is configured, it matches `"sarvam"`.
2. **Base Language Match**: If `tts.languages["hi"]` is configured, it matches `"sarvam"`.
3. **Smart Indic Fallback**: If an Indic language (`hi`, `bn`, `gu`, `kn`, `ml`, `mr`, `od`, `pa`, `ta`, `te`) is requested without explicit configuration, it routes automatically to `"sarvam"`.
4. **Default Service**: All other languages fall back to `tts.defaultService` (defaults to `"supertonic"`).

---

## 8. Disk Caching (`TtsCache`)

Synthesized speech audio is cached on disk to enable offline rendering and eliminate duplicate network requests.

### Cache Key Computation
The cache key is computed as a SHA-256 hash of the normalized request parameters:
$$\text{key} = \text{SHA-256}(\text{provider} : \text{model} : \text{lang} : \text{voice} : \text{pace} : \text{pitch} : \text{trimmed\_text})$$

- **File Path**: `.j2v/cache/tts/<sha256>.wav` (or customized via `tts.cacheDir`).
- **Cache Invalidation**: Changing text, voice, pace, or model changes the SHA-256 hash and triggers re-synthesis.
- **Forced Bypass**: Setting `"noCache": true` in `project.tts` or passing `--no-cache` to the CLI forces fresh synthesis.

---

## 9. Voice & Language Discovery Tools

J2V includes discovery tools across the CLI and Model Context Protocol (MCP) server so agents and users can inspect available voices without guessing parameters.

### CLI Commands

```bash
# List all supported languages across enabled providers
j2v voices --list-languages

# List voices for English (defaults to Supertonic 3)
j2v voices --language en

# List voices for Hindi (defaults to Sarvam AI)
j2v voices --language hi-IN

# Filter by gender and query keyword
j2v voices --language en --gender female --query customer

# Output as machine-readable JSON
j2v voices --language hi-IN --json
```

### Model Context Protocol (MCP) Tools
AI pair-programming agents can query voices programmatically using MCP:
- **`j2v_list_languages`**: Returns all supported languages and their routed providers.
- **`j2v_list_voices`**: Returns filtered voice objects matching language, gender, model, and search queries.

---

## 10. Word-Level Timing (Pluggable Forced Alignment)

A `narrator` can drive sync at word granularity (`vo@word:engine#2`)
while narrating one continuous sentence. Word tables are resolved per
narrator **before** the timeline DAG, from the first available source:

1. **Alignment sidecar cache** — `<tts-cache-dir>/align/<sha256>.words.json`
   (written by `render`, reused by `frame`/`strip`/`duration`/`inspect`).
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
