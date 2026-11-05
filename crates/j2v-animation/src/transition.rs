//! Scene-cut math: eased progress, deterministic procedural layouts for
//! mask-based transitions (blinds, brush, drops, streaks, glitch, pixelate)
//! and page-curl geometry. Everything here is pure data (no Skia) so it is
//! unit-testable; `j2v-render/src/transition_blend.rs` consumes it.
use crate::easing::Easing;

/// Deterministic 0..1 hash from (seed, index, salt). xorshift64* over a
/// splitmix-seeded state — stable across platforms and runs.
pub fn hash01(seed: u64, index: u64, salt: u64) -> f32 {
    let mut z = seed
        .wrapping_add(index.wrapping_mul(0x9E3779B97F4A7C15))
        .wrapping_add(salt.wrapping_mul(0xBF58476D1CE4E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^= z >> 31;
    ((z >> 11) as f64 / ((1u64 << 53) as f64)) as f32
}

/// Eased cut progress 0..1 for an easing name. Unknown names fall back to
/// the preset default passed in.
pub fn eased_progress(easing_name: &str, preset_default: &str, p: f32) -> f32 {
    let name = if easing_name.trim().is_empty() {
        preset_default
    } else {
        easing_name
    };
    Easing::parse(name).evaluate(p)
}

// ---------------------------------------------------------------------------
// Blinds
// ---------------------------------------------------------------------------

/// Per-slat reveal 0..1 for slat `i` of `n` with stagger overlap.
/// Each slat animates over a window of the global progress; `stagger`
/// controls how much consecutive slats overlap (1 = sequential, n = synced).
pub fn blind_slat_open(p: f32, i: u32, n: u32, stagger: f32) -> f32 {
    if n == 0 {
        return 1.0;
    }
    let n = n as f32;
    let stagger = stagger.clamp(1.0, n);
    // Window width per slat so that slat 0 starts at 0 and slat n-1 ends at 1.
    let window = 1.0 / (1.0 + (n - 1.0) / stagger);
    let start = i as f32 * (window / stagger);
    ((p - start) / window).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Diagonal wipe
// ---------------------------------------------------------------------------

/// Signed coverage of a diagonal wipe: returns the distance (in units of the
/// frame diagonal) of the wipe frontier at progress `p`, travelling along
/// `angle_deg`. The renderer builds a gradient mask around this line with
/// `feather` half-width.
pub fn diagonal_frontier(p: f32, angle_deg: f32) -> (f32, f32, f32) {
    let rad = angle_deg.to_radians();
    let (dx, dy) = (rad.cos(), rad.sin());
    // Frontier travels from -0.5 beyond one corner to +0.5 beyond the other
    // so feather never clips at the ends.
    let d = -0.75 + 1.5 * p.clamp(0.0, 1.0);
    (dx, dy, d)
}

// ---------------------------------------------------------------------------
// Brush strokes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct BrushStroke {
    /// Vertical center of the stroke (0..1 of frame height).
    pub y: f32,
    /// Stroke thickness (0..1 of frame height).
    pub thickness: f32,
    /// Horizontal head position of the stroke at progress p (0..1.3).
    pub head: f32,
    /// Bristle waviness seed index.
    pub seed_index: u64,
}

/// Horizontal brush strokes sweeping left -> right, staggered top to bottom.
/// `strokes` = number of bands; each band's head leads/trails so coverage is
/// monotonic in p.
pub fn brush_strokes(p: f32, strokes: u32, seed: u64) -> Vec<BrushStroke> {
    let n = strokes.max(1);
    let stagger = 0.35 / n as f32;
    (0..n)
        .map(|i| {
            let fi = i as f32 / n as f32;
            let local = ((p - fi * stagger) / (1.0 - stagger)).clamp(0.0, 1.0);
            // Ease per-stroke slightly for a hand-painted feel.
            let eased = local * local * (3.0 - 2.0 * local);
            BrushStroke {
                y: (i as f32 + 0.5) / n as f32,
                thickness: 1.15 / n as f32,
                head: -0.15 + 1.45 * eased,
                seed_index: seed.wrapping_add(i as u64),
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Liquid drops
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Drop {
    pub x: f32,
    pub y: f32,
    /// Current radius (0..~1.2, frame-height units).
    pub r: f32,
    pub alpha: f32,
}

/// Expanding droplets, staggered; each grows then holds. Positions are
/// deterministic from `seed`.
pub fn liquid_drops(p: f32, count: u32, seed: u64, w: f32, h: f32) -> Vec<Drop> {
    let n = count.max(1);
    let aspect = if h > 0.0 { w / h } else { 16.0 / 9.0 };
    (0..n)
        .map(|i| {
            let x = hash01(seed, i as u64, 11);
            let y = hash01(seed, i as u64, 77);
            let delay = hash01(seed, i as u64, 131) * 0.55;
            let local = ((p - delay) / (1.0 - delay)).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - local) * (1.0 - local);
            // Capped so the union only covers the frame near p=1.
            let r = eased * (0.30 + 0.25 * hash01(seed, i as u64, 199)) * aspect.max(1.0);
            Drop { x, y, r, alpha: if local > 0.0 { 1.0 } else { 0.0 } }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Ink drop (single hero drop falls, then expands to cover)
// ---------------------------------------------------------------------------

/// Cut-progress point where the falling drop lands and expansion begins.
pub const INK_DROP_IMPACT_AT: f32 = 0.35;

#[derive(Debug, Clone, PartialEq)]
pub struct InkDrop {
    /// Impact center, frame-width units.
    pub x: f32,
    /// Current disc center, frame-height units.
    pub y: f32,
    /// Current disc radius, frame-height units.
    pub r: f32,
    /// True once the drop has landed (expansion phase).
    pub landed: bool,
}

/// Single hero drop choreography on raw cut progress 0..1 (phase timing is
/// fixed, so the outer easing is intentionally bypassed): the drop falls
/// with a gravity ease from above the frame, lands at ~42% height, then
/// expands as a circle until it covers the frame. The impact x jitters
/// deterministically around center via `seed`.
pub fn ink_drop(p: f32, seed: u64, w: f32, h: f32) -> InkDrop {
    let p = p.clamp(0.0, 1.0);
    let x = 0.5 + (hash01(seed, 0, 501) - 0.5) * 0.3;
    let impact_y: f32 = 0.42;
    // Exact cover radius from the impact point to the farthest corner.
    let aspect = if h > 0.0 { w / h } else { 16.0 / 9.0 };
    let dx = x.max(1.0 - x) * aspect;
    let dy = impact_y.max(1.0 - impact_y);
    let cover_r = (dx * dx + dy * dy).sqrt() + 0.04;
    if p < INK_DROP_IMPACT_AT {
        let t = p / INK_DROP_IMPACT_AT;
        InkDrop {
            x,
            y: -0.12 + (impact_y + 0.12) * t * t,
            r: 0.035 + 0.025 * t,
            landed: false,
        }
    } else {
        let t = (p - INK_DROP_IMPACT_AT) / (1.0 - INK_DROP_IMPACT_AT);
        let eased = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
        InkDrop {
            x,
            y: impact_y,
            r: 0.06 + (cover_r - 0.06) * eased,
            landed: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Block reveal (band sweeps in, expands to cover, slides off)
// ---------------------------------------------------------------------------

/// Cut-progress points: band fully swept in / fullscreen color hold.
pub const BLOCK_SWEEP_END: f32 = 0.30;
pub const BLOCK_COVER_END: f32 = 0.55;

#[derive(Debug, Clone, PartialEq)]
pub struct BlockReveal {
    /// Solid color rect, frame units 0..1.
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    /// True during the exit phase (block slides off, B shows beneath).
    pub covering: bool,
}

fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Solid-block wipe choreography on raw cut progress 0..1: a full-width band
/// at heading height sweeps in from the left, expands vertically to a
/// fullscreen color hold, then slides off to the right revealing the incoming
/// scene beneath. Endpoints are pixel-clean (empty rect at p=0 and p=1).
pub fn block_reveal(p: f32) -> BlockReveal {
    let p = p.clamp(0.0, 1.0);
    let band_h = 0.24;
    let band_y0 = 0.5 - band_h / 2.0;
    if p < BLOCK_SWEEP_END {
        let e = smooth01(p / BLOCK_SWEEP_END);
        BlockReveal { x0: 0.0, y0: band_y0, x1: e, y1: band_y0 + band_h, covering: false }
    } else if p < BLOCK_COVER_END {
        let e = smooth01((p - BLOCK_SWEEP_END) / (BLOCK_COVER_END - BLOCK_SWEEP_END));
        BlockReveal {
            x0: 0.0,
            y0: band_y0 * (1.0 - e),
            x1: 1.0,
            y1: band_y0 + band_h + (1.0 - (band_y0 + band_h)) * e,
            covering: false,
        }
    } else {
        let e = smooth01((p - BLOCK_COVER_END) / (1.0 - BLOCK_COVER_END));
        BlockReveal { x0: e, y0: 0.0, x1: 1.0, y1: 1.0, covering: true }
    }
}

// ---------------------------------------------------------------------------
// Liquid streaks
// ---------------------------------------------------------------------------

/// Horizontal displacement (in frame-width units) of vertical strip `i`
/// of `strips` at row-phase `row01`, at progress p. Zero at both ends,
/// peaking mid-cut — the image settles as the cut completes.
pub fn streak_offset(
    p: f32,
    i: u32,
    _strips: u32,
    row01: f32,
    seed: u64,
    intensity: f32,
) -> f32 {
    let phase = hash01(seed, i as u64, 7) * std::f32::consts::TAU;
    let freq = 2.0 + hash01(seed, i as u64, 13) * 5.0;
    let envelope = (std::f32::consts::PI * p.clamp(0.0, 1.0)).sin();
    0.06 * intensity * envelope * (phase + freq * row01 * std::f32::consts::TAU).sin()
}

// ---------------------------------------------------------------------------
// Glitch
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct GlitchSlice {
    /// Vertical band 0..1.
    pub y0: f32,
    pub y1: f32,
    /// Horizontal shift in frame-width units.
    pub dx: f32,
    /// RGB split amount in frame-width units.
    pub rgb: f32,
}

/// Slice layout for one frame. `frame` advances the noise so glitch animates;
/// for mask-stable effects callers pass a fixed frame.
pub fn glitch_slices(
    p: f32,
    slices: u32,
    seed: u64,
    frame: u64,
    intensity: f32,
    reveal: bool,
) -> Vec<GlitchSlice> {
    // GlitchReveal peaks mid-cut and resolves clean; plain glitch ramps up
    // and snaps to clean B at the very end.
    let envelope = if reveal {
        (std::f32::consts::PI * p.clamp(0.0, 1.0)).sin()
    } else {
        (p.clamp(0.0, 1.0) * 0.85 + 0.15).min(1.0) * if p >= 1.0 { 0.0 } else { 1.0 }
    };
    let amp = intensity * envelope;
    let n = slices.max(1);
    let mut y = 0.0f32;
    let mut out = Vec::with_capacity(n as usize);
    for i in 0..n {
        let hfrac = (0.4 + hash01(seed ^ (frame.wrapping_mul(0x9E3779B1)), i as u64, 3) * 1.8) / n as f32;
        let y1 = (y + hfrac).min(1.0);
        let active = hash01(seed ^ (frame.wrapping_mul(0x51ED)), i as u64, 9) < 0.35 + 0.5 * amp;
        let mag = if active { amp } else { amp * 0.15 };
        let dx = (hash01(seed, i as u64, frame % 97) - 0.5) * 0.24 * mag;
        let rgb = (hash01(seed, i as u64, frame % 53) * 0.02 + 0.002) * mag;
        out.push(GlitchSlice { y0: y, y1, dx, rgb });
        y = y1;
        if y >= 1.0 {
            break;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Pixelate
// ---------------------------------------------------------------------------

/// Mosaic cell size in pixels at progress p: large mid-cut, 1px at both ends
/// so endpoints are pixel-clean.
pub fn pixel_cell(p: f32, max_cell: f32) -> f32 {
    let e = (std::f32::consts::PI * p.clamp(0.0, 1.0)).sin();
    1.0 + (max_cell - 1.0) * e
}

/// Per-cell A/B selector: cell (cx, cy) shows B when its threshold < p.
/// Thresholds are deterministic from seed so the dissolve pattern is stable.
pub fn pixel_cell_shows_b(seed: u64, cx: u32, cy: u32, p: f32) -> bool {
    let h = hash01(seed, cx as u64 * 73856093 ^ cy as u64 * 19349663, 271);
    h < p.clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Page turn
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct PageCurl {
    /// Curl tip position (0..1 frame units, from top-right corner inward).
    pub tip_x: f32,
    pub tip_y: f32,
    /// Fold direction unit vector.
    pub dir_x: f32,
    pub dir_y: f32,
    /// Shadow strength 0..1 (peaks mid-curl).
    pub shadow: f32,
}

/// Corner curl travelling from the top-right at p=0 (flat, full A) to the
/// bottom-left at p=1 (page gone, full B).
pub fn page_curl(p: f32) -> PageCurl {
    let p = p.clamp(0.0, 1.0);
    let travel = p * 1.35;
    let inv = 1.0 / std::f32::consts::SQRT_2;
    PageCurl {
        tip_x: 1.0 - travel * inv,
        tip_y: 0.0 + travel * inv * 0.75,
        dir_x: -inv,
        dir_y: inv,
        shadow: (std::f32::consts::PI * p).sin().clamp(0.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash01_deterministic_and_bounded() {
        let a = hash01(42, 7, 1);
        assert_eq!(a, hash01(42, 7, 1));
        assert!((0.0..1.0).contains(&a));
        assert_ne!(a, hash01(43, 7, 1));
    }

    #[test]
    fn test_blind_slats_cover_monotonic() {
        for i in 0..8 {
            let a = blind_slat_open(0.3, i, 8, 2.0);
            let b = blind_slat_open(0.6, i, 8, 2.0);
            assert!(b >= a);
        }
        assert_eq!(blind_slat_open(0.0, 0, 8, 2.0), 0.0);
        assert!((blind_slat_open(1.0, 7, 8, 2.0) - 1.0).abs() < 1e-5);
        // First slat leads the last.
        assert!(blind_slat_open(0.2, 0, 8, 2.0) > blind_slat_open(0.2, 7, 8, 2.0));
    }

    #[test]
    fn test_brush_coverage_monotonic() {
        let cover = |p: f32| {
            brush_strokes(p, 3, 9).iter().map(|s| s.head).sum::<f32>()
        };
        assert!(cover(0.5) > cover(0.2));
        assert!(cover(0.9) > cover(0.5));
        assert!(brush_strokes(0.0, 3, 9).iter().all(|s| s.head <= 0.0));
        assert!(brush_strokes(1.0, 3, 9).iter().all(|s| s.head >= 1.0));
    }

    #[test]
    fn test_drops_grow_and_hold() {
        let r0: f32 = liquid_drops(0.0, 5, 1, 1920.0, 1080.0).iter().map(|d| d.r).sum();
        let r1: f32 = liquid_drops(1.0, 5, 1, 1920.0, 1080.0).iter().map(|d| d.r).sum();
        assert_eq!(r0, 0.0);
        assert!(r1 > 2.0);
    }

    #[test]
    fn test_streak_zero_at_ends() {
        for i in 0..16 {
            assert!(streak_offset(0.0, i, 16, 0.5, 3, 1.0).abs() < 1e-5);
            assert!(streak_offset(1.0, i, 16, 0.5, 3, 1.0).abs() < 1e-5);
        }
        assert!(streak_offset(0.5, 2, 16, 0.5, 3, 1.0).abs() <= 0.06);
    }

    #[test]
    fn test_glitch_envelopes() {
        // Reveal resolves clean at both ends.
        let ends: Vec<_> = glitch_slices(0.0, 8, 5, 0, 1.0, true)
            .iter()
            .map(|s| s.dx)
            .collect();
        assert!(ends.iter().all(|&d| d == 0.0));
        let mid = glitch_slices(0.5, 8, 5, 0, 1.0, true);
        assert!(mid.iter().any(|s| s.dx != 0.0));
        // Frames animate.
        let f0 = glitch_slices(0.5, 8, 5, 0, 1.0, true);
        let f1 = glitch_slices(0.5, 8, 5, 1, 1.0, true);
        assert_ne!(f0, f1);
    }

    #[test]
    fn test_pixel_cell_endpoints_clean() {
        assert!((pixel_cell(0.0, 64.0) - 1.0).abs() < 1e-4);
        assert!((pixel_cell(1.0, 64.0) - 1.0).abs() < 1e-4);
        assert!(pixel_cell(0.5, 64.0) > 30.0);
    }

    #[test]
    fn test_pixel_select_endpoints_clean() {
        for cx in 0..8 {
            for cy in 0..8 {
                assert!(!pixel_cell_shows_b(11, cx, cy, 0.0));
                assert!(pixel_cell_shows_b(11, cx, cy, 1.0));
            }
        }
        // Midpoint splits the grid on both sides.
        let mut b = 0;
        for cx in 0..16 {
            for cy in 0..16 {
                if pixel_cell_shows_b(11, cx, cy, 0.5) {
                    b += 1;
                }
            }
        }
        assert!(b > 32 && b < 224, "b = {}", b);
    }

    #[test]
    fn test_page_curl_travels() {
        let a = page_curl(0.0);
        let b = page_curl(1.0);
        assert!(b.tip_x < a.tip_x);
        assert!(b.tip_y > a.tip_y);
        assert_eq!(page_curl(0.5).shadow, 1.0);
    }

    #[test]
    fn test_eased_progress_defaults() {
        assert_eq!(eased_progress("", "linear", 0.5), 0.5);
        let e = eased_progress("", "easeInOut", 0.5);
        assert!((e - 0.5).abs() < 1e-3);
    }

    #[test]
    fn test_ink_drop_falls_then_covers() {
        // Falls from above the frame with a small radius.
        let top = ink_drop(0.0, 7, 1920.0, 1080.0);
        assert!(!top.landed);
        assert!(top.y < 0.0);
        assert!(top.r < 0.05);
        // Lands at the impact point with a deterministic x near center.
        let hit = ink_drop(INK_DROP_IMPACT_AT, 7, 1920.0, 1080.0);
        assert!((hit.y - 0.42).abs() < 1e-5);
        assert!((hit.x - 0.5).abs() <= 0.15);
        // Monotonic growth after landing, ending past cover radius.
        let mut prev = 0.0;
        for i in 1..=10 {
            let d = ink_drop(INK_DROP_IMPACT_AT + (1.0 - INK_DROP_IMPACT_AT) * i as f32 / 10.0, 7, 1920.0, 1080.0);
            assert!(d.landed && d.r >= prev);
            prev = d.r;
        }
        let end = ink_drop(1.0, 7, 1920.0, 1080.0);
        assert!(end.r > 1.0, "cover radius must exceed frame height, got {}", end.r);
        // Same seed, same layout (deterministic).
        assert_eq!(ink_drop(0.6, 7, 1920.0, 1080.0), ink_drop(0.6, 7, 1920.0, 1080.0));
    }

    #[test]
    fn test_block_reveal_sweep_cover_exit() {
        // Empty at p=0 (full A), empty at p=1 (full B).
        let s = block_reveal(0.0);
        assert!((s.x1 - s.x0).abs() < 1e-6);
        assert!(!s.covering);
        let e = block_reveal(1.0);
        assert!((e.x1 - e.x0).abs() < 1e-6);
        assert!(e.covering);
        // Band phase: heading-height strip, full height not yet covered.
        let band = block_reveal(0.29);
        assert!((band.y1 - band.y0 - 0.24).abs() < 1e-4);
        assert!(band.x1 > 0.9);
        // Hold point: fullscreen color.
        let hold = block_reveal(BLOCK_COVER_END);
        assert!((hold.x0 - 0.0).abs() < 1e-5 && (hold.x1 - 1.0).abs() < 1e-5);
        assert!((hold.y0 - 0.0).abs() < 1e-5 && (hold.y1 - 1.0).abs() < 1e-5);
        // Exit: block slides right, area shrinks monotonically.
        let mut prev = 1.0;
        for i in 1..=8 {
            let b = block_reveal(BLOCK_COVER_END + (1.0 - BLOCK_COVER_END) * i as f32 / 8.0);
            let area = (b.x1 - b.x0).max(0.0);
            assert!(area <= prev + 1e-6);
            prev = area;
        }
    }
}
