"""WhisperX forced-aligner service — drop-in alternative to services/aligner (MMS).

Implements the exact J2V aligner contract used by crates/j2v-audio:

    GET  /health -> {"ok": true, "model": "...", "ui_enabled": bool, ...}
    POST /align  {"audioWavBase64": "<wav bytes>", "text": "...",
                  "lang": "en", "model": "optional align-model hint"}
                 -> {"words": [{"text": "...", "start": 0.0, "end": 0.0,
                                 "score": 0.0}, ...],
                     "model": "..."}

Times are source-audio seconds. Words whose characters fall outside the
wav2vec2 dictionary are omitted (J2V interpolates dropped tokens itself —
see merge_with_transcript in crates/j2v-audio/src/align/http.rs), matching
the MMS service's behaviour.

Alignment strategy — forced, not transcribe-then-align:
WhisperX's upstream pipeline is Whisper ASR followed by wav2vec2 CTC
alignment of the *recognised* transcript (whisperx.alignment.align).
J2V already knows the exact narrator text, so this service feeds the
reference text straight into whisperx.align() as a single segment
covering the whole utterance. That is a true forced alignment: no ASR
errors or hallucinations can leak into the timings, and no Whisper ASR
model needs to be loaded. Trade-off: the reference text must actually
match the audio (true for TTS narration, J2V's use case).
"""

import base64
import io
import os
import re
import threading
import time
import warnings
from contextlib import asynccontextmanager
from pathlib import Path
from typing import Dict, List, Optional, Tuple

# Keep Hugging Face download progress bars on (visible in container logs
# when a language model is fetched on first use) and silence the known
# transformers deprecation warning emitted while loading wav2vec2 CTC
# configs that still carry a `gradient_checkpointing` field — it is
# unrelated to inference and only pollutes the logs.
os.environ.setdefault("HF_HUB_DISABLE_PROGRESS_BARS", "0")
# Plain-HTTP downloads: hf-xet transfers were observed stalling at
# 0 bytes inside Docker; classic HTTP GETs are reliable here.
os.environ.setdefault("HF_HUB_DISABLE_XET", "1")
warnings.filterwarnings(
    "ignore", message=r".*gradient_checkpointing.*deprecated.*", category=UserWarning
)

import langcodes
import numpy as np
import soundfile as sf
import soxr
import torch
import whisperx
from fastapi import FastAPI, HTTPException
from fastapi.responses import FileResponse
from pydantic import BaseModel

try:  # Only used for display names / error messages; upstream constants.
    from whisperx.alignment import DEFAULT_ALIGN_MODELS_HF, DEFAULT_ALIGN_MODELS_TORCH
except Exception:  # pragma: no cover - older/newer whisperx layouts
    DEFAULT_ALIGN_MODELS_HF = {}
    DEFAULT_ALIGN_MODELS_TORCH = {}


class _SingleSpanSplitter:
    """Sentence splitter yielding the whole segment as one span.

    whisperx.align() uses NLTK Punkt (punkt_tab data, downloaded from
    raw.githubusercontent.com on first use) only to group aligned words
    into sentence sub-segments; the flattened result["word_segments"]
    that this service returns is identical either way. Replacing the
    loader removes that network dependency entirely — important in
    offline containers, and because the punkt_tab download is unreliable
    from Docker networks (observed SSL EOFs resetting the build).
    Set WHISPERX_USE_PUNKT=1 to keep upstream behaviour instead.
    """

    def span_tokenize(self, text: str):
        return [(0, len(text))] if text else []


if os.getenv("WHISPERX_USE_PUNKT", "").strip().lower() not in ("1", "true", "yes"):
    try:
        import whisperx.alignment as _wx_alignment

        _wx_alignment.nltk_load = lambda _path, *a, **kw: _SingleSpanSplitter()  # type: ignore[attr-defined]
    except Exception:
        pass  # Symbol renamed upstream: fall back to punkt_tab download path.

ENABLE_UI = os.getenv("ENABLE_UI", "false").strip().lower() in ("1", "true", "yes")
STATIC_HTML_PATH = Path(__file__).parent / "index.html"

# HF equivalent of upstream's torchaudio default for English
# (WAV2VEC2_ASR_BASE_960H == facebook/wav2vec2-base-960h). Baked into the
# image in the Dockerfile; loading it explicitly keeps English on the
# Hugging Face path regardless of torchaudio availability.
DEFAULT_EN_ALIGN_MODEL = "facebook/wav2vec2-base-960h"

# Above this duration a single CTC trellis (frames x chars) stops being
# cheap, so very long utterances are pre-split into sentence segments
# with char-proportional boundaries (see build_segments).
MAX_SINGLE_SEGMENT_SECS = float(os.getenv("WHISPERX_MAX_SEGMENT_SECS", "90"))


def resolve_device() -> str:
    env = os.getenv("WHISPERX_DEVICE", "auto").strip().lower()
    if env in ("cpu", "cuda"):
        return env
    return "cuda" if torch.cuda.is_available() else "cpu"


DEVICE = resolve_device()

# (lang, model_name-or-upstream-default) -> (model, metadata, display_name)
_model_cache: Dict[Tuple[str, Optional[str]], Tuple[object, dict, str]] = {}
# One inference+load lock: FastAPI sync endpoints run in a threadpool, and
# concurrent calls into the same torch model are not guaranteed safe.
_inference_lock = threading.Lock()


def normalize_language_code(lang_query: Optional[str]) -> str:
    """Normalize a J2V lang value ('en', 'en-US', 'hi-IN', 'hindi', ...).

    Returns an ISO-639-1 two-letter code, which is what WhisperX's
    load_align_model() expects as language_code. Falls back to 'en'.
    """
    if not lang_query or not lang_query.strip():
        return "en"
    q = lang_query.strip().lower().replace("_", "-")
    try:
        parsed = langcodes.Language.get(q)
        if parsed.is_valid():
            alpha2 = parsed.to_alpha2()
            if alpha2:
                return alpha2
    except Exception:
        pass
    primary = q.split("-")[0]
    if primary in ("english", "eng"):
        return "en"
    if primary in ("hindi", "hin"):
        return "hi"
    if len(primary) == 2 and primary.isalpha():
        return primary
    return "en"


def upstream_default_model_name(lang: str) -> Optional[str]:
    return DEFAULT_ALIGN_MODELS_TORCH.get(lang) or DEFAULT_ALIGN_MODELS_HF.get(lang)


def resolve_model_name(lang: str, req_model: Optional[str]) -> Optional[str]:
    """Pick the wav2vec2 align model handed to whisperx.load_align_model.

    Precedence: explicit per-request model (J2V sends its configured
    model_id; the stock 'aligner-default' means "no hint") >
    WHISPERX_ALIGN_MODEL_<LANG> > WHISPERX_ALIGN_MODEL >
    baked English HF default > None (WhisperX's own per-language default).
    """
    hint = (req_model or "").strip()
    if hint and hint.lower() not in ("aligner-default", "whisperx", "whisperx-aligner"):
        return hint
    per_lang = os.getenv(f"WHISPERX_ALIGN_MODEL_{lang.upper()}")
    if per_lang:
        return per_lang
    generic = os.getenv("WHISPERX_ALIGN_MODEL")
    if generic:
        return generic
    if lang == "en":
        return DEFAULT_EN_ALIGN_MODEL
    return None


# Essential files a Hugging Face wav2vec2 CTC repo needs for
# Wav2Vec2Processor/Wav2Vec2ForCTC.from_pretrained (both weight layouts).
# Optional extras (tokenizer.json, added_tokens.json, merges.txt) are
# deliberately excluded: if a repo only carries its tokenizer in that
# form, load_align_model downloads it itself as before.
_HF_MODEL_PATTERNS = [
    "config.json",
    "preprocessor_config.json",
    "tokenizer_config.json",
    "vocab.json",
    "special_tokens_map.json",
    "model.safetensors",
    "model.safetensors.index.json",
    "model-*.safetensors",
    "pytorch_model.bin",
    "pytorch_model.bin.index.json",
    "pytorch_model-*.bin",
]


def _is_torchaudio_model(model_name: str) -> bool:
    """True when whisperx.load_align_model will take its torchaudio path
    (those downloads already render tqdm progress via torch.hub)."""
    try:
        import whisperx.alignment as _wx_alignment

        torchaudio = getattr(_wx_alignment, "torchaudio", None)
        return torchaudio is not None and model_name in torchaudio.pipelines.__all__
    except Exception:
        return False


def _hf_weights_cached(repo_id: str) -> bool:
    """True when the HF cache already holds this repo's weights.

    Skips the prefetch (and its network calls) entirely on cache hits —
    e.g. the English model baked into the image — so startup stays fast
    and works offline.
    """
    cache_root = os.environ.get("HF_HUB_CACHE") or os.path.join(
        os.environ.get("HF_HOME") or os.path.expanduser("~/.cache/huggingface"), "hub"
    )
    snapshots = Path(cache_root) / f"models--{repo_id.replace('/', '--')}" / "snapshots"
    if not snapshots.is_dir():
        return False
    weight_names = ("pytorch_model.bin", "model.safetensors")
    weight_globs = ("pytorch_model-*.bin", "model-*.safetensors")
    for snap in snapshots.iterdir():
        if any((snap / name).exists() for name in weight_names):
            return True
        if any(snap.glob(pat) for pat in weight_globs):
            return True
    return False


def _prefetch_hf_model(repo_id: str) -> None:
    """Download a HF align model into the shared cache *before*
    load_align_model, so the download shows snapshot progress bars in
    the container logs (transformers' own download progress does not
    reliably render when stderr is not a TTY). Best-effort: any failure
    is logged and load_align_model still runs (and surfaces the real
    error if the model genuinely cannot be fetched)."""
    try:
        from huggingface_hub import snapshot_download

        snapshot_download(repo_id=repo_id, allow_patterns=_HF_MODEL_PATTERNS)
    except Exception as e:
        print(
            f"WhisperX align model pre-download failed for {repo_id}: {e} "
            "(continuing to load_align_model)",
            flush=True,
        )


def get_align_model(
    lang: str, req_model: Optional[str]
) -> Tuple[object, dict, str]:
    """Load (once per language/model) and cache a WhisperX align model."""
    model_name = resolve_model_name(lang, req_model)
    key = (lang, model_name)
    with _inference_lock:
        cached = _model_cache.get(key)
        if cached is not None:
            return cached
        display = model_name or upstream_default_model_name(lang) or f"whisperx:{lang}"
        print(
            f"Loading WhisperX align model lang={lang} model={display} "
            f"device={DEVICE} (downloading weights on first use if not cached)...",
            flush=True,
        )
        started = time.time()
        effective_model = model_name or upstream_default_model_name(lang)
        if (
            effective_model
            and not _is_torchaudio_model(effective_model)
            and not _hf_weights_cached(effective_model)
        ):
            _prefetch_hf_model(effective_model)
        try:
            model_a, metadata = whisperx.load_align_model(
                language_code=lang, device=DEVICE, model_name=model_name
            )
        except ValueError as e:
            # WhisperX raises ValueError when no default model exists for the
            # language, or the named HF/torchaudio model cannot be found.
            raise HTTPException(
                status_code=400,
                detail=(
                    f"{e} Set WHISPERX_ALIGN_MODEL_{lang.upper()} (or the "
                    f"request 'model' field) to a wav2vec2 CTC model for "
                    f"language '{lang}'."
                ),
            ) from e
        result = (model_a, metadata, display)
        _model_cache[key] = result
        print(
            f"Loaded WhisperX align model lang={lang} model={display} "
            f"device={DEVICE} in {time.time() - started:.1f}s",
            flush=True,
        )
        return result


def decode_to_16k_mono(audio_bytes: bytes) -> np.ndarray:
    """Decode WAV bytes to mono 16 kHz float32 in [-1, 1].

    Mirrors whisperx.load_audio's output scale, but in-memory via
    soundfile+soxr (same approach as services/aligner/server.py) instead
    of an ffmpeg subprocess.
    """
    with io.BytesIO(audio_bytes) as bio:
        data, sr = sf.read(bio, dtype="float32")
    if data.ndim > 1:
        data = np.mean(data, axis=1)
    if sr != 16000:
        data = soxr.resample(data, sr, 16000)
    return np.clip(data, -1.0, 1.0).astype(np.float32)


def build_segments(text: str, duration: float) -> List[dict]:
    """Transcript segments for whisperx.align().

    Normal case: one segment spanning the whole utterance — the purest
    forced alignment. Very long utterances are split on sentence
    boundaries with char-proportional time boundaries to bound the
    trellis size; whisperx.align() re-slices the waveform per segment.
    """
    stripped = text.strip()
    if duration <= MAX_SINGLE_SEGMENT_SECS or not stripped:
        return [{"text": stripped, "start": 0.0, "end": duration}]

    sentences = [s.strip() for s in re.split(r"(?<=[.!?])\s+", stripped) if s.strip()]
    if len(sentences) <= 1:
        return [{"text": stripped, "start": 0.0, "end": duration}]

    total_chars = sum(len(s) for s in sentences) or 1
    segments = []
    cursor = 0.0
    for i, sentence in enumerate(sentences):
        if i == len(sentences) - 1:
            end = duration
        else:
            end = cursor + duration * (len(sentence) / total_chars)
            end = min(max(end, cursor), duration)
        segments.append({"text": sentence, "start": cursor, "end": end})
        cursor = end
    return segments


class AlignRequest(BaseModel):
    audioWavBase64: str
    text: str
    lang: Optional[str] = "en"
    model: Optional[str] = None


class WordAlignment(BaseModel):
    text: str
    start: float
    end: float
    score: float


class AlignResponse(BaseModel):
    words: List[WordAlignment]
    model: str


@asynccontextmanager
async def lifespan(_app: FastAPI):
    threads = int(
        os.getenv("WHISPERX_THREADS") or os.getenv("OMP_NUM_THREADS") or "4"
    )
    try:
        torch.set_num_threads(max(1, threads))
    except Exception:
        pass
    preload = normalize_language_code(os.getenv("WHISPERX_PRELOAD_LANG", "en"))
    if os.getenv("WHISPERX_PRELOAD_LANG", "en").strip():
        # Fail fast (like the MMS service) if the baked default model is
        # missing/broken, rather than serving a permanently-unhealthy API.
        get_align_model(preload, None)
    yield


app = FastAPI(title="WhisperX Forced Aligner Service", lifespan=lifespan)


@app.get("/health")
def health():
    cached = sorted(
        f"{lang}:{display}"
        for (lang, _model_name), (_m, _meta, display) in _model_cache.items()
    )
    default_display = (
        resolve_model_name("en", None)
        or upstream_default_model_name("en")
        or DEFAULT_EN_ALIGN_MODEL
    )
    return {
        "ok": True,
        "model": default_display,
        "ui_enabled": ENABLE_UI,
        "device": DEVICE,
        "mode": "forced",
        "align_models_cached": cached,
    }


@app.post("/align", response_model=AlignResponse)
def align_endpoint(req: AlignRequest):
    try:
        raw_audio = base64.b64decode(req.audioWavBase64)
        waveform = decode_to_16k_mono(raw_audio)
    except Exception as e:
        raise HTTPException(status_code=400, detail=f"Invalid audio payload: {e}")

    text = (req.text or "").strip()
    if not text or len(waveform) == 0:
        display = resolve_model_name("en", req.model) or DEFAULT_EN_ALIGN_MODEL
        return AlignResponse(words=[], model=display)

    lang = normalize_language_code(req.lang)
    duration = len(waveform) / 16000.0
    model_a, metadata, display = get_align_model(lang, req.model)

    try:
        with _inference_lock:
            result = whisperx.align(
                build_segments(text, duration),
                model_a,
                metadata,
                waveform,
                DEVICE,
                return_char_alignments=False,
            )
    except HTTPException:
        raise
    except Exception as e:
        raise HTTPException(status_code=502, detail=f"WhisperX alignment failed: {e}")

    words: List[WordAlignment] = []
    for w in result.get("word_segments", []):
        start = w.get("start")
        end = w.get("end")
        if start is None or end is None:
            # Unalignable token (characters outside the model dictionary);
            # J2V interpolates these from neighbouring spans.
            continue
        try:
            start_f = float(start)
            end_f = float(end)
        except (TypeError, ValueError):
            continue
        if not (np.isfinite(start_f) and np.isfinite(end_f)) or start_f < 0:
            continue
        score = w.get("score", 0.0)
        try:
            score_f = float(score)
        except (TypeError, ValueError):
            score_f = 0.0
        words.append(
            WordAlignment(
                text=str(w.get("word", "")).strip(),
                start=round(start_f, 3),
                end=round(max(end_f, start_f), 3),
                score=round(min(max(score_f, 0.0), 1.0), 3),
            )
        )

    return AlignResponse(words=words, model=display)


# Register the UI route only when ENABLE_UI is active
if ENABLE_UI:
    @app.get("/", response_class=FileResponse)
    def serve_tester():
        if not STATIC_HTML_PATH.exists():
            raise HTTPException(status_code=404, detail="index.html not found")
        return FileResponse(STATIC_HTML_PATH)
