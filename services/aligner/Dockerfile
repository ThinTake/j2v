FROM python:3.11-slim

WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends \
    libsndfile1 \
    git \
    git-lfs \
    curl \
    && rm -rf /var/lib/apt/lists/*

COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

# Bake model directly into container image to eliminate runtime downloads
RUN python -c "from transformers import AutoProcessor; AutoProcessor.from_pretrained('onnx-community/mms-300m-1130-forced-aligner-ONNX')" && \
    git lfs install && \
    git clone https://huggingface.co/onnx-community/mms-300m-1130-forced-aligner-ONNX

# Multilingual romanizer & language code normalizer
RUN pip install --no-cache-dir uroman langcodes language-data

# Copy code and UI
COPY server.py index.html ./

EXPOSE 7799

ENV OMP_NUM_THREADS=4 \
    ORT_TENSORRT_UNAVAILABLE=1

CMD ["uvicorn", "server:app", "--host", "0.0.0.0", "--port", "7799", "--workers", "1"]