# J2V Configuration Guide

This guide explains how to configure Text-to-Speech (TTS) services (Sarvam AI, OpenAI-compatible endpoints, ElevenLabs) and Forced Aligner services using J2V's JSON configuration system and the `j2v config` CLI.

---

## 1. Overview & File Locations

J2V supports saving all keys, endpoints, models, and timeouts into JSON configuration files. This eliminates the need to hardcode sensitive API keys inside video project files (`project.json`) or export environment variables for every terminal session.

### Configuration Hierarchy & Locations

J2V resolves settings through a 7-stage cascade (highest priority wins):

1. **CLI Flags**: `--config <path>`, `--align-endpoint`, `--align-mode`, `--align-timeout`
2. **Process Environment Variables**: `SARVAM_API_KEY`, `ELEVENLABS_API_KEY`, `OPENAI_API_KEY`, `SUPERTONIC_ENDPOINT`, `J2V_ALIGN_ENDPOINT`, etc.
3. **Project JSON**: `tts` or `meta.tts` object inside `project.json`
4. **Local Project Config**:
   - `<project_dir>/.j2v/config.json`
   - `<project_dir>/j2v.config.json`
5. **Dotenv (`.env`)**: `<project_dir>/.env` or `<cwd>/.env`
6. **Global User Config**:
   - **Windows**: `%APPDATA%\j2v\config.json` (or `~/.j2v/config.json`)
   - **Linux / macOS**: `~/.config/j2v/config.json` (or `~/.j2v/config.json`)
   - Can be overridden via `J2V_CONFIG_DIR` or `J2V_CONFIG`
7. **Engine Defaults**: built-in catalog (`crates/j2v-types/data/default-tts.json`): `defaultModel: supertonic-local:supertonic-3`, plus the Sarvam and Supertonic-local service/model catalogs

---

## 2. Configuration Schema (`config.json`)

```json
{
  "tts": {
    "defaultModel": "supertonic-local:supertonic-3",
    "defaultVoice": "M1",
    "cacheDir": "<project_dir>/assets/tts (optional override; defaults to project-local assets/tts/)",
    "noCache": false,
    "services": {
      "sarvam": {
        "kind": "sarvam",
        "enabled": true,
        "apiKey": "sk_live_1234567890abcdef",
        "baseUrl": "https://api.sarvam.ai",
        "apiKeyEnv": "SARVAM_API_KEY",
        "timeoutMs": 30000,
        "defaultModel": "bulbul:v4-flash"
      },
      "supertonic-local": {
        "kind": "openaiCompatible",
        "enabled": true,
        "baseUrl": "http://127.0.0.1:7788/v1",
        "timeoutMs": 120000,
        "defaultModel": "supertonic-3"
      }
    }
  },
  "align": {
    "mode": "auto",
    "provider": "http",
    "endpoint": "http://127.0.0.1:8000/align",
    "apiKey": "align_secret_token",
    "timeoutSecs": 60,
    "modelId": "mms-300m-1130-forced-aligner-ONNX-int8"
  }
}
```

Narrator nodes select a model with strict `model="service:model"` (e.g. `"sarvam:bulbul:v4-flash"`), falling back to `tts.defaultModel`. Run `j2v voices --list-languages` / `j2v voices --language hi-IN --json` (or MCP `list_languages` / `list_voices`) to see the live catalog — voice lists are generated from config, never hardcoded.

Each service entry may also declare the models it serves and, per model, its supported languages and voices (`models[]` → `languages[]`, `voices[]`). That is how you teach J2V about a self-hosted endpoint or a model the built-in catalog does not know; the schema and a worked example are in [§5.3](#53-service-catalog-models-languages-and-voices-json-only). The same `tts` object can live in a project's `project.json` when a video should ship with its own catalog.

---

## 3. CLI Management: `j2v config`

The `j2v config` command suite lets you inspect and modify settings directly from your shell without opening or editing JSON files by hand.

### Initialize Configuration
```bash
# Create starter global configuration (~/.j2v/config.json)
j2v config init

# Create starter local configuration in current project (.j2v/config.json)
j2v config init --local

# Force overwrite an existing file
j2v config init --force -f custom-config.json
```

### Set Settings
Keys support both dot-notation and convenient shorthand aliases:
```bash
# Set the global default model (strict service:model)
j2v config set tts.defaultModel "sarvam:bulbul:v4-flash"
j2v config set tts.defaultVoice "aparna_hi_customer"

# Set Sarvam AI credentials
j2v config set tts.services.sarvam.apiKey "sk_live_1234567890abcdef"
j2v config set tts.services.sarvam.defaultModel "bulbul:v3"

# Set Supertonic base URL (OpenAI-compatible; J2V posts to /audio/speech)
j2v config set tts.services.supertonic-local.baseUrl "http://127.0.0.1:7788/v1"

# Disable a service without removing it
j2v config set tts.services.sarvam.enabled false

# Set Forced Aligner endpoint and credentials
j2v config set align.endpoint "http://127.0.0.1:8000/align"
j2v config set align.key "secret_align_key"
j2v config set align.mode "auto"
j2v config set align.timeout "45"

# Set locally for current project (.j2v/config.json)
j2v config set tts.defaultVoice "aparna_hi_customer" --local
```

### Get Settings
```bash
# Get a single setting (sensitive keys like API keys are masked by default)
j2v config get tts.services.sarvam.apiKey
# Output: sk_l****cdef

# Reveal sensitive API key in plaintext
j2v config get tts.services.sarvam.apiKey --reveal
# Output: sk_live_1234567890abcdef

# Show where the value was resolved from (global, local, or env)
j2v config get align.endpoint --source
# Output: http://127.0.0.1:8000/align (global: C:\Users\user\.j2v\config.json)
```

### List All Settings
```bash
# Human-readable list of active settings
j2v config list

# Machine-readable JSON output (ideal for AI coding agents)
j2v config list --json

# Reveal unmasked keys
j2v config list --reveal
```

### Unset Settings
```bash
# Remove a key from global configuration
j2v config unset tts.services.sarvam.apiKey

# Remove a key from local configuration
j2v config unset tts.defaultVoice --local
```

### Show Configuration Paths
```bash
j2v config path
# Output:
# Global: C:\Users\user\AppData\Roaming\j2v\config.json (exists)
# Local:  C:\Users\user\my-project\.j2v\config.json (not found)
```

---

## 4. Passing `--config` to Other Commands

All rendering, preview, and inspection commands accept the global `--config <path>` flag:

```bash
# Render video using an explicit service configuration file
j2v render project.json --config production-services.json -o output.mp4

# Extract frame with custom aligner/TTS config
j2v frame project.json -t 1.5s --config staging.json -o preview.png

# Query voices with a custom service configuration
j2v voices --language hi --config my-keys.json
j2v voices --service sarvam --config my-keys.json
```

---

## 5. Key Reference

`j2v config set|get|unset` addresses values with dot paths (`tts.services.sarvam.apiKey`). The reference below is grouped by configuration object instead: each section documents one object, its fields, and the single path pattern that reaches it from the CLI. Fields marked **JSON only** are objects or arrays — author them by editing a config file (or a project's `tts` block); `j2v config set` rejects them.

### 5.1 TTS defaults — `tts`

CLI path: `tts.<field>`

| Field | Aliases | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `defaultModel` | `tts.model`, `tts.default` | string | *(none)* | Strict `"service:model"` used when a narrator omits `model` (e.g. `sarvam:bulbul:v4-flash`). |
| `defaultVoice` | `tts.voice` | string | *(none)* | Voice id used when neither the narrator nor the resolved model declares one. |
| `cacheDir` | `cacheDir` | string | OS cache dir (`%LOCALAPPDATA%\j2v\tts` / `~/Library/Caches/j2v/tts` / `$XDG_CACHE_HOME/j2v/tts`) | Directory for synthesized WAVs. Precedence: `J2V_TTS_CACHE_DIR` env > this setting > OS cache default. Relative paths resolve against the project directory. |
| `noCache` | `noCache` | boolean | `false` | Force re-synthesis on every run. |

`tts.align` is also accepted here; its fields are listed in [§5.4](#54-forced-aligner--align).

### 5.2 TTS service — `tts.services.<serviceId>`

CLI path: `tts.services.<serviceId>.<field>`. `<serviceId>` is a map key you choose (`sarvam`, `supertonic-local`, `eleven`, `openai`, `my-lab-tts`, …), so `tts.services.sarvam.apiKey` in the CLI is `services.sarvam.apiKey` in JSON. Setting a field on an id that does not exist yet creates the entry.

| Field | Aliases (after the id) | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `kind` | `driver`, `protocol` | string | *inferred* | Protocol driver: `openaiCompatible`, `sarvam`, or `elevenlabs`. Omit it and the id decides — contains `sarvam` → `sarvam`; starts with `eleven` → `elevenlabs`; otherwise `openaiCompatible`. |
| `enabled` | — | boolean | `true` | `false` hides the service from resolution and from voice listings (it also refuses synthesis with a clear error) without deleting its settings. |
| `displayName` | `name` | string | the service id | Label shown in `j2v voices`, MCP `list_voices`, and `j2v config list`. |
| `baseUrl` | `baseUrl`, `endpoint`, `url` | string | per kind (below) | API root. Supports `${ENV}` / `$ENV` interpolation. OpenAI-compatible drivers post to `<baseUrl>/audio/speech`. |
| `apiKey` | `apiKey`, `key` | string | *(none)* | Literal key. Supports `${ENV}` / `$ENV` interpolation. |
| `apiKeyEnv` | `apiKeyEnv`, `keyEnv` | string | *(none)* | Name of the environment variable holding the key (e.g. `SARVAM_API_KEY`). **Wins over `apiKey`** whenever that variable is set. |
| `timeoutMs` | `timeoutMs`, `timeout` | integer | per kind (below) | HTTP request timeout in milliseconds. |
| `defaultModel` | `defaultModel`, `model` | string | *(none)* | Informational default recorded for the service (shown by tools). Narrator resolution uses the top-level `tts.defaultModel`, not this field. |
| `models` | — | array | *(built-in catalog)* | **JSON only.** Models the service serves, each with its `languages` and `voices` — see [§5.3](#53-service-catalog-models-languages-and-voices-json-only). |

Per-kind defaults when the field is omitted:

| `kind` | `baseUrl` default | `timeoutMs` default | Authentication sent |
| :--- | :--- | :--- | :--- |
| `openaiCompatible` | *(none — required)* | `120000` | `Authorization: Bearer <apiKey>` (omitted when no key) |
| `sarvam` | `https://api.sarvam.ai` | `30000` | `api-subscription-key: <apiKey>` |
| `elevenlabs` | `https://api.elevenlabs.io/v1` | `60000` | `xi-api-key: <apiKey>` |

### 5.3 Service catalog: models, languages, and voices (JSON only)

`models` is an array of objects, so it cannot be set with `j2v config set` — edit the config file (global, `.j2v/config.json`, a `--config` file) or a project's `tts` block. You need it when:

- you point a service at your own endpoint (`baseUrl`) and want its voices to appear in `j2v voices`;
- you want a model the built-in catalog does not list (a new Sarvam/ElevenLabs model, another OpenAI-compatible server);
- you want language names or voice descriptions that match your team's terminology.

Structure:

```
services.<serviceId>.models[]        one entry per model ("service:model" model half)
├── name            required, the model id used in narrator model="service:model"
├── displayName     optional label
├── defaultVoice    optional voice id used when a narrator omits voice
├── languages[]     optional; "hi-IN" or { code, name, nativeName }
└── voices[]        optional
    ├── id          required, the value a narrator puts in voice=
    ├── name        optional display name
    ├── gender      optional: "male" | "female" | "neutral"
    ├── description optional one-liner shown by j2v voices
    ├── useCases    optional guidance shown by j2v voices
    └── languages[] optional; exact or base tags, "*" = every language
```

Worked example — a self-hosted OpenAI-compatible server with two voices:

```json
{
  "tts": {
    "defaultModel": "my-lab-tts:lab-voice-2",
    "services": {
      "my-lab-tts": {
        "kind": "openaiCompatible",
        "displayName": "My Lab TTS",
        "baseUrl": "http://127.0.0.1:9000/v1",
        "apiKeyEnv": "LAB_TTS_API_KEY",
        "timeoutMs": 60000,
        "models": [
          {
            "name": "lab-voice-2",
            "displayName": "Lab Voice 2",
            "defaultVoice": "hana",
            "languages": [
              { "code": "en", "name": "English" },
              { "code": "ja", "name": "Japanese", "nativeName": "日本語" }
            ],
            "voices": [
              {
                "id": "hana",
                "name": "Hana",
                "gender": "female",
                "description": "Warm, low-energy narration.",
                "useCases": "Explainers, documentation walkthroughs",
                "languages": ["en", "ja"]
              },
              {
                "id": "kenta",
                "name": "Kenta",
                "gender": "male",
                "description": "Bright, upbeat delivery.",
                "useCases": "Promos, social clips",
                "languages": ["ja"]
              }
            ]
          }
        ]
      }
    }
  }
}
```

With that file in place:

```bash
j2v voices --service my-lab-tts --json          # both voices, with kind + enabled
j2v voices --list-languages --json              # en + ja now report my-lab-tts:lab-voice-2
j2v assets preview-voice --text "Hello" --lang ja \
  --model my-lab-tts:lab-voice-2 --voice kenta
```

Rules that apply to the catalog:

- **Merging.** What you declare is layered on top of the built-in catalog (`crates/j2v-types/data/default-tts.json`): services merge by id, models merge by `name`, and new ids/models are added. A model's `languages` / `voices` arrays replace the existing ones only when you provide a non-empty array, so you can override one voice list without restating credentials.
- **Languages.** Entries may be bare codes (`"hi-IN"`) or objects with display names. Matching ignores case and `_` vs `-`, and falls back to the base subtag, so `hi` and `hi-IN` match each other. `"*"` in a voice's `languages` matches every language.
- **Voice fallback.** Narrator `voice` → model `defaultVoice` → `tts.defaultVoice`. If none resolves, synthesis fails with a message naming the `service:model`.
- **Validation.** A catalog voice used with a language it does not list is a hard error; an id that is not in the catalog is passed through with a one-time warning, so cloned/custom voices still work.
- **Discovery.** `j2v voices --list-languages` lists each language once, attributed to the alphabetically first enabled service/model that declares it (deterministic across runs); `j2v voices --language <code>` still returns every service's voices for that language. `j2v voices --service <id> --model <name>` filters by catalog entry.

### 5.4 Forced aligner — `align`

CLI path: `align.<field>`

| Field | Aliases | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `mode` | `align_mode` | string | `auto` | `auto`, `estimate`, `none`, or `forced`. |
| `provider` | `align_provider` | string | `auto` | `http` or `auto`. |
| `endpoint` | `align.url`, `align_endpoint` | string | *(none)* | Forced-alignment HTTP endpoint URL. |
| `apiKey` | `align.key`, `align_key` | string | *(none)* | Bearer token / API key for the forced aligner. |
| `timeoutSecs` | `align.timeout`, `align_timeout` | integer | `60` | Forced-alignment timeout in seconds. |
| `modelId` | `align_modelid` | string | *(none)* | Model identifier recorded in the sidecar cache. |

---

## 6. Automation & AI Coding Agents

When configuring J2V in CI/CD pipelines or AI coding agent environments (Cursor, Claude, Antigravity, etc.), use the `j2v config` CLI directly:

```bash
# Query active configuration programmatically in JSON
j2v config list --json

# Set endpoint or secret keys
j2v config set tts.services.sarvam.apiKey "sk_live_..."
j2v config set align.endpoint "http://127.0.0.1:8000/align"
```

This keeps secrets scoped to local configuration files and environment variables, keeping the Model Context Protocol (MCP) server focused on core video rendering, animation inspection, and frame preview tasks.
