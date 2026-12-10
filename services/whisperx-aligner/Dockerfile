# WhisperX forced aligner (CPU test image) — alternative to services/aligner (MMS ONNX).
#
# Only WhisperX's alignment half is used at runtime (whisperx.align +
# load_align_model over wav2vec2 CTC). J2V supplies the exact reference
# transcript, so no Whisper ASR (faster-whisper/CTranslate2), VAD, or
# diarization (pyannote) models are needed. That is why whisperx is
# installed --no-deps below and its alignment-path dependencies are
# installed explicitly from requirements.txt:
#   * avoids the multi-GB CUDA torch + triton wheels pip would otherwise
#     resolve for whisperx on Linux — torch/torchaudio come from the
#     PyTorch CPU index instead;
#   * keeps the image in the same weight class as the MMS aligner.
#
# To run on GPU instead, rebuild with CUDA torch wheels (drop the
# --index-url cpu step / use a CUDA base image) and set
# WHISPERX_DEVICE=cuda. On CPU the server auto-selects device=cpu.
FROM python:3.11-slim

WORKDIR /app

ARG WHISPERX_VERSION=3.8.6
ARG TORCH_VERSION=2.8.0

RUN apt-get update && apt-get install -y --no-install-recommends \
    libsndfile1 \
    && rm -rf /var/lib/apt/lists/*

# CPU-only torch/torchaudio FIRST, so later pip steps see the torch
# requirement as satisfied and do not pull CUDA wheels.
RUN pip install --no-cache-dir \
        --index-url https://download.pytorch.org/whl/cpu \
        torch==${TORCH_VERSION}+cpu torchaudio==${TORCH_VERSION}+cpu

# WhisperX itself (--no-deps: see header), then its alignment-path deps.
COPY requirements.txt .
RUN pip install --no-cache-dir --no-deps whisperx==${WHISPERX_VERSION} \
    && pip install --no-cache-dir -r requirements.txt

# Bake the English align model (HF equivalent of upstream's torchaudio
# WAV2VEC2_ASR_BASE_960H default) so first requests / offline runs do
# not download anything. Other languages download on first use (cache
# them in the hf-cache volume via docker-compose).
#
# NLTK punkt_tab sentence data is intentionally NOT baked: the server
# replaces whisperx's Punkt sentence splitter with a single-span one
# (see server.py), because sentence grouping does not affect the
# flattened word_segments this service returns, and punkt_tab is
# fetched from raw.githubusercontent.com which is unreliable from
# Docker build networks.
RUN python -c "from whisperx.alignment import align, load_align_model; print('whisperx alignment import ok')" \
    && python -c "import whisperx; whisperx.load_align_model('en', 'cpu', model_name='facebook/wav2vec2-base-960h'); print('align model baked')"

# Copy code and UI
COPY server.py index.html ./

EXPOSE 7800

ENV OMP_NUM_THREADS=4 \
    WHISPERX_PRELOAD_LANG=en \
    HF_HUB_DISABLE_PROGRESS_BARS=0 \
    HF_HUB_DISABLE_XET=1 \
    ENABLE_UI=1

CMD ["uvicorn", "server:app", "--host", "0.0.0.0", "--port", "7800", "--workers", "1"]
