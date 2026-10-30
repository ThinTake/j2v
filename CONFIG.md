# J2V Configuration Guide

This guide explains how to configure Text-to-Speech (TTS) providers (Sarvam AI, Supertonic) and Forced Aligner services using J2V's JSON configuration system and the `j2v config` CLI.

---

## 1. Overview & File Locations

J2V supports saving all keys, endpoints, models, and timeouts into JSON configuration files. This eliminates the need to hardcode sensitive API keys inside video project files (`project.json`) or export environment variables for every terminal session.

### Configuration Hierarchy & Locations

J2V resolves settings through a 7-stage cascade (highest priority wins):

1. **CLI Flags**: `--config <path>`, `--align-endpoint`, `--align-mode`, `--align-timeout`
2. **Process Environment Variables**: `SARVAM_API_KEY`, `SUPERTONIC_ENDPOINT`, `J2V_ALIGN_ENDPOINT`, etc.
3. **Project JSON**: `tts` or `meta.tts` object inside `project.json`
4. **Local Project Config**:
   - `<project_dir>/.j2v/config.json`
   - `<project_dir>/j2v.config.json`
5. **Dotenv (`.env`)**: `<project_dir>/.env` or `<cwd>/.env`
6. **Global User Config**:
   - **Windows**: `%APPDATA%\j2v\config.json` (or `~/.j2v/config.json`)
   - **Linux / macOS**: `~/.config/j2v/config.json` (or `~/.j2v/config.json`)
   - Can be overridden via `J2V_CONFIG_DIR` or `J2V_CONFIG`
7. **Engine Defaults**: `bulbul:v4-flash`, `http://127.0.0.1:7788/v1/tts`, `mode: auto`

---

## 2. Configuration Schema (`config.json`)

```json
{
  "tts": {
    "defaultService": "sarvam",
    "languages": {
      "hi": "sarvam",
      "en": "supertonic"
    },
    "cacheDir": ".j2v/cache/tts",
    "noCache": false,
    "sarvam": {
      "apiKey": "sk_live_1234567890abcdef",
      "baseUrl": "https://api.sarvam.ai",
      "model": "bulbul:v4-flash",
      "speaker": "simran_en_customer",
      "pace": 1.0,
      "timeout": 30000
    },
    "supertonic": {
      "endpoint": "http://127.0.0.1:7788/v1/tts",
      "timeout": 30000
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
# Set Sarvam AI credentials
j2v config set tts.sarvam.apiKey "sk_live_1234567890abcdef"
j2v config set sarvam.key "sk_live_1234567890abcdef"
j2v config set sarvam.model "bulbul:v4-flash"
j2v config set sarvam.speaker "simran_en_customer"

# Set Supertonic endpoint
j2v config set tts.supertonic.endpoint "http://127.0.0.1:7788/v1/tts"
j2v config set supertonic.endpoint "http://127.0.0.1:7788/v1/tts"

# Set Forced Aligner endpoint and credentials
j2v config set align.endpoint "http://127.0.0.1:8000/align"
j2v config set align.key "secret_align_key"
j2v config set align.mode "auto"
j2v config set align.timeout "45"

# Configure language routing
j2v config set tts.languages.hi "sarvam"
j2v config set tts.languages.en "supertonic"

# Set locally for current project (.j2v/config.json)
j2v config set sarvam.speaker "aparna_hi_customer" --local
```

### Get Settings
```bash
# Get a single setting (sensitive keys like API keys are masked by default)
j2v config get sarvam.key
# Output: sk_l****cdef

# Reveal sensitive API key in plaintext
j2v config get sarvam.key --reveal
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
j2v config unset sarvam.key

# Remove a key from local configuration
j2v config unset sarvam.speaker --local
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

# Query voices with custom provider config
j2v voices --language hi --config my-keys.json
```

---

## 5. Supported Key Reference Table

| Canonical Dot Path | Shorthand Aliases | Type | Description |
| :--- | :--- | :--- | :--- |
| `tts.defaultService` | `tts.default`, `defaultService` | `string` | Default TTS provider (`sarvam` or `supertonic`) |
| `tts.cacheDir` | `cacheDir` | `string` | Disk path for synthesized audio WAV cache |
| `tts.noCache` | `noCache` | `boolean` | Set `true` to disable disk caching |
| `tts.languages.<lang>`| `languages.<lang>` | `string` | Provider route for language code (e.g. `hi`, `en-IN`) |
| `tts.sarvam.apiKey` | `sarvam.key`, `sarvam.apiKey` | `string` | Sarvam AI API subscription key |
| `tts.sarvam.baseUrl` | `sarvam.url`, `sarvam.baseUrl` | `string` | Sarvam API base URL (default: `https://api.sarvam.ai`) |
| `tts.sarvam.model` | `sarvam.model` | `string` | Model ID (`bulbul:v4-flash`, `bulbul:v3`) |
| `tts.sarvam.speaker` | `sarvam.speaker` | `string` | Default speaker ID (e.g. `simran_en_customer`) |
| `tts.sarvam.pace` | `sarvam.pace` | `number` | Reading speed multiplier (e.g. `1.0`) |
| `tts.sarvam.timeout` | `sarvam.timeout` | `integer` | HTTP request timeout in milliseconds |
| `tts.supertonic.endpoint` | `supertonic.endpoint`, `supertonic.url` | `string` | Supertonic TTS HTTP endpoint (default: `http://127.0.0.1:7788/v1/tts`) |
| `tts.supertonic.timeout` | `supertonic.timeout` | `integer` | HTTP request timeout in milliseconds |
| `align.mode` | `align_mode`, `align.mode` | `string` | Alignment mode: `auto`, `off`, `required`, `estimate` |
| `align.provider` | `align_provider`, `align.provider` | `string` | Provider: `http`, `estimate`, `auto` |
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
j2v config set sarvam.key "sk_live_..."
j2v config set align.endpoint "http://127.0.0.1:8000/align"
```

This keeps secrets scoped to local configuration files and environment variables, keeping the Model Context Protocol (MCP) server focused on core video rendering, animation inspection, and frame preview tasks.
