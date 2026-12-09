# Helper Services (TTS & Forced Alignment)

Docker-packaged backend services for J2V. Use these when you want **neural TTS and
word-level alignment running locally**, either as backends for a natively built
`j2v` CLI or as part of the full stack in the repository root.

Nothing here is required to render video — J2V falls back to offline word-count
pace estimation when no TTS/aligner service is reachable.

| Service | Host port | Profile | Image / build | Purpose |
| :--- | :--- | :--- | :--- | :--- |
| `supertonic` | `7788` | `supertonic`, `all` | built from [`supertonic/Dockerfile`](supertonic/Dockerfile) | Supertonic 3 neural TTS — 31 languages, 10 voices (`M1`–`M5`, `F1`–`F5`) |
| `kokoro` | `8880` | `kokoro`, `all` | `ghcr.io/remsky/kokoro-fastapi-cpu:latest` | Kokoro FastAPI TTS — fast English/multilingual, OpenAI-compatible |
| `mms-aligner` | `7799` | *(always on)* | built from [`aligner/Dockerfile`](aligner/Dockerfile) | MMS-300m forced aligner (ONNX, CPU) for `@word:` narration anchors + HTML tester UI |

Both TTS services speak the **OpenAI-compatible** `POST /v1/audio/speech` protocol
(J2V's `openaiCompatible` driver). The aligner exposes `POST /align` and `GET /health`.

---

## Files in this directory

| File | Use it for |
| :--- | :--- |
| `docker-compose.dev.yaml` | **Recommended for local work.** Mirrors the stack, publishes every port on `0.0.0.0` with env-overridable host ports, adds healthchecks (works with `--wait`), reads `HF_TOKEN` from the environment. |
| `docker-compose.yaml` | Base/legacy helper stack. Fixed host ports (`7788:7788`, `8880:8880`, `7799:7799`), no healthchecks, `HF_TOKEN` hard-coded. |
| `supertonic/docker-compose.yml`, `kokoro/docker-compose.yml` | Per-service one-off files. Note: `supertonic/docker-compose.yml` still points at a stale `../../helpers/supertonic` build context — prefer the files above. |

---

## Quick start

```bash
# Everything: Supertonic + Kokoro + aligner
docker compose -f services/docker-compose.dev.yaml --profile all up -d

# One TTS engine only (aligner always starts)
docker compose -f services/docker-compose.dev.yaml --profile supertonic up -d
docker compose -f services/docker-compose.dev.yaml --profile kokoro up -d

# Block until every healthcheck passes (models loaded and serving)
docker compose -f services/docker-compose.dev.yaml --profile all up -d --wait

# Logs / stop
docker compose -f services/docker-compose.dev.yaml logs -f supertonic
docker compose -f services/docker-compose.dev.yaml down
```

With the legacy base file the same thing works, minus the port remapping:

```bash
docker compose -f services/docker-compose.yaml --profile all up -d
```

First build is slow: the Supertonic and aligner images **pre-bake model weights**
(no runtime downloads), so expect a multi-GB pull/build once.

---

## Published ports and environment

`services/docker-compose.dev.yaml` binds on `0.0.0.0` by default and lets you
remap every host port, so nothing collides with an existing 7788/8880/7799.

| Variable | Default | Meaning |
| :--- | :--- | :--- |
| `J2V_BIND_ADDR` | `0.0.0.0` | Bind address for all published ports. Set `127.0.0.1` for localhost-only. |
| `SUPERTONIC_HOST_PORT` | `7788` | Host port for Supertonic. |
| `KOKORO_HOST_PORT` | `8880` | Host port for Kokoro. |
| `ALIGNER_HOST_PORT` | `7799` | Host port for the MMS aligner (+ tester UI). |
| `HF_TOKEN` | *(empty)* | Hugging Face token. Raises rate limits and speeds first-run model resolution. |
| `KOKORO_THREADS` | `4` | ONNX intra-op threads for Kokoro. |
| `ALIGNER_THREADS` | `4` | `OMP_NUM_THREADS` for the aligner. |
| `ALIGNER_ENABLE_UI` | `1` | Serve the HTML alignment tester at `/` on the aligner port. |
| `ALIGNER_MODEL_ID` | `onnx-community/mms-300m-1130-forced-aligner-ONNX` | Aligner model id (recorded in sidecars). |
| `SUPERTONIC_CACHE_DIR` | `/root/.cache/supertonic3` | Supertonic weight cache (baked into the image). |

Example `.env` for a busy machine:

```dotenv
J2V_BIND_ADDR=127.0.0.1
SUPERTONIC_HOST_PORT=17788
KOKORO_HOST_PORT=18880
ALIGNER_HOST_PORT=17799
HF_TOKEN=hf_xxx
KOKORO_THREADS=2
ALIGNER_THREADS=2
```

All three services share the `hf-shared-cache` volume, so Hugging Face weights are
downloaded once across containers.

---

## Reaching the services from the host and from WSL

```bash
curl http://localhost:7788/docs      # Supertonic (FastAPI docs; /v1/audio/speech)
curl http://localhost:8880/health    # Kokoro
curl http://localhost:7799/health    # Aligner
open http://localhost:7799/          # Aligner HTML tester (ALIGNER_ENABLE_UI=1)
```

- **Docker running inside WSL** — `localhost:<port>` works directly from both WSL and Windows.
- **Docker Desktop (WSL2 backend)** — ports are published on the Windows host. From a
  WSL distro, `localhost` usually works; if not, use the Windows host IP:

  ```bash
  ip route show default | awk '{print $3}'   # then curl http://<that-ip>:7788/docs
  ```

  or `$(hostname).local`. From inside a container, use `host.docker.internal`.
- **Containers in the same compose stack** must keep using service DNS names
  (`http://supertonic:7788/v1`, `http://kokoro:8880/v1`, `http://aligner:7799/align`).
  Publishing ports does not change in-network name resolution.

If a port is already taken, the container fails with `bind: address already in use` —
remap it with `*_HOST_PORT` rather than editing the compose file.

---

## Wiring a native `j2v` CLI to these services

The built-in TTS catalog already points Supertonic at `http://127.0.0.1:7788/v1`, so
with the stack running you can narrate immediately:

```bash
j2v voices --list-languages                       # Supertonic + Sarvam catalog
j2v voices --language hi-IN --json
j2v render examples/narrator-demo.json -o .j2v/demo.mp4
```

Environment variables (highest precedence, override any config file):

```bash
export SUPERTONIC_ENDPOINT=http://127.0.0.1:7788/v1   # also SUPERTONIC_BASE_URL
export J2V_ALIGN_ENDPOINT=http://127.0.0.1:7799/align
export J2V_ALIGN_MODE=auto                            # auto | forced/required | estimate | off
```

Kokoro is **not** in the built-in catalog, so register it once. Either in
`.j2v/config.json` (per project) or `~/.j2v/config.json` (global):

```json
{
  "tts": {
    "defaultModel": "kokoro-local:kokoro",
    "services": {
      "kokoro-local": {
        "kind": "openaiCompatible",
        "displayName": "Kokoro (local)",
        "baseUrl": "http://127.0.0.1:8880/v1",
        "defaultModel": "kokoro",
        "timeoutMs": 120000,
        "models": [
          {
            "name": "kokoro",
            "defaultVoice": "af_bella",
            "voices": [
              { "id": "af_bella", "name": "af_bella", "gender": "female" },
              { "id": "am_michael", "name": "am_michael", "gender": "male" }
            ]
          }
        ]
      }
    }
  }
}
```

Then select it per narrator node with `model="kokoro-local:kokoro"` and a
`voice` such as `af_bella`. Check what the service advertises with:

```bash
curl http://localhost:8880/v1/audio/voices
```

Alignment config lives under `tts.align` (or `meta.tts.align`) in a project:

```json
{
  "tts": {
    "align": {
      "mode": "auto",
      "endpoint": "http://127.0.0.1:7799/align",
      "timeoutSecs": 60
    }
  }
}
```

`mode: "auto"` only aligns when the project actually uses `@word:` anchors;
`"estimate"` stays fully offline.

---

## Smoke tests

```bash
# Supertonic — synthesize a WAV
curl -s http://localhost:7788/v1/audio/speech \
  -H "Content-Type: application/json" \
  -d '{"model":"supertonic-3","input":"Hello from Supertonic","voice":"M1"}' \
  -o .j2v/supertonic.wav

# Kokoro — synthesize a WAV
curl -s http://localhost:8880/v1/audio/speech \
  -H "Content-Type: application/json" \
  -d '{"model":"kokoro","input":"Hello from Kokoro","voice":"af_bella"}' \
  -o .j2v/kokoro.wav

# Aligner — health + alignment of a base64 WAV payload
curl -s http://localhost:7799/health
# {"ok":true,"model":"onnx-community/mms-300m-1130-forced-aligner-ONNX","ui_enabled":true}

python - <<'PY'
import base64, json, urllib.request
wav = base64.b64encode(open(".j2v/supertonic.wav","rb").read()).decode()
req = urllib.request.Request(
    "http://localhost:7799/align",
    data=json.dumps({"audioWavBase64": wav, "text": "Hello from Supertonic", "lang": "en"}).encode(),
    headers={"Content-Type": "application/json"},
)
print(json.load(urllib.request.urlopen(req)))
PY
```

The easiest aligner check is the browser UI at <http://localhost:7799/> — upload a
WAV, paste the transcript, and inspect the returned word timings.

Write scratch audio/frames to `.j2v/` (git-ignored), not the repository root.

---

## Troubleshooting

| Symptom | Fix |
| :--- | :--- |
| `bind: address already in use` on 7788/8880/7799 | Remap with `SUPERTONIC_HOST_PORT` / `KOKORO_HOST_PORT` / `ALIGNER_HOST_PORT`, or stop whatever owns the port. |
| WSL cannot reach `localhost:<port>` | Docker Desktop publishes on the Windows host; use the host IP from `ip route show default` or `hostname.local`. Check `J2V_BIND_ADDR` is not `127.0.0.1` if you need LAN access. |
| First `up` hangs for minutes | Images pre-bake weights; watch progress with `docker compose -f services/docker-compose.dev.yaml logs -f`. |
| Supertonic returns 401/403 or downloads stall | Set `HF_TOKEN`; unauthenticated pulls are rate-limited. |
| `j2v` reports aligner unreachable | Confirm `J2V_ALIGN_ENDPOINT` points at the *published* port (`http://127.0.0.1:7799/align`), not `http://aligner:7799/align`, when running `j2v` outside Docker. |
| Out-of-memory or machine feels frozen | Lower `KOKORO_THREADS` / `ALIGNER_THREADS`, or run one TTS profile at a time. The aligner is capped at 4 CPU / 4 GB in the dev file. |
| Changed code in `aligner/server.py` not taking effect | Rebuild: `docker compose -f services/docker-compose.dev.yaml build mms-aligner` (no bind mounts). |

Useful commands:

```bash
docker compose -f services/docker-compose.dev.yaml ps
docker compose -f services/docker-compose.dev.yaml logs -f mms-aligner
docker compose -f services/docker-compose.dev.yaml restart supertonic
docker compose -f services/docker-compose.dev.yaml down -v   # also drops the HF weight cache
```

---

## Notes

- **CPU only.** These images target CPU inference (ONNX Runtime / `kokoro-fastapi-cpu`).
  Expect a few seconds per sentence; the TTS disk cache (OS cache dir `j2v/tts` by
  default — override with `J2V_TTS_CACHE_DIR` or `tts.cacheDir`) avoids
  re-synthesizing unchanged narration.
- **Aligner licensing.** The MMS-300m aligner weights are CC-BY-NC 4.0 (non-commercial).
  J2V does not bundle them — your deployment is responsible for complying, or for
  substituting a commercially permissive aligner.
- **Secrets.** `services/docker-compose.yaml` contains a literal `HF_TOKEN`; prefer
  `docker-compose.dev.yaml` (reads `${HF_TOKEN}`) and rotate that token if the repo is
  shared.
- For the full server stack (render engine + MCP + dashboard), use the root
  [`docker-compose.yml`](../docker-compose.yml) / [`docker-compose.dev.yml`](../docker-compose.dev.yml)
  instead; see [`DEPLOYMENT.md`](../DEPLOYMENT.md).
