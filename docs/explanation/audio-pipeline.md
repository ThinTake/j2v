# Audio Architecture: Strictly 48 kHz Master Bus, Rubato Resampling & Mix Bus

> [!NOTE]
> **Diátaxis Quadrant: Explanation**  
> This document details the signal processing pipeline, mathematical foundations, and architecture of the J2V audio engine (`j2v-audio`). For syntax and usage instructions for audio nodes and mix bus configuration, see the [Audio & TTS Reference](../reference/audio-and-tts.md) and [Media Nodes Reference](../reference/nodes/media.md).

---

## 1. The Master Audio Clock Invariant: Strictly 48,000 Hz `f32` Stereo

In digital video production, audio synchronization drift is one of the most persistent failure modes. When video engines accept audio tracks at varying sample rates (44.1 kHz, 22.05 kHz, 48 kHz, 96 kHz) and perform ad-hoc resampling inside the multiplexer, cumulative rounding errors cause audio to drift out of sync with video frames over long timelines.

To guarantee sample-accurate synchronization across all containers and codecs, J2V establishes a non-negotiable architectural invariant:

> **The J2V audio bus operates strictly at 48,000 Hz 32-bit floating-point (`f32`) stereo.**

```rust
// In crates/j2v-audio/src/mix.rs
pub const DEFAULT_SAMPLE_RATE: u32 = 48000;
```

### Why 48,000 Hz?
1. **Broadcast & Video Standard**: 48 kHz is the universal standard for digital video (ITU-R BS.775, ATSC, SMPTE, DVD/Blu-ray, and YouTube/Vimeo specifications).
2. **Exact Integer Frame Alignment**: At 48 kHz:
   - At 24 fps: exactly 2,000.0 audio samples per video frame.
   - At 30 fps: exactly 1,600.0 audio samples per video frame.
   - At 60 fps: exactly 800.0 audio samples per video frame.
   In contrast, a 44.1 kHz audio clock at 24 fps yields 1,837.5 samples per frame, requiring non-integer dithering and creating unavoidable cumulative phase drift.
3. **Zero Multiplexer Re-sampling**: Because the mixed bus is already at 48 kHz, FFmpeg encodes directly to AAC or Opus without secondary resampling, eliminating generational loss.

---

## 2. Audio Pipeline Flow

The J2V audio architecture processes sound across four distinct stages:

```mermaid
flowchart TD
    subgraph Sources["1. Heterogeneous Audio Sources"]
        WAV["PCM WAV (44.1 kHz, 16-bit mono)"]
        MP3["Compressed MP3 (32 kHz stereo)"]
        TTS["Synthesized TTS (24 kHz mono)"]
        VidAudio["Video Track Audio (AAC 48 kHz)"]
    end

    subgraph Decoding["2. Symphonia Bit-Transparent Decode"]
        Cache["AudioCache (Content-Addressed)"]
        Symphonia["Symphonia Multi-Codec Decoder"]
        RawPCM["AudioClip: Planar f32 at Native Rate"]
    end

    subgraph Resampling["3. Rubato FFT Sinc Resampler"]
        Rubato["Rubato FixedSync FFT Resampler"]
        Stereo48k["Stereo 48 kHz Normalized [-1.0, 1.0]"]
    end

    subgraph Mixing["4. 48kHz Summing & Bus Limiter"]
        Segments["Timeline AudioSegments (start, duration, volume, pan)"]
        Pan["Equal-Power Stereo Panner (cos² + sin² = 1)"]
        Bus["32-Bit Float Interleaved Accumulator Bus"]
        Limiter["Hard Limiter [-1.0, 1.0] Guard"]
    end

    subgraph Output["5. Video Muxing Pipeline"]
        WavOut["In-Memory / Temp 32-bit Float WAV"]
        FFmpeg["FFmpeg Pipe: -c:a aac -b:a 320k -ar 48000 -ac 2"]
    end

    Sources --> Cache
    Cache --> Symphonia
    Symphonia --> RawPCM
    RawPCM --> Rubato
    Rubato --> Stereo48k
    Stereo48k --> Segments
    Segments --> Pan
    Pan --> Bus
    Bus --> Limiter
    Limiter --> WavOut
    WavOut --> FFmpeg
```

---

## 3. Bit-Transparent Decode & Memory Cache (`AudioCache`)

Audio files are decoded using the [Symphonia](https://github.com/pdeljanov/Symphonia) pure-Rust audio decoding library. Symphonia provides zero-allocation, bit-transparent decoding across all major formats:
- Uncompressed: WAV (PCM 8/16/24/32-bit int, 32/64-bit float)
- Compressed: MP3, AAC, FLAC, OGG Vorbis, Opus

### The `AudioClip` Data Structure
Decoded audio is stored in planar 32-bit float format:

```rust
// In crates/j2v-audio/src/decode.rs
#[derive(Debug, Clone)]
pub struct AudioClip {
    pub sample_rate: u32,       // Native rate (e.g. 44100)
    pub channels: usize,        // 1 = mono, 2 = stereo
    pub duration: f64,          // Exact length in seconds
    pub frames: Vec<Vec<f32>>,  // Planar samples normalized to [-1.0, 1.0]
}
```

### Content-Addressed Caching
Audio decoding can be computationally expensive (especially for MP3 and FLAC). The `AudioCache` maintains two thread-safe internal tiers:
1. `native: Mutex<HashMap<String, AudioClip>>`: Stores raw decoded audio at native sample rate.
2. `resampled: Mutex<HashMap<String, AudioClip>>`: Stores normalized 48 kHz stereo clips keyed by `"{src}@48000"`.

If multiple scenes or nodes reference the same background track, it is **decoded once and resampled once** for the entire render lifetime.

---

## 4. Rubato FFT Sinc Resampling

When converting an asset from a native sample rate (e.g., a 24 kHz neural TTS voice or a 44.1 kHz music file) to the 48 kHz master clock, naive algorithms (like linear or cubic interpolation) cause severe acoustic distortion:
- **High-Frequency Aliasing**: Mirror frequencies fold back into the audible spectrum, creating metallic ringing.
- **High-Frequency Roll-Off**: Linear interpolation acts as a weak low-pass filter, dulling transient attacks and drum hits.

J2V integrates [Rubato](https://github.com/HEnquist/rubato), an asynchronous frequency-domain FFT sinc resampler:

```rust
// In crates/j2v-audio/src/decode.rs
let mut resampler = Fft::<f32>::new(
    clip.sample_rate as usize, // Input rate (e.g. 44100)
    target_rate as usize,      // Output rate (48000)
    1024,                      // Chunk size
    2,                         // Channels
    FixedSync::Both,
)?;
```

### Resampling Principles

1. **Band-Limited Sinc Interpolation**: Sinc interpolation in the frequency domain preserves the exact continuous analog waveform up to the Nyquist limit, eliminating aliasing artifacts.
2. **Channel Normalization**:
   - **Mono sources ($1\text{ ch}$)**: Duplicated identically to both left and right channels (`vec![frames[0].clone(), frames[0].clone()]`).
   - **Stereo sources ($2\text{ ch}$)**: Resampled independently with preserved stereo separation.
   - **Surround sources ($>2\text{ ch}$)**: The first two primary stereo channels ($L/R$) are extracted.
3. **Exact Duration Preservation**:
   Rubato guarantees that the duration in seconds is preserved with microsecond precision:
   $$\text{duration} = \frac{\text{resampled\_frames}}{\text{target\_rate}} \approx \frac{\text{native\_frames}}{\text{native\_rate}}$$

---

## 5. Equal-Power Panning & Summing Bus

When mixing multiple audio sources (background music, sound effects, voiceovers), J2V calculates gain and pan using physical acoustics principles.

### The Linear Panning Fallacy
In naive audio mixers, panning is calculated linearly:

$$\text{gain}_L = 1 - \frac{pan + 1}{2}, \quad \text{gain}_R = \frac{pan + 1}{2}$$

This creates a serious acoustic issue known as the **center dip**: when $pan = 0$, both channels receive $0.5$ amplitude. However, perceived acoustic power is proportional to the square of the amplitude ($P \propto A^2$). 

At the center:
$$P = (0.5)^2 + (0.5)^2 = 0.25 + 0.25 = 0.5 \quad (-3\text{ dB power drop})$$

Instruments or voices panned to the center sound noticeably quieter than when panned to the sides.

### J2V's Constant-Power Law
J2V implements the **Equal-Power Law** (matching the WebAudio `StereoPannerNode` standard):

$$\theta = (pan + 1.0) \cdot \frac{\pi}{4}$$

$$\text{gain}_L = \cos(\theta)$$

$$\text{gain}_R = \sin(\theta)$$

Because $\cos^2(\theta) + \sin^2(\theta) = 1.0$ for all $\theta$, **the total perceived acoustic loudness remains completely constant** regardless of where the sound is positioned across the stereo field.

```rust
// In crates/j2v-audio/src/mix.rs
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    let angle = (p + 1.0) * std::f32::consts::FRAC_PI_4;
    (angle.cos(), angle.sin())
}
```

```mermaid
xychart-beta
    title "Equal-Power Panning Law: Constant Acoustic Energy"
    x-axis ["Left (-1.0)", "-0.5", "Center (0.0)", "+0.5", "Right (+1.0)"]
    y-axis "Power / Gain²" 0.0 --> 1.2
    line [1.0, 1.0, 1.0, 1.0, 1.0]
```

### 32-Bit Float Accumulation & Headroom

All tracks sum directly into an interleaved 32-bit floating-point buffer:

```rust
let out_frames = (total_duration * sample_rate as f64).ceil().max(1.0) as usize;
let mut bus = vec![0.0f32; out_frames * 2]; // Interleaved L, R, L, R...
```

- **Headroom**: Unlike 16-bit integer mixing (which clips and produces harsh digital distortion as soon as signals exceed $0\text{ dBFS}$), 32-bit float accumulation provides over $1,500\text{ dB}$ of dynamic range. Multiple loud audio layers can sum without clipping during accumulation.
- **Playback Rate Resampling**: If an `<audio>` node specifies `playbackRate: 1.25`, the mixer applies linear interpolation on fractional sample indices directly during accumulation.
- **Safety Hard Limiter**: Before the mixdown buffer is passed to the WAV encoder, a final clamp guards against numerical DAC wrap-around:
  ```rust
  for s in bus.iter_mut() {
      *s = s.clamp(-1.0, 1.0);
  }
  ```

---

## 6. Video Muxing Pipeline & Encoded Output

Once the master bus is rendered, it is handed directly to FFmpeg.

### 1. Temporary 32-Bit Float WAV File
The stereo bus writes to an uncompressed 32-bit float WAV file in the OS temporary directory (`j2v_mix_<pid>_<timestamp>.wav`):
- Bits per sample: 32
- Sample format: IEEE Float
- Channels: 2
- Sample rate: 48,000 Hz

### 2. FFmpeg Command Mapping
FFmpeg receives the video frame stream over `stdin` (input `0:v`) and the audio mix via the temporary WAV file (input `1:a`):

```bash
ffmpeg -f rawvideo -pix_fmt yuv420p -s 1920x1080 -r 60 -i - \
       -i /tmp/j2v_mix_14022_172983.wav \
       -map 0:v -map 1:a \
       -c:v libx264 -preset veryfast -crf 18 \
       -c:a aac -b:a 320k -ar 48000 -ac 2 \
       output.mp4
```

- `-c:a aac -b:a 320k`: High-fidelity AAC compression at maximum broadcast bitrate.
- `-ar 48000`: Matches the bus sample rate exactly; FFmpeg performs zero audio resampling.
- For transparent WebM video (`--alpha`), the audio is encoded to Opus (`-c:a libopus -b:a 192k`).
- The temporary WAV file is unlinked immediately upon process exit.

---

## 7. Summary: Audio Pipeline Guarantees

| Feature | Standard Web/Remotion Stack | J2V Audio Pipeline |
| :--- | :--- | :--- |
| **Master Clock** | Uncontrolled (browser system audio rate) | **Strictly 48,000 Hz `f32` stereo** |
| **Resampling Quality** | Browser WebAudio linear interpolation | **Rubato frequency-domain FFT sinc** |
| **Panning Law** | Variable / Linear 3dB dip | **Equal-Power ($\cos^2 + \sin^2 = 1$)** |
| **Accumulation Headroom**| 16-bit PCM integer | **32-bit IEEE float** |
| **Sync Determinism** | Susceptible to RAF timer drift | **Sample-accurate frame synchronization** |
