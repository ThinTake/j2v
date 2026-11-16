//! Minimal deterministic DSP primitives for procedural SFX.
//!
//! No external dependencies, no heap allocation in the inner loops beyond the
//! output buffers, and no randomness source other than [`Rng`] (seeded per
//! [`SfxSpec`](j2v_types::SfxSpec)). Same spec → same samples on the same
//! platform. (Cross-platform bit-identity is *not* guaranteed: `sin`/`cos`
//! come from the platform libm. Per-platform determinism is what the render
//! pipeline needs, since Skia/FFmpeg already vary across platforms.)

/// Deterministic xorshift64* RNG (seeded per sound).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Zero is a fixed point for xorshift; scramble it.
        let s = if seed == 0 { 0x9e3779b97f4a7c15 } else { seed };
        Self(s)
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545f4914f6cdd1d)
    }

    /// Uniform float in `[-1, 1]`.
    #[inline]
    pub fn sample(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / (u64::MAX as f64 / 2.0);
        self.next_u64() as f64 * SCALE - 1.0
    }

    /// Uniform float in `[lo, hi]`.
    #[inline]
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (self.next_u64() as f64 / u64::MAX as f64) * (hi - lo)
    }
}

/// RBJ cookbook biquad (transposed direct form II). Coefficients are cheap to
/// recompute, so sweeps update per sample without extra state.
#[derive(Clone, Copy)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn from_rbj(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }

    pub fn lowpass(freq: f64, q: f64, sr: f64) -> Self {
        let w0 = 2.0 * std::f64::consts::PI * (freq / sr).clamp(0.0001, 0.499);
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q.max(0.05));
        Self::from_rbj(
            (1.0 - cos) / 2.0,
            1.0 - cos,
            (1.0 - cos) / 2.0,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        )
    }

    /// Constant-0dB-peak-gain bandpass (good for sweeps).
    pub fn bandpass(freq: f64, q: f64, sr: f64) -> Self {
        let w0 = 2.0 * std::f64::consts::PI * (freq / sr).clamp(0.0001, 0.499);
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q.max(0.05));
        Self::from_rbj(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos, 1.0 - alpha)
    }

    pub fn highpass(freq: f64, q: f64, sr: f64) -> Self {
        let w0 = 2.0 * std::f64::consts::PI * (freq / sr).clamp(0.0001, 0.499);
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q.max(0.05));
        Self::from_rbj(
            (1.0 + cos) / 2.0,
            -(1.0 + cos),
            (1.0 + cos) / 2.0,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        )
    }

    #[inline]
    pub fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// One-pole lowpass (also used for DC blocking by subtraction).
pub struct OnePole {
    a: f64,
    z: f64,
}

impl OnePole {
    pub fn lowpass(cutoff: f64, sr: f64) -> Self {
        let x = (-2.0 * std::f64::consts::PI * cutoff / sr).exp();
        Self { a: x, z: 0.0 }
    }

    #[inline]
    pub fn tick(&mut self, x: f64) -> f64 {
        self.z = (1.0 - self.a) * x + self.a * self.z;
        self.z
    }
}

/// Exponential decay envelope value at time `t` with time constant `tau`.
#[inline]
pub fn exp_decay(t: f64, tau: f64) -> f64 {
    (-t / tau.max(1e-6)).exp()
}

/// Raised-cosine attack over `attack` seconds (0 before, 1 after).
#[inline]
pub fn attack_ramp(t: f64, attack: f64) -> f64 {
    if attack <= 0.0 {
        return 1.0;
    }
    if t >= attack {
        1.0
    } else if t <= 0.0 {
        0.0
    } else {
        0.5 - 0.5 * (std::f64::consts::PI * t / attack).cos()
    }
}

/// Finalize a mono buffer: DC-block (~20 Hz), short fades (no clicks),
/// peak-normalize to `target_peak`. Returns the peak before normalization.
pub fn finalize(mono: &mut [f32], sample_rate: u32, target_peak: f32) -> f32 {
    if mono.is_empty() {
        return 0.0;
    }
    // DC blocker: y[n] = x[n] - x[n-1] + 0.995 * y[n-1].
    let mut prev_in = 0.0f64;
    let mut prev_out = 0.0f64;
    for s in mono.iter_mut() {
        let x = *s as f64;
        let y = x - prev_in + 0.995 * prev_out;
        prev_in = x;
        prev_out = y;
        *s = y as f32;
    }
    // 1.5 ms fades.
    let fade = ((sample_rate as f64 * 0.0015).round() as usize).max(1).min(mono.len() / 2 + 1);
    for i in 0..fade.min(mono.len()) {
        let g = (i as f32 + 1.0) / (fade as f32 + 1.0);
        mono[i] *= g;
        let j = mono.len() - 1 - i;
        mono[j] *= g;
    }
    let peak = mono.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 1e-6 {
        let g = target_peak / peak;
        for s in mono.iter_mut() {
            *s *= g;
        }
    }
    peak
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_deterministic() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn biquad_lowpass_attenuates_highs() {
        let sr = 48000.0;
        let mut lp = Biquad::lowpass(500.0, 0.707, sr);
        // 8 kHz sine should be heavily attenuated.
        let mut acc = 0.0;
        for i in 0..4800 {
            let x = (2.0 * std::f64::consts::PI * 8000.0 * i as f64 / sr).sin();
            acc += lp.tick(x).abs();
        }
        assert!(acc / 4800.0 < 0.05, "{acc}");
    }

    #[test]
    fn finalize_normalizes_and_fades() {
        let mut buf = vec![0.0f32; 4800];
        for (i, s) in buf.iter_mut().enumerate() {
            *s = (i as f32 * 0.01).sin() * 2.0 + 0.5; // DC offset + hot peak
        }
        finalize(&mut buf, 48000, 0.5);
        let peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((peak - 0.5).abs() < 1e-4, "{peak}");
        assert!(buf[0].abs() < 0.05, "fade-in");
        assert!(buf[buf.len() - 1].abs() < 0.05, "fade-out");
    }
}
