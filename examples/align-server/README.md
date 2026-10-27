# J2V HTTP aligner — reference server

J2V never bundles forced-alignment weights. Instead, point the pipeline at
your own aligner over HTTP:

```jsonc
// project.json
"tts": { "align": {
  "mode": "auto",
  "endpoint": "http://127.0.0.1:8000/align",
  "modelId": "my-aligner-v1"
} }
```

```bash
j2v render project.json -o out.mp4   # aligns on cache miss, writes sidecar
j2v inspect project.json --timings    # dump the word tables
```

## Contract

```text
POST {endpoint}  Content-Type: application/json
{ "audioWavBase64": "<wav bytes>", "text": "...", "lang": "en", "model": "..." }
→ 200 { "words": [{ "text": "the", "start": 0.12, "end": 0.34, "score": 0.91 }] }
```

- Times are **source-audio seconds** (J2V applies narrator
  `offset`/`playbackRate` itself).
- `score` is optional (defaults to 0). Keep the word list in transcript
  order — J2V interpolates tokens your model drops (digits, symbols,
  non-Latin scripts) and flags them `estimated`.
- `GET /health` is optional but recommended.

## This directory

- `server.py` — stdlib-only **stub** returning proportional timings (same
  heuristic as J2V's built-in estimator). Use it to test the wiring
  end-to-end without any ML weights:
  ```bash
  python server.py --port 8000
  ```
- `Dockerfile.mms` — sketch for serving the real
  `onnx-community/mms-300m-1130-forced-aligner-ONNX` model behind this
  contract (you supply the weights at build/run time).

> [!CAUTION]
> `facebook/mms-300m` and its ONNX conversions are **CC-BY-NC-4.0**
> (non-commercial only). Do not ship them inside commercial products.
> Prefer per-language Apache-2.0 wav2vec2 models (e.g.
> `facebook/wav2vec2-base-960h` for English) or keep MMS weights on your
> own non-commercial infra.
