# Sketch — serve MMS-300m forced alignment behind the J2V HTTP contract.
#
# YOU supply the weights (CC-BY-NC-4.0 — non-commercial use only):
#   1. Log in:  huggingface-cli login
#   2. Build:   docker build -f Dockerfile.mms -t j2v-aligner .
#   3. Run:     docker run -p 8000:8000 j2v-aligner
#
# Then point J2V at it:
#   "tts": { "align": { "endpoint": "http://127.0.0.1:8000/align",
#                       "modelId": "mms-300m-1130-forced-aligner-ONNX-int8" } }
#
# The service must implement:
#   POST /align {"audioWavBase64","text","lang","model"}
#   -> {"words":[{"text","start","end","score"}],"model":"..."}
# with times in SOURCE-AUDIO seconds. See server.py for the exact schema.
#
# Reference decoding (ctc-forced-aligner style, adapted):
#   - resample request WAV to 16 kHz mono, normalize (do_normalize)
#   - uroman-romanize per word for non-Latin scripts, lowercase [a-z']
#   - interleave <star> tokens between words; extra zero-log-prob class
#   - CTC Viterbi over 20 ms frames -> merge_repeats -> spans (blank-pad to
#     midpoints) -> per-word scores; chunk ~30 s with 2 s overlap for long
#     audio (attention is O(T^2))

FROM python:3.11-slim
WORKDIR /srv
RUN pip install --no-cache-dir fastapi uvicorn onnxruntime soundfile numpy uroman
# Weights are downloaded at BUILD time with YOUR credentials — never committed.
# Swap the model id for a per-language Apache-2.0 XLSR model for commercial use.
COPY server_mms.py /srv/server_mms.py
EXPOSE 8000
CMD ["uvicorn", "server_mms:app", "--host", "0.0.0.0", "--port", "8000"]
