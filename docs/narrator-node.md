# `<narrator>` Node & Pluggable Multi-Provider TTS

The `<narrator>` node provides seamless Text-to-Speech (TTS) audio narration for J2V projects. It functions as an invisible timeline anchor that automatically synthesizes speech from text scripts, caches audio on disk, computes exact sample-accurate durations, and mixes speech into the video soundtrack alongside background music and sound effects.

Crucially, **`<narrator>` nodes are completely decoupled from backend service names**. You specify only speech attributes (`text`, `lang`, `voice`, `pace`, `pitch`). Project configuration (`project.tts`) routes each language to the appropriate service provider (e.g., Sarvam AI for Indic languages, Supertonic 3 for English, Korean, Japanese, and European languages).

---

## Quick Example

```json
{
  "tag": "narrator",
  "id": "intro_narration",
  "start": "0s",
  "attrs": {
    "text": "Welcome to our native Rust video rendering engine.",
    "lang": "en",
    "voice": "M1",
    "pace": 1.0,
    "volume": 1.0
  }
}
```

### Chaining Visuals to Narration

Any scene element can anchor its appearance to when speech starts or finishes using relative trigger expressions:

```json
{
  "tag": "callout",
  "triggerBy": "intro_narration@start + 0.2s",
  "duration": "until:intro_narration@end",
  "attrs": {
    "title": "Now Speaking",
    "message": "Welcome to our native Rust video rendering engine."
  }
}
```

---

## Node Attributes

| Attribute | Type | Default | Description |
|-----------|------|---------|-------------|
| `text` | `string` | `""` | The script text to synthesize. (Can also be provided via `content`). |
| `src` | `string` | `None` | Optional pre-recorded audio file path. If provided, TTS synthesis is bypassed. |
| `lang` | `string` | `"en"` | BCP-47 language tag or ISO code (e.g. `en`, `hi-IN`, `bn-IN`, `ko`, `ja`). |
| `voice` | `string` | *(auto)* | Voice identifier (e.g., `M1`, `F1`, `aparna_hi_customer`, `shubh`). |
| `pace` | `number` | `1.0` | Speech rate multiplier (clamped to `[0.1, 5.0]`; `1.0` is standard speed). |
| `pitch` | `number` | `0.0` | Speech pitch adjustment (clamped to `[-0.5, 0.5]`). |
| `volume` | `number` | `1.0` | Playback volume gain from `0.0` (muted) to `1.0` (full). |
| `pan` | `number` | `0.0` | Stereo panning from `-1.0` (hard left) to `1.0` (hard right). |
| `playbackRate`| `number` | `1.0` | Resampling playback speed. |
| `loop` | `boolean`| `false` | Loops the audio clip to fill node duration. |
| `playing` | `boolean`| `true` | When `false`, contributes silence. |
| `offset` | `string \| number` | `0` | Skip into source audio (e.g., `"1.5s"`, `"45f"`, `2.0`). |

---

## Discovering Voices & Languages

You do not need to guess voice names or provider endpoints. Use the `j2v voices` CLI command or MCP tools:

### CLI Usage

```bash
# List all supported languages across enabled providers
j2v voices --list-languages

# List voices for English (defaults to Supertonic 3)
j2v voices --language en

# List voices for Hindi (defaults to Sarvam AI)
j2v voices --language hi-IN

# Filter by gender
j2v voices --language en --gender female

# Filter by model or search query
j2v voices --language hi-IN --query customer

# Resolve routing according to a specific project.json
j2v voices --language hi-IN --project my_project.json

# Output as JSON for scripts and agents
j2v voices --language hi-IN --json
```

### Model Context Protocol (MCP) Tools

When using AI pair-programming via MCP, two dedicated tools are available:

1. **`j2v_list_voices`**:
   - `language`: Target language code (e.g., `"en"`, `"hi-IN"`, `"ko"`, `"ja"`, `"fr"`).
   - `project_path`: *(Optional)* Path to `project.json` to resolve project-specific provider routing.
   - `gender`: *(Optional)* Filter by `"male"` or `"female"`.
   - `model`: *(Optional)* Filter by model (e.g. `"bulbul:v4-flash"`).
   - `query`: *(Optional)* Keyword search across names and use cases.
2. **`j2v_list_languages`**:
   - `project_path`: *(Optional)* Path to `project.json`.
   - `query`: *(Optional)* Keyword search.

---

## Supported TTS Providers

### 1. Sarvam AI (Indic Languages)

High-fidelity speech synthesis for 11 Indian languages, supporting conversational personas and code-mixed Hinglish.

- **Models**:
  - `bulbul:v4-flash` (Default): 200+ persona voice IDs in `voice_language_style` format (e.g., `aparna_hi_customer`, `simran_en_customer`, `shubh_enhi_ads`).
  - `bulbul:v3`: Short names (`shubh`, `priya`, `aditya`, `anushka`, `aarav`). Used automatically for Malayalam (`ml-IN`) and Odia (`od-IN`).
- **Supported Languages**: `hi-IN` (Hindi), `en-IN` (English - India), `bn-IN` (Bengali), `gu-IN` (Gujarati), `kn-IN` (Kannada), `ml-IN` (Malayalam), `mr-IN` (Marathi), `od-IN` (Odia), `pa-IN` (Punjabi), `ta-IN` (Tamil), `te-IN` (Telugu).
- **Environment Variable**: `SARVAM_API_KEY` (or configured in `project.tts.sarvam.apiKey`).
- **Master Audio Quality**: Synthesized directly at 48kHz WAV audio matching J2V's master mixing clock.

### 2. Supertonic 3 (Multilingual & On-Device)

Ultra-fast neural speech synthesis across 31 global languages running locally via `supertonic serve`.

- **Built-in Voices**:
  - **Male**:
    - `M1`: Lively, upbeat energy. Ideal for promotional videos and tutorials.
    - `M2`: Deep, grounded, and serious. Ideal for corporate content and documentaries.
    - `M3`: Polished and authoritative. Ideal for business presentations.
    - `M4`: Gentle and friendly. Ideal for educational and onboarding guides.
    - `M5`: Warm and storytelling. Ideal for audiobooks and bedtime stories.
  - **Female**:
    - `F1`: Calm and composed. Ideal for customer support and guided instructions.
    - `F2`: Bright, cheerful, and spirited. Ideal for social media and playful ads.
    - `F3`: Articulate announcer. Broadcast-ready for commercials and news.
    - `F4`: Crisp and confident. Ideal for pitch decks and product launches.
    - `F5`: Kind and soothing. Ideal for wellness and empathetic narration.
- **Supported Languages**: 31 ISO codes (`en`, `ko`, `ja`, `ar`, `bg`, `cs`, `da`, `de`, `el`, `es`, `et`, `fi`, `fr`, `hi`, `hr`, `hu`, `id`, `it`, `lt`, `lv`, `nl`, `pl`, `pt`, `ro`, `ru`, `sk`, `sl`, `sv`, `tr`, `uk`, `vi`, and `na` fallback).
- **Environment Variable**: `SUPERTONIC_ENDPOINT` (defaults to `http://127.0.0.1:7788/v1/tts`).

---

## Project Configuration & Provider Routing

You can configure providers and language dispatch rules inside `project.json` under `tts`:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Multilingual Showcase",
    "width": 1920,
    "height": 1080,
    "fps": 30
  },
  "tts": {
    "defaultService": "supertonic",
    "languages": {
      "hi": "sarvam",
      "hi-IN": "sarvam",
      "bn-IN": "sarvam",
      "ta-IN": "sarvam",
      "te-IN": "sarvam",
      "en": "supertonic",
      "ko": "supertonic"
    },
    "sarvam": {
      "apiKey": "sk_test_...",
      "baseURL": "https://api.sarvam.ai",
      "model": "bulbul:v4-flash"
    },
    "supertonic": {
      "endpoint": "http://127.0.0.1:7788/v1/tts",
      "timeout": 30000
    },
    "cacheDir": ".j2v/cache/tts"
  },
  "scenes": [
    {
      "id": "scene_1",
      "nodes": [
        {
          "tag": "narrator",
          "id": "speech_hi",
          "start": "0s",
          "attrs": {
            "text": "नमस्ते, जे2वी में आपका स्वागत है।",
            "lang": "hi-IN",
            "voice": "aparna_hi_customer"
          }
        },
        {
          "tag": "narrator",
          "id": "speech_en",
          "triggerBy": "speech_hi@end + 0.3s",
          "attrs": {
            "text": "Welcome to our video rendering system.",
            "lang": "en",
            "voice": "M1"
          }
        }
      ]
    }
  ]
}
```

### Routing Resolution Rules

1. **Exact Locale Match**: `languages["hi-in"]` → resolves `"sarvam"`.
2. **Base Language Match**: `languages["hi"]` → resolves `"sarvam"`.
3. **Smart Defaults**:
   - Indic languages (`hi`, `bn`, `gu`, `kn`, `ml`, `mr`, `od`, `pa`, `ta`, `te`) automatically route to `sarvam` when available.
   - All other languages route to `defaultService` (`"supertonic"`).

---

## Audio Caching & Timeline Synchronization

1. **Deterministic Hashing**: Synthesized speech files are saved to `.j2v/cache/tts/<sha256>.wav` based on `(provider, model, lang, voice, pace, pitch, text)`.
2. **Offline Rendering**: Once synthesized, projects render completely offline with zero duplicate network requests.
3. **Sample-Accurate Duration**: During `j2v render`, the engine reads the exact audio frame length from the WAV file and injects it into the timeline resolver. Chained animations like `triggerBy: "speech@end + 0.2s"` align with millisecond precision to the natural pauses in spoken audio.
4. **Waveform & Subtitle Integration**: Waveform visualizers (`<waveform audioId="speech_hi">`) and subtitles (`<captions audioId="speech_hi">`) sample directly from the narrator's audio clock and PCM envelope.
