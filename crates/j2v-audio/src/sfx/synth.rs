//! Deterministic procedural synthesis for the full SFX catalog.
//!
//! Every recipe generates mono PCM directly at the target sample rate (no
//! resampling step), then runs [`finalize`](super::dsp::finalize): DC-block,
//! 1.5 ms fades, peak-normalize to −6 dBFS (0.5). `volume` scales from there.
//!
//! `pitch` multiplies oscillator frequencies and filter centers (never
//! durations). All randomness comes from a [`Rng`](super::dsp::Rng) seeded by
//! `spec.seed`, so the same [`SfxSpec`] renders identical samples on the same
//! platform across runs.

use j2v_types::{SfxError, SfxSpec};

use super::dsp::{attack_ramp, exp_decay, finalize, Biquad, OnePole, Rng};
use crate::decode::AudioClip;

/// Synthesize `spec` at `sample_rate` Hz. `Ok` for every catalog name.
pub fn synthesize(spec: &SfxSpec, sample_rate: u32) -> Result<AudioClip, SfxError> {
    let sr = sample_rate.max(8000) as f64;
    let mut rng = Rng::new(spec.seed as u64 ^ 0x9e3779b97f4a7c15);
    let pitch = spec.pitch.clamp(0.25, 4.0) as f64;

    let mut mono: Vec<f32> = match spec.name.as_str() {
        "click" => voice_click(&mut rng, sr, pitch),
        "pop" => voice_pop(&mut rng, sr, pitch),
        "tick" => voice_tick(&mut rng, sr, pitch),
        "typing" => voice_typing(&mut rng, sr, spec),
        "whoosh" => voice_whoosh(&mut rng, sr, pitch, spec.default_len() as f64),
        "chime" => voice_chime(&mut rng, sr, pitch, 880.0, 0.0, spec.default_len() as f64),
        "success" => voice_success(&mut rng, sr, pitch),
        "error" => voice_error(&mut rng, sr, pitch),
        "thud" => voice_thud(&mut rng, sr, pitch),
        "shutter" => voice_shutter(&mut rng, sr, pitch),
        "swoosh" => voice_swoosh(&mut rng, sr, pitch, spec.default_len() as f64),
        "ding" => voice_ding(&mut rng, sr, pitch, spec.default_len() as f64),
        "riser" => voice_riser(&mut rng, sr, pitch, spec.default_len() as f64),
        "notification" => voice_notification(&mut rng, sr, pitch),
        "keypress" => voice_keypress(&mut rng, sr, pitch),
        "soft_pop" => voice_soft_pop(&mut rng, sr, pitch),
        "soft_click" => voice_soft_click(&mut rng, sr, pitch),
        "pen_scratch" => voice_pen_scratch(&mut rng, sr, pitch, spec.default_len() as f64),
        "subtle_whoosh" => voice_subtle_whoosh(&mut rng, sr, pitch, spec.default_len() as f64),
        other => {
            return Err(SfxError::UnknownName {
                name: other.to_string(),
                suggestion: String::new(),
            });
        }
    };

    finalize(&mut mono, sample_rate, 0.5);
    let n = mono.len();
    let duration = n as f64 / sample_rate as f64;
    Ok(AudioClip {
        sample_rate,
        channels: 2,
        duration,
        frames: vec![mono.clone(), mono],
    })
}

fn secs(sr: f64, len: f64) -> usize {
    (len * sr).round().max(1.0) as usize
}

// ---------------------------------------------------------------------------
// One-shot voices (each returns mono f32, pre-finalize)
// ---------------------------------------------------------------------------

/// Crisp button click: HP noise snap + 2.5 kHz resonator + 120 Hz thump.
fn voice_click(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let n = secs(sr, 0.06);
    let mut bp = Biquad::bandpass(2500.0 * pitch, 1.4, sr);
    let mut hp = Biquad::highpass(3000.0 * pitch, 0.707, sr);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        let snap = hp.tick(rng.sample()) * exp_decay(t, 0.0012) * 0.9;
        let body = (2.0 * std::f64::consts::PI * 2500.0 * pitch * t).sin()
            * exp_decay(t, 0.006);
        let thump = (2.0 * std::f64::consts::PI * 120.0 * pitch * t).sin()
            * exp_decay(t, 0.015)
            * 0.7;
        out[i] = (bp.tick(body) * 0.8 + snap * 0.5 + thump) as f32;
    }
    out
}

/// Soft bubble pop: 900→180 Hz sine glide + tiny click transient.
fn voice_pop(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let n = secs(sr, 0.10);
    let mut out = vec![0.0f32; n];
    let mut phase = 0.0;
    for i in 0..n {
        let t = i as f64 / sr;
        let k = (t / 0.06).min(1.0);
        // Exponential glide from 900 to 180 Hz.
        let f = 900.0f64 * pitch * (180.0f64 / 900.0f64).powf(k);
        phase += 2.0 * std::f64::consts::PI * f / sr;
        let tone = phase.sin() * exp_decay(t, 0.03);
        let click = if t < 0.002 { rng.sample() * 0.3 * exp_decay(t, 0.0006) } else { 0.0 };
        out[i] = (tone + click) as f32;
    }
    out
}

/// Tiny tick: 1 ms HP noise burst + 8 ms resonance at 4 kHz.
fn voice_tick(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let n = secs(sr, 0.025);
    let mut hp = Biquad::highpass(3500.0 * pitch, 0.707, sr);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        let burst = hp.tick(rng.sample()) * exp_decay(t, 0.0012) * 0.8;
        let ring = (2.0 * std::f64::consts::PI * 4000.0 * pitch * t).sin()
            * exp_decay(t, 0.005);
        out[i] = (burst + ring * 0.6) as f32;
    }
    out
}

/// Single key grain used by `typing` (shorter/brighter than `tick`).
fn grain(rng: &mut Rng, bp: &mut Biquad, hp: &mut Biquad, _sr: f64, pitch: f64, t: f64) -> f64 {
    let burst = hp.tick(rng.sample()) * exp_decay(t, 0.0009) * 0.7;
    let ring = (2.0 * std::f64::consts::PI * 3600.0 * pitch * t).sin()
        * exp_decay(t, 0.0035);
    burst + bp.tick(ring) * 0.6
}

fn stamp_grain(
    out: &mut [f32],
    rng: &mut Rng,
    bp: &mut Biquad,
    hp: &mut Biquad,
    sr: f64,
    pitch: f64,
    start_time: f64,
) {
    let grain_len = secs(sr, 0.012);
    let start = (start_time * sr).round() as usize;
    for k in 0..grain_len {
        let idx = start + k;
        if idx >= out.len() {
            break;
        }
        let t = k as f64 / sr;
        out[idx] += grain(rng, bp, hp, sr, pitch, t) as f32 * 0.9;
    }
}

/// Humanized key-tick pattern. Scheduled mode (`tick_times`) places grains
/// exactly on the reveal times; otherwise a `cps` metronome with
/// deterministic jitter is used.
fn voice_typing(rng: &mut Rng, sr: f64, spec: &SfxSpec) -> Vec<f32> {
    let pitch = spec.pitch.clamp(0.25, 4.0) as f64;
    let len = spec.default_len().clamp(0.05, 5.0) as f64;
    let n = secs(sr, len);
    let mut out = vec![0.0f32; n];
    let mut bp = Biquad::bandpass(3600.0 * pitch, 1.6, sr);
    let mut hp = Biquad::highpass(3000.0 * pitch, 0.707, sr);
    if let Some(times) = spec.tick_times.as_deref() {
        for t in times {
            stamp_grain(&mut out, rng, &mut bp, &mut hp, sr, pitch, *t as f64);
        }
        return out;
    }
    let cps = spec.cps.unwrap_or(SfxSpec::DEFAULT_CPS).clamp(1.0, 60.0) as f64;
    let jitter = 0.2 * spec.humanize.clamp(0.0, 1.0) as f64;
    let mut next = 0.0;
    while next < len {
        stamp_grain(&mut out, rng, &mut bp, &mut hp, sr, pitch, next);
        // Deterministic ±jitter on the next interval.
        let j = 1.0 + rng.range(-jitter, jitter);
        next += (1.0 / cps) * j;
    }
    out
}

/// Airy sweep: noise through a bandpass gliding 400→3000→800 Hz.
fn voice_whoosh(rng: &mut Rng, sr: f64, pitch: f64, len: f64) -> Vec<f32> {
    let len = len.clamp(0.05, 5.0);
    let n = secs(sr, len);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        let u = t / len;
        // Rise for the first 40%, fall after.
        let center = if u < 0.4 {
            400.0 + (3000.0 - 400.0) * (u / 0.4)
        } else {
            3000.0 + (800.0 - 3000.0) * ((u - 0.4) / 0.6)
        };
        let mut bp = Biquad::bandpass(center * pitch, 1.1, sr);
        let env = attack_ramp(t, len * 0.3) * exp_decay((t - len * 0.3).max(0.0), len * 0.28);
        out[i] = (bp.tick(rng.sample()) * env * 1.6) as f32;
    }
    out
}

/// Bell voice starting at `delay`: inharmonic partials + strike transient.
fn voice_chime(rng: &mut Rng, sr: f64, pitch: f64, base: f64, delay: f64, len: f64) -> Vec<f32> {
    let len = len.clamp(0.1, 5.0);
    let n = secs(sr, len);
    let mut out = vec![0.0f32; n];
    const PARTIALS: [(f64, f64, f64); 4] = [
        (1.0, 1.0, 1.0),
        (2.01, 0.5, 0.6),
        (3.03, 0.3, 0.4),
        (4.07, 0.18, 0.25),
    ];
    let start = (delay * sr).round() as usize;
    for i in start..n {
        let t = (i - start) as f64 / sr;
        let mut v = 0.0;
        for (ratio, gain, dec) in PARTIALS {
            v += (2.0 * std::f64::consts::PI * base * pitch * ratio * t).sin()
                * gain
                * exp_decay(t, 0.45 * dec + 0.1);
        }
        if t < 0.004 {
            v += rng.sample() * 0.25 * exp_decay(t, 0.001);
        }
        out[i] += v as f32 * 0.5;
    }
    out
}

/// Two-note positive motif (E5 → G#5 major third, 80 ms apart).
fn voice_success(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let len = 0.65;
    let n = secs(sr, len);
    let mut out = vec![0.0f32; n];
    let a = voice_chime(rng, sr, pitch, 659.25, 0.0, len);
    let b = voice_chime(rng, sr, pitch, 830.61, 0.08, len);
    for i in 0..n {
        out[i] = a[i] + b[i];
    }
    out
}

/// Low error buzz: 110 Hz + 3rd harmonic + lowpassed noise.
fn voice_error(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let n = secs(sr, 0.22);
    let mut lp = OnePole::lowpass(800.0 * pitch, sr);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        let fund = (2.0 * std::f64::consts::PI * 110.0 * pitch * t).sin();
        let third = (2.0 * std::f64::consts::PI * 330.0 * pitch * t).sin() * 0.4;
        let noise = lp.tick(rng.sample()) * 0.5;
        out[i] = ((fund + third + noise) * exp_decay(t, 0.07)) as f32 * 0.6;
    }
    out
}

/// Low impact: 70→40 Hz sine drop + lowpassed noise transient.
fn voice_thud(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let n = secs(sr, 0.16);
    let mut lp = OnePole::lowpass(300.0 * pitch, sr);
    let mut out = vec![0.0f32; n];
    let mut phase = 0.0;
    for i in 0..n {
        let t = i as f64 / sr;
        let k = (t / 0.15).min(1.0);
        let f = (70.0 - 30.0 * k) * pitch;
        phase += 2.0 * std::f64::consts::PI * f / sr;
        let tone = phase.sin() * exp_decay(t, 0.05);
        let hit = if t < 0.02 { lp.tick(rng.sample()) * exp_decay(t, 0.008) * 0.8 } else { 0.0 };
        out[i] = (tone + hit) as f32;
    }
    out
}

/// Shutter: bright click now, softer click 60 ms later.
fn voice_shutter(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let n = secs(sr, 0.15);
    let mut out = vec![0.0f32; n];
    let first = voice_click(rng, sr, pitch * 1.2);
    let second = voice_click(rng, sr, pitch * 0.9);
    for (i, s) in first.iter().enumerate().take(n) {
        out[i] += *s;
    }
    let off = (0.06 * sr).round() as usize;
    for (i, s) in second.iter().enumerate() {
        if off + i < n {
            out[off + i] += *s * 0.7;
        }
    }
    out
}

/// Faster, brighter `whoosh`: sweep 800→5000→1500 Hz over ~0.28 s.
fn voice_swoosh(rng: &mut Rng, sr: f64, pitch: f64, len: f64) -> Vec<f32> {
    let len = len.clamp(0.05, 5.0);
    let n = secs(sr, len);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        let u = t / len;
        // Quicker rise (30%), brighter peak, snappier fall.
        let center = if u < 0.3 {
            800.0 + (5000.0 - 800.0) * (u / 0.3)
        } else {
            5000.0 + (1500.0 - 5000.0) * ((u - 0.3) / 0.7)
        };
        let mut bp = Biquad::bandpass(center * pitch, 1.4, sr);
        let env = attack_ramp(t, len * 0.25) * exp_decay((t - len * 0.25).max(0.0), len * 0.22);
        out[i] = (bp.tick(rng.sample()) * env * 1.6) as f32;
    }
    out
}

/// Short notification ding: fundamental + octave, 0.5 s decay.
fn voice_ding(rng: &mut Rng, sr: f64, pitch: f64, len: f64) -> Vec<f32> {
    let len = len.clamp(0.1, 5.0);
    let n = secs(sr, len);
    let mut out = vec![0.0f32; n];
    const BASE: f64 = 1046.5; // C6
    for i in 0..n {
        let t = i as f64 / sr;
        let fund = (2.0 * std::f64::consts::PI * BASE * pitch * t).sin() * exp_decay(t, 0.35);
        let oct = (2.0 * std::f64::consts::PI * BASE * 2.0 * pitch * t).sin() * 0.5 * exp_decay(t, 0.22);
        let fifth = (2.0 * std::f64::consts::PI * BASE * 3.0 * pitch * t).sin() * 0.18 * exp_decay(t, 0.12);
        let strike = if t < 0.004 { rng.sample() * 0.22 * exp_decay(t, 0.001) } else { 0.0 };
        out[i] = ((fund + oct + fifth) * 0.5 + strike) as f32;
    }
    out
}

/// Rising tension sweep: sine glide 200→2000 Hz + bandpassed noise, rising amplitude.
fn voice_riser(rng: &mut Rng, sr: f64, pitch: f64, len: f64) -> Vec<f32> {
    let len = len.clamp(0.2, 5.0);
    let n = secs(sr, len);
    let mut out = vec![0.0f32; n];
    let mut phase = 0.0;
    for i in 0..n {
        let t = i as f64 / sr;
        let u = (t / len).clamp(0.0, 1.0);
        // Exponential glide 200 → 2000 Hz.
        let f = 200.0f64 * pitch * (10.0f64).powf(u);
        phase += 2.0 * std::f64::consts::PI * f / sr;
        let mut bp = Biquad::bandpass((400.0 + 2600.0 * u) * pitch, 1.0, sr);
        // Rising amplitude: swell into the end, slight ease at the very top.
        let env = u.powf(1.6) * attack_ramp(t, 0.02);
        let tone = phase.sin() * 0.6;
        let noise = bp.tick(rng.sample()) * 0.7;
        out[i] = ((tone + noise) * env) as f32;
    }
    out
}

/// Bell + high sparkle: `ding` body plus a delayed 4x shimmer partial.
fn voice_notification(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let len = 0.80;
    let n = secs(sr, len);
    let mut out = vec![0.0f32; n];
    let body = voice_ding(rng, sr, pitch, len);
    for (i, s) in body.iter().enumerate().take(n) {
        out[i] += *s;
    }
    // Sparkle: high sine at 4x base, delayed 90 ms, fast decay.
    const BASE: f64 = 1046.5;
    let off = (0.09 * sr).round() as usize;
    for i in off..n {
        let t = (i - off) as f64 / sr;
        let sparkle = (2.0 * std::f64::consts::PI * BASE * 4.0 * pitch * t).sin()
            * exp_decay(t, 0.10)
            * 0.30;
        out[i] += sparkle as f32;
    }
    out
}

/// Single mechanical keypress: HP burst + 2.2 kHz body, 30 ms.
fn voice_keypress(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let n = secs(sr, 0.03);
    let mut hp = Biquad::highpass(2200.0 * pitch, 0.8, sr);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        let burst = hp.tick(rng.sample()) * exp_decay(t, 0.0015) * 0.85;
        let body = (2.0 * std::f64::consts::PI * 2200.0 * pitch * t).sin()
            * exp_decay(t, 0.006);
        let bottom = (2.0 * std::f64::consts::PI * 180.0 * pitch * t).sin()
            * exp_decay(t, 0.010)
            * 0.4;
        out[i] = (burst + body * 0.7 + bottom) as f32;
    }
    out
}

/// Soft auto-foley entrance pop: gentle 550→280 Hz sine glide, 80 ms.
/// Quieter attack than `pop` so staggered cards stay delicate.
fn voice_soft_pop(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let n = secs(sr, 0.08);
    let mut out = vec![0.0f32; n];
    let mut phase = 0.0;
    for i in 0..n {
        let t = i as f64 / sr;
        let k = (t / 0.06).min(1.0);
        let f = 550.0f64 * pitch * (280.0f64 / 550.0f64).powf(k);
        phase += 2.0 * std::f64::consts::PI * f / sr;
        let tone = phase.sin() * exp_decay(t, 0.025);
        let click = if t < 0.002 { rng.sample() * 0.12 * exp_decay(t, 0.0006) } else { 0.0 };
        out[i] = (tone * 0.8 + click) as f32;
    }
    out
}

/// Soft auto-foley click: short highpassed snap + 3 kHz body, 40 ms.
fn voice_soft_click(rng: &mut Rng, sr: f64, pitch: f64) -> Vec<f32> {
    let n = secs(sr, 0.04);
    let mut hp = Biquad::highpass(3200.0 * pitch, 0.707, sr);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        let snap = hp.tick(rng.sample()) * exp_decay(t, 0.001) * 0.6;
        let body = (2.0 * std::f64::consts::PI * 3000.0 * pitch * t).sin()
            * exp_decay(t, 0.005)
            * 0.6;
        out[i] = (snap + body) as f32;
    }
    out
}

/// Pencil dragging on paper: broadband friction with midrange body
/// (stick-slip judder) under airy top hiss, loudness fluttering
/// irregularly but never dropping out. Deliberately resonance-free —
/// no bandpass pings. Two passes: the first shapes deterministic
/// modulators (peak-normalized so the texture is stable across sample
/// rates), the second applies them to the friction bed.
fn voice_pen_scratch(rng: &mut Rng, sr: f64, pitch: f64, len: f64) -> Vec<f32> {
    let len = len.clamp(0.05, 0.5);
    let n = secs(sr, len);
    let mut flutter = vec![0.0f64; n];
    let mut wander = vec![0.0f64; n];
    let mut lp_fast = OnePole::lowpass(120.0, sr);
    let mut lp_slow = OnePole::lowpass(4.0, sr);
    for i in 0..n {
        let nz = rng.sample();
        flutter[i] = lp_fast.tick(nz);
        wander[i] = lp_slow.tick(nz);
    }
    let peak = |v: &[f64]| v.iter().fold(0.0f64, |m, x| m.max(x.abs())).max(1e-9);
    let fp = peak(&flutter);
    let wp = peak(&wander);
    // Body + air (gentle slopes, no resonant Q anywhere).
    let mut hp = Biquad::highpass(2000.0 * pitch, 0.6, sr);
    let mut lp = Biquad::lowpass(700.0 * pitch, 0.6, sr);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        // Signed raggedness: drag never drops out, just breathes.
        let ragged = 0.68 + 0.32 * (flutter[i] / fp);
        let pressure = 0.72 + 0.28 * (wander[i].abs() / wp);
        let env = attack_ramp(t, len * 0.25)
            * (0.5 + 0.5 * exp_decay((t - len * 0.25).max(0.0), len * 0.45));
        let nz = rng.sample();
        let friction = hp.tick(nz) * ragged + lp.tick(nz) * 0.30;
        out[i] = (friction * pressure * env) as f32;
    }
    out
}

/// Gentle auto-foley whoosh: noise through a slow 500→2200→900 Hz sweep.
fn voice_subtle_whoosh(rng: &mut Rng, sr: f64, pitch: f64, len: f64) -> Vec<f32> {
    let len = len.clamp(0.1, 1.0);
    let n = secs(sr, len);
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        let u = t / len;
        let center = if u < 0.4 {
            500.0 + (2200.0 - 500.0) * (u / 0.4)
        } else {
            2200.0 + (900.0 - 2200.0) * ((u - 0.4) / 0.6)
        };
        let mut bp = Biquad::bandpass(center * pitch, 1.1, sr);
        let env = attack_ramp(t, len * 0.3) * exp_decay((t - len * 0.3).max(0.0), len * 0.3);
        out[i] = (bp.tick(rng.sample()) * env * 1.1) as f32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn spec(name: &str) -> SfxSpec {
        let mut attrs = HashMap::new();
        attrs.insert("sfx".to_string(), serde_json::json!(name));
        SfxSpec::parse_attrs(&attrs).unwrap().unwrap()
    }

    #[test]
    fn pen_scratch_is_broadband_drag_not_pings_or_fizz() {
        // Pencil dragging on paper: continuous broadband friction with
        // midrange stick-slip body under airy top hiss — no resonant
        // bandpass pings, no top-only fizz. Guards the texture against
        // regressions to either failure mode.
        use super::super::dsp::Biquad;
        let clip = synthesize(&spec("pen_scratch"), 48000).unwrap();
        let ch = &clip.frames[0];
        let peak = ch.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let rms = (ch.iter().map(|v| v * v).sum::<f32>() / ch.len() as f32).sqrt();
        let crest = peak / rms;
        assert!(
            (2.8..=4.5).contains(&crest),
            "pen_scratch crest {crest:.2}, expected continuous drag (~3.7)"
        );
        let mut hp = Biquad::highpass(4000.0, 0.7, 48000.0);
        let mut lp = Biquad::lowpass(800.0, 0.7, 48000.0);
        let (mut e_hp, mut e_lp) = (0.0f64, 0.0f64);
        for v in ch.iter() {
            let h = hp.tick(*v as f64);
            let l = lp.tick(*v as f64);
            e_hp += h * h;
            e_lp += l * l;
        }
        let ratio = e_hp / e_lp.max(1e-12);
        assert!(
            ratio > 40.0,
            "pen_scratch hf/lf {ratio:.1}, expected airy top over body"
        );
        // Deterministic: same seed → identical friction.
        let a = synthesize(&spec("pen_scratch"), 48000).unwrap();
        let b = synthesize(&spec("pen_scratch"), 48000).unwrap();
        assert_eq!(a.frames, b.frames);
    }

    #[test]
    fn every_catalog_entry_synthesizes() {
        for info in j2v_types::SFX_CATALOG {
            let s = spec(info.name);
            let clip = synthesize(&s, 48000).unwrap();
            assert_eq!(clip.channels, 2);
            assert_eq!(clip.frames.len(), 2);
            assert!(!clip.is_empty());
            assert!(clip.frames[0].iter().any(|v| v.abs() > 0.05), "{}", info.name);
            assert!(clip.frames[0].iter().all(|v| v.is_finite()), "{}", info.name);
        }
    }

    #[test]
    fn deterministic_same_spec() {
        let s = spec("whoosh");
        let a = synthesize(&s, 48000).unwrap();
        let b = synthesize(&s, 48000).unwrap();
        assert_eq!(a.frames, b.frames);
    }

    #[test]
    fn first_last_samples_near_zero_and_peak_normalized() {
        for name in ["click", "pop", "chime", "thud", "swoosh", "ding", "riser", "notification", "keypress",
                     "soft_pop", "soft_click", "pen_scratch", "subtle_whoosh"] {
            let clip = synthesize(&spec(name), 48000).unwrap();
            let ch = &clip.frames[0];
            assert!(ch[0].abs() < 0.05, "{name} fade-in");
            assert!(ch[ch.len() - 1].abs() < 0.05, "{name} fade-out");
            let peak = ch.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((peak - 0.5).abs() < 0.02, "{name} peak {peak}");
        }
    }

    #[test]
    fn one_shot_lengths_match_spec() {
        let clip = synthesize(&spec("click"), 48000).unwrap();
        assert!((clip.duration - 0.06).abs() < 2.0 / 48000.0, "{}", clip.duration);
        let clip = synthesize(&spec("thud"), 48000).unwrap();
        assert!((clip.duration - 0.16).abs() < 2.0 / 48000.0, "{}", clip.duration);
    }

    #[test]
    fn pitch_shifts_frequency_not_duration() {
        let mut hi_attrs = HashMap::new();
        hi_attrs.insert("sfx".to_string(), serde_json::json!("chime"));
        hi_attrs.insert("pitch".to_string(), serde_json::json!(2.0));
        let hi = SfxSpec::parse_attrs(&hi_attrs).unwrap().unwrap();
        let lo = spec("chime");
        let a = synthesize(&hi, 48000).unwrap();
        let b = synthesize(&lo, 48000).unwrap();
        assert_eq!(a.num_frames(), b.num_frames());
        assert_ne!(a.frames, b.frames);
    }

    #[test]
    fn scheduled_typing_places_grains_at_tick_times() {
        let mut s = spec("typing");
        s.tick_times = Some(vec![0.1, 0.3, 0.5]);
        let clip = synthesize(&s, 48000).unwrap();
        // Clip covers last tick + 0.1s tail.
        assert!((clip.duration - 0.6).abs() < 2.0 / 48000.0, "{}", clip.duration);
        let energy = |t: f64| {
            let i = (t * 48000.0).round() as usize;
            let ch = &clip.frames[0];
            ch[i..(i + 480).min(ch.len())].iter().fold(0.0f32, |m, v| m.max(v.abs()))
        };
        for t in [0.1, 0.3, 0.5] {
            assert!(energy(t) > 0.05, "tick at {t}");
        }
        // Gap between ticks is near-silence.
        assert!(energy(0.2) < 0.02, "gap");
    }
}
