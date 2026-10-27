import base64
import io
import os
import re
from dataclasses import dataclass
from pathlib import Path
from typing import List, Optional, Tuple

import langcodes
import numpy as np
import onnxruntime as ort
import soundfile as sf
import soxr
import uroman
from fastapi import FastAPI, HTTPException
from fastapi.responses import FileResponse
from pydantic import BaseModel
from transformers import AutoProcessor

MODEL_ID = os.getenv("MODEL_ID", "onnx-community/mms-300m-1130-forced-aligner-ONNX")
ENABLE_UI = os.getenv("ENABLE_UI", "false").strip().lower() in ("1", "true", "yes")
STATIC_HTML_PATH = Path(__file__).parent / "index.html"

app = FastAPI(title="MMS Forced Aligner Service")

session: Optional[ort.InferenceSession] = None
processor: Optional[AutoProcessor] = None
urom: Optional[uroman.Uroman] = None


def normalize_language_code(lang_query: Optional[str]) -> str:
    """
    Normalizes user-supplied language string to an ISO-639-3 three-letter code
    for uroman, using langcodes and language-data.
    Defaults to 'eng'.
    """
    if not lang_query or not lang_query.strip():
        return "eng"
    q = lang_query.strip().lower()
    if q in ("en", "eng", "english"):
        return "eng"
    if q in ("hi", "hin", "hindi"):
        return "hin"
    try:
        parsed = langcodes.Language.get(q)
        if parsed.is_valid():
            alpha3 = parsed.to_alpha3()
            if alpha3:
                return alpha3
    except Exception:
        pass
    try:
        parsed = langcodes.find(q)
        alpha3 = parsed.to_alpha3()
        if alpha3:
            return alpha3
    except Exception:
        pass
    return "eng"


def resolve_processor() -> AutoProcessor:
    repo_name = MODEL_ID.split("/")[-1]
    candidates = [
        Path(repo_name),
        Path("/app") / repo_name,
        Path(MODEL_ID),
        Path("/app") / MODEL_ID,
    ]
    for cand in candidates:
        if (cand / "vocab.json").is_file():
            return AutoProcessor.from_pretrained(str(cand))
    return AutoProcessor.from_pretrained(MODEL_ID)


def resolve_model_path() -> str:
    # 1. Direct explicit environment variable
    if env_path := os.getenv("MODEL_PATH"):
        if os.path.isfile(env_path):
            return env_path

    model_filename = os.getenv("MODEL_FILENAME", "model.onnx")
    repo_name = MODEL_ID.split("/")[-1]

    # 2. Check local directory candidates
    candidates = [
        Path(repo_name) / "onnx" / model_filename,
        Path("/app") / repo_name / "onnx" / model_filename,
        Path(MODEL_ID) / "onnx" / model_filename,
        Path("/app") / MODEL_ID / "onnx" / model_filename,
        Path("/app") / model_filename,
        Path("onnx") / model_filename,
        Path(model_filename),
    ]
    for cand in candidates:
        if cand.is_file():
            return str(cand.resolve())

    # 3. Fallback: load / download via huggingface_hub
    from huggingface_hub import hf_hub_download
    return hf_hub_download(repo_id=MODEL_ID, filename=f"onnx/{model_filename}")


@dataclass
class Point:
    token_index: int
    time_index: int
    score: float


class AlignRequest(BaseModel):
    audioWavBase64: str
    text: str
    lang: Optional[str] = "eng"
    model: Optional[str] = None


class WordAlignment(BaseModel):
    text: str
    start: float
    end: float
    score: float


class AlignResponse(BaseModel):
    words: List[WordAlignment]
    model: str


@app.on_event("startup")
def init():
    global session, processor, urom
    processor = resolve_processor()
    urom = uroman.Uroman()

    opts = ort.SessionOptions()
    opts.intra_op_num_threads = int(os.getenv("OMP_NUM_THREADS", "4"))
    opts.inter_op_num_threads = 1
    opts.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL

    model_path = resolve_model_path()
    print(f"Loading ONNX model from: {model_path}")
    session = ort.InferenceSession(
        model_path,
        sess_options=opts,
        providers=["CPUExecutionProvider"],
    )


def resample_to_16k_mono(audio_bytes: bytes) -> np.ndarray:
    with io.BytesIO(audio_bytes) as bio:
        data, sr = sf.read(bio, dtype="float32")
    if data.ndim > 1:
        data = np.mean(data, axis=1)
    if sr != 16000:
        data = soxr.resample(data, sr, 16000)
    # Peak normalization to prevent clipping and stabilize logit emissions
    max_val = np.max(np.abs(data))
    if max_val > 1e-6:
        data = (data / max_val * 0.95).astype(np.float32)
    return data.astype(np.float32)


def get_trellis(emission: np.ndarray, tokens: List[int], blank_id: int = 0):
    num_frames, num_tokens = emission.shape[0], len(tokens)
    trellis = np.full((num_frames + 1, num_tokens + 1), -float("inf"), dtype=np.float32)
    trellis[0, 0] = 0.0

    for t in range(num_frames):
        trellis[t + 1, 0] = trellis[t, 0] + emission[t, blank_id]
        for j in range(num_tokens):
            stay = trellis[t, j + 1] + emission[t, blank_id]
            move = trellis[t, j] + emission[t, tokens[j]]
            trellis[t + 1, j + 1] = max(stay, move)
    return trellis


def backtrack(trellis: np.ndarray, emission: np.ndarray, tokens: List[int], blank_id: int = 0):
    t, j = trellis.shape[0] - 1, trellis.shape[1] - 1
    path = []
    while j > 0 or t > 0:
        stay_score = (trellis[t - 1, j] + emission[t - 1, blank_id]) if t > 0 else -float("inf")
        change_score = (trellis[t - 1, j - 1] + emission[t - 1, tokens[j - 1]]) if (t > 0 and j > 0) else -float("inf")
        if change_score >= stay_score:
            prob = float(np.exp(emission[t - 1, tokens[j - 1]]))
            path.append(Point(j - 1, t - 1, prob))
            t -= 1
            j -= 1
        else:
            prob = float(np.exp(emission[t - 1, blank_id]))
            path.append(Point(j, t - 1, prob))
            t -= 1
    return path[::-1]


def prepare_word_tokens(words: List[str], iso_lang: str) -> Tuple[List[int], List[Tuple[str, Optional[int], Optional[int]]]]:
    """
    Romanizes words for non-Latin languages (e.g. Hindi, Bengali, Tamil, Arabic, etc.)
    using uroman with ISO-639-3 language context, then encodes each word using the
    MMS tokenizer. Retains token index ranges [start_idx, end_idx) mapped to the original words.
    """
    all_token_ids = []
    word_ranges = []

    for word in words:
        # Strip outer punctuation for clean romanization
        clean_w = re.sub(r"[^\w']", "", word)
        if not clean_w:
            word_ranges.append((word, None, None))
            continue

        # Romanize if uroman is initialized
        if urom is not None:
            rom = urom.romanize_string(clean_w, lcode=iso_lang)
        else:
            rom = clean_w

        # Keep only valid MMS vocabulary characters (Latin lowercase a-z and apostrophe)
        clean_rom = re.sub(r"[^a-z']", "", rom.lower())
        tokens = processor.tokenizer.encode(clean_rom, add_special_tokens=False) if clean_rom else []

        if not tokens:
            word_ranges.append((word, None, None))
            continue

        s_idx = len(all_token_ids)
        all_token_ids.extend(tokens)
        e_idx = len(all_token_ids)
        word_ranges.append((word, s_idx, e_idx))

    return all_token_ids, word_ranges


def build_word_alignments(
    word_ranges: List[Tuple[str, Optional[int], Optional[int]]],
    num_tokens: int,
    path: List[Point],
    frame_rate_hz: float = 50.0,
) -> List[WordAlignment]:
    token_spans = {}
    for pt in path:
        if 0 <= pt.token_index < num_tokens:
            if pt.token_index not in token_spans:
                token_spans[pt.token_index] = [pt.time_index, pt.time_index, [pt.score]]
            else:
                entry = token_spans[pt.token_index]
                entry[0] = min(entry[0], pt.time_index)
                entry[1] = max(entry[1], pt.time_index)
                entry[2].append(pt.score)

    alignments = []
    for word, s_idx, e_idx in word_ranges:
        if s_idx is None or e_idx is None:
            continue
        w_starts = []
        w_ends = []
        w_scores = []
        for idx in range(s_idx, e_idx):
            if idx in token_spans:
                s_t, e_t, scs = token_spans[idx]
                w_starts.append(s_t / frame_rate_hz)
                w_ends.append((e_t + 1) / frame_rate_hz)
                w_scores.extend(scs)

        if w_starts and w_ends:
            alignments.append(
                WordAlignment(
                    text=word,
                    start=round(float(min(w_starts)), 3),
                    end=round(float(max(w_ends)), 3),
                    score=round(float(np.mean(w_scores)) if w_scores else 0.0, 3),
                )
            )

    return alignments


@app.get("/health")
def health():
    return {"ok": True, "model": MODEL_ID, "ui_enabled": ENABLE_UI}


@app.post("/align", response_model=AlignResponse)
def align_endpoint(req: AlignRequest):
    try:
        raw_audio = base64.b64decode(req.audioWavBase64)
        waveform = resample_to_16k_mono(raw_audio)
    except Exception as e:
        raise HTTPException(status_code=400, detail=f"Invalid audio payload: {e}")

    words = req.text.split()
    if not words or len(waveform) == 0:
        return AlignResponse(words=[], model=MODEL_ID)

    iso_lang = normalize_language_code(req.lang)
    token_ids, word_ranges = prepare_word_tokens(words, iso_lang)
    if not token_ids:
        return AlignResponse(words=[], model=MODEL_ID)

    inputs = processor(waveform, sampling_rate=16000, return_tensors="np")
    logits = session.run(None, {session.get_inputs()[0].name: inputs.input_values})[0][0]

    logits_max = np.max(logits, axis=-1, keepdims=True)
    exp_logits = np.exp(logits - logits_max)
    log_probs = (logits - logits_max) - np.log(np.sum(exp_logits, axis=-1, keepdims=True))

    blank_id = processor.tokenizer.pad_token_id or 0
    trellis = get_trellis(log_probs, token_ids, blank_id=blank_id)
    path = backtrack(trellis, log_probs, token_ids, blank_id=blank_id)
    aligned_words = build_word_alignments(word_ranges, len(token_ids), path, frame_rate_hz=50.0)

    return AlignResponse(words=aligned_words, model=MODEL_ID)


# Register the UI route only when ENABLE_UI is active
if ENABLE_UI:
    @app.get("/", response_class=FileResponse)
    def serve_tester():
        if not STATIC_HTML_PATH.exists():
            raise HTTPException(status_code=404, detail="index.html not found")
        return FileResponse(STATIC_HTML_PATH)