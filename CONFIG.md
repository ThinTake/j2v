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
    "cacheDir": ".j2v/cache/tts",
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

## 5. Supported Key Reference Table

| Canonical Dot Path | Shorthand Aliases | Type | Description |
| :--- | :--- | :--- | :--- |
| `tts.defaultModel` | `tts.model`, `tts.default` | `string` | Strict `"service:model"` fallback (e.g. `sarvam:bulbul:v4-flash`) |
| `tts.defaultVoice` | `tts.voice` | `string` | Default voice id within the active model |
| `tts.cacheDir` | `cacheDir` | `string` | Disk path for synthesized audio WAV cache |
| `tts.noCache` | `noCache` | `boolean` | Set `true` to disable disk caching |
| `tts.services.<id>.kind` | — | `string` | Driver: `openaiCompatible`, `sarvam`, or `elevenlabs` |
| `tts.services.<id>.enabled` | — | `boolean` | Set `false` to disable a service without removing it |
| `tts.services.<id>.displayName` | — | `string` | Human-readable service name |
| `tts.services.<id>.baseUrl` | `baseUrl`, `endpoint`, `url` | `string` | Service base URL (OpenAI-compatible posts to `<baseUrl>/audio/speech`) |
| `tts.services.<id>.apiKey` | `apiKey`, `key` | `string` | API key (supports `${ENV}` interpolation; `apiKeyEnv` wins) |
| `tts.services.<id>.apiKeyEnv` | `apiKeyEnv`, `keyEnv` | `string` | Env var name holding the API key (e.g. `SARVAM_API_KEY`) |
| `tts.services.<id>.timeoutMs` | `timeoutMs`, `timeout` | `integer` | HTTP request timeout in milliseconds |
| `tts.services.<id>.defaultModel` | `defaultModel`, `model` | `string` | Default model name for the service |
| `align.mode` | `align_mode`, `align.mode` | `string` | Alignment mode: `auto`, `estimate`, `none`, `forced` |
| `align.provider` | `align_provider`, `align.provider` | `string` | Provider: `http`, `auto` |
| `align.endpoint` | `align.url`, `align_endpoint` | `string` | Forced-alignment HTTP endpoint URL |
| `align.apiKey` | `align.key`, `align_key` | `string` | Bearer token / API key for forced aligner |
| `align.timeoutSecs` | `align.timeout`, `align_timeout` | `integer` | Forced alignment timeout in seconds (default: `60`) |
| `align.modelId` | `align_modelid`, `align.modelId` | `string` | Model identifier string stored in sidecar cache |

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
