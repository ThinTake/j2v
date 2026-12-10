FROM python:3.11-slim

WORKDIR /app

# Model baked into the image (processor files + the fp32 ONNX model the
# server actually loads). Override at build time to bake a different
# forced-aligner repo; runtime MODEL_ID env still takes precedence in
# server.py for on-demand downloads.
ARG MODEL_ID=onnx-community/mms-300m-1130-forced-aligner-ONNX
ENV MODEL_ID=${MODEL_ID}

# Runtime-only system deps (soundfile backend). git/git-lfs/curl were
# only needed by the old `git clone` bake step.
RUN apt-get update && apt-get install -y --no-install-recommends \
    libsndfile1 \
    && rm -rf /var/lib/apt/lists/*

COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

# Bake ONLY the files server.py loads: the processor files (vocab.json is
# how resolve_processor() finds the local copy) and onnx/model.onnx.
#
# This replaces the previous `git clone` of the whole HF repo, whose
# bake layer was 6.7GB: the clone's working tree carried eight ONNX
# variants (fp32 model.onnx 1.2GB used by this server, plus fp16/int8/
# uint8/Q4/bnb4/quantized copies ~2.2GB never loaded) and a ~3GB
# .git/lfs object store duplicating the same weights. Downloading the
# needed files into the same /app/<repo> layout keeps them immune to
# the hf-cache volume shadowing /root/.cache/huggingface, at ~1.3GB.
RUN python -c "import os, shutil; from huggingface_hub import snapshot_download; rid=os.environ.get('MODEL_ID', 'onnx-community/mms-300m-1130-forced-aligner-ONNX'); d=rid.split('/')[-1]; snapshot_download(repo_id=rid, local_dir=d, allow_patterns=['config.json', 'preprocessor_config.json', 'special_tokens_map.json', 'tokenizer.json', 'tokenizer_config.json', 'vocab.json', 'onnx/model.onnx']); shutil.rmtree(os.path.join(d, '.cache'), ignore_errors=True); print('baked', rid, '->', d)"

# Copy code and UI
COPY server.py index.html ./

EXPOSE 7799

ENV OMP_NUM_THREADS=4 \
    ORT_TENSORRT_UNAVAILABLE=1 \
    MODEL_ID=${MODEL_ID}

CMD ["uvicorn", "server:app", "--host", "0.0.0.0", "--port", "7799", "--workers", "1"]
