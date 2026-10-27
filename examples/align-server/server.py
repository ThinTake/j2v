#!/usr/bin/env python3
"""Reference HTTP aligner stub implementing the J2V word-timing contract.

Contract:
    POST {endpoint}  Content-Type: application/json
    {"audioWavBase64": "<wav bytes>", "text": "...", "lang": "en", "model": "..."}
    -> 200 {"words": [{"text": ..., "start": ..., "end": ..., "score": ...}],
              "model": "align-stub-v1"}

This stub distributes the decoded WAV duration proportionally (chars^0.6 +
punctuation pause) — the same heuristic as J2V's built-in estimator. It
exists so you can test the end-to-end wiring (`render` -> HTTP -> sidecar ->
`frame`) WITHOUT any ML weights.

To run a REAL aligner, replace `align()` with e.g.:
  - onnxruntime + `onnx-community/mms-300m-1130-forced-aligner-ONNX`
    (CC-BY-NC-4.0 — non-commercial use only; users supply their own weights),
  - per-language Apache-2.0 wav2vec2 XLSR models,
  - Whisper + DTW.

Stdlib only. Usage:
    python server.py [--host 127.0.0.1] [--port 8000]
"""

import argparse
import base64
import io
import json
import wave
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def wav_duration_secs(raw: bytes) -> float:
    try:
        with wave.open(io.BytesIO(raw), "rb") as w:
            frames = w.getnframes()
            rate = w.getframerate() or 16000
            return max(0.0, frames / float(rate))
    except Exception:
        return 0.0


def token_weight(token: str) -> float:
    w = max(1, len(token)) ** 0.6
    if token[-1:] in (".", "!", "?"):
        w += 0.8
    elif token[-1:] in (",", ";", ":"):
        w += 0.4
    return max(0.5, w)


def align(duration: float, text: str):
    tokens = text.split()
    if not tokens or duration <= 0:
        return []
    weights = [token_weight(t) for t in tokens]
    total = sum(weights)
    out, cursor = [], 0.0
    for i, tok in enumerate(tokens):
        end = duration if i + 1 == len(tokens) else cursor + duration * weights[i] / total
        out.append({
            "text": tok,
            "start": round(cursor, 3),
            "end": round(max(end, cursor), 3),
            "score": 0.0,
        })
        cursor = end
    return out


class Handler(BaseHTTPRequestHandler):
    server_version = "j2v-align-stub/1.0"

    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path.rstrip("/").endswith("/health") or self.path == "/":
            body = json.dumps({"ok": True, "model": "align-stub-v1"}).encode()
            self.send_response(200)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_error(404)

    def do_POST(self):
        length = int(self.headers.get("content-length", 0) or 0)
        try:
            req = json.loads(self.rfile.read(length) or b"{}")
        except Exception:
            self.send_error(400, "invalid JSON")
            return
        try:
            audio = base64.b64decode(req.get("audioWavBase64", ""))
        except Exception:
            self.send_error(400, "invalid audioWavBase64")
            return
        text = str(req.get("text", "") or "")
        duration = wav_duration_secs(audio)
        words = align(duration, text)
        body = json.dumps({"words": words, "model": "align-stub-v1"}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=8000)
    args = ap.parse_args()
    srv = ThreadingHTTPServer((args.host, args.port), Handler)
    print(f"j2v align stub listening on http://{args.host}:{args.port}/align")
    srv.serve_forever()


if __name__ == "__main__":
    main()
