//! Fast RGB -> YUV 4:2:0 conversion for the video pipeline.
//!
//! The H.264 encoder wants planar YUV 4:2:0. Handing it raw RGBA means
//! FFmpeg has to convert every frame on a single thread, which becomes the
//! bottleneck as soon as the renderer is fast enough. Converting in the
//! render workers instead spreads the work over all cores and shrinks the
//! pipe payload from 4 bytes to 1.5 bytes per pixel.
//!
//! The matrix matches FFmpeg's `swscale` defaults for HD content:
//! BT.601 coefficients with the limited (TV) range, i.e.
//! `Y = 16 + 219 * luma`, `U/V = 128 + 224 * chroma`.

/// Luma coefficient, scaled to 16.16 fixed point and folded with the
/// 219/255 limited-range factor.
const YR: i32 = 16_826;
const YG: i32 = 33_035;
const YB: i32 = 6_417;
const UR: i32 = -9_714;
const UG: i32 = -19_074;
const UB: i32 = 28_785;
const VR: i32 = 28_785;
const VG: i32 = -24_108;
const VB: i32 = -4_681;

/// Byte order of the source frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SourceOrder {
    /// Blue, green, red, alpha (Skia's N32 layout on little-endian).
    Bgra,
    /// Red, green, blue, alpha.
    Rgba,
}

/// Converts a premultiplied BGRA/RGBA frame to planar YUV 4:2:0.
///
/// `out` must be `width * height * 3 / 2` bytes: the Y plane first, then
/// the half-resolution U and V planes. `width` and `height` must be even.
pub fn rgba_to_i420(
    src: &[u8],
    width: usize,
    height: usize,
    order: SourceOrder,
    out: &mut [u8],
) -> bool {
    if width == 0 || height == 0 || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
        return false;
    }
    let y_size = width * height;
    let c_size = (width / 2) * (height / 2);
    if src.len() < y_size * 4 || out.len() < y_size + 2 * c_size {
        return false;
    }
    match order {
        SourceOrder::Bgra => convert::<true>(src, width, height, out),
        SourceOrder::Rgba => convert::<false>(src, width, height, out),
    }
}

/// Multiplier that un-premultiplies a colour channel: `straight =
/// (premultiplied * UNPREMUL[a] + 32768) >> 16`. For a fully opaque
/// pixel the multiplier is exactly 65536, so the value is unchanged.
static UNPREMUL: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        table[i] = if i == 0 { 0 } else { (255u32 * 65536) / i as u32 };
        i += 1;
    }
    table
};

/// The conversion itself, monomorphised on the channel order so the inner
/// loop has no per-pixel branch.
fn convert<const BGRA: bool>(
    src: &[u8],
    width: usize,
    height: usize,
    out: &mut [u8],
) -> bool {
    let y_size = width * height;
    let c_size = (width / 2) * (height / 2);
    let (y_plane, rest) = out.split_at_mut(y_size);
    let (u_plane, v_plane) = rest.split_at_mut(c_size);

    let mut c_index = 0usize;
    for y in (0..height).step_by(2) {
        let row0 = &src[y * width * 4..(y + 1) * width * 4];
        let row1 = &src[(y + 1) * width * 4..(y + 2) * width * 4];
        let (y0, y1) = y_plane.split_at_mut((y + 1) * width);
        let y0 = &mut y0[y * width..];
        let y1 = &mut y1[..width];

        let mut x = 0usize;
        while x < width {
            let p00 = pixel::<BGRA>(row0, x);
            let p01 = pixel::<BGRA>(row0, x + 1);
            let p10 = pixel::<BGRA>(row1, x);
            let p11 = pixel::<BGRA>(row1, x + 1);

            y0[x] = luma(p00);
            y0[x + 1] = luma(p01);
            y1[x] = luma(p10);
            y1[x + 1] = luma(p11);

            // Chroma of the block: convert the block's average colour.
            let r = (p00.0 + p01.0 + p10.0 + p11.0 + 2) >> 2;
            let g = (p00.1 + p01.1 + p10.1 + p11.1 + 2) >> 2;
            let b = (p00.2 + p01.2 + p10.2 + p11.2 + 2) >> 2;
            u_plane[c_index] = clamp_u8(chroma_u(r, g, b) + 128);
            v_plane[c_index] = clamp_u8(chroma_v(r, g, b) + 128);
            c_index += 1;
            x += 2;
        }
    }
    true
}

/// Reads one pixel as straight (un-premultiplied) sRGB.
#[inline(always)]
fn pixel<const BGRA: bool>(row: &[u8], x: usize) -> (u32, u32, u32) {
    let i = x * 4;
    let (r, g, b, a) = if BGRA {
        (
            row[i + 2] as u32,
            row[i + 1] as u32,
            row[i] as u32,
            row[i + 3] as u32,
        )
    } else {
        (
            row[i] as u32,
            row[i + 1] as u32,
            row[i + 2] as u32,
            row[i + 3] as u32,
        )
    };
    if a == 255 {
        return (r, g, b);
    }
    let m = UNPREMUL[a as usize];
    (
        ((r * m + 32768) >> 16).min(255),
        ((g * m + 32768) >> 16).min(255),
        ((b * m + 32768) >> 16).min(255),
    )
}

#[inline(always)]
fn luma(px: (u32, u32, u32)) -> u8 {
    clamp_u8(((YR * px.0 as i32 + YG * px.1 as i32 + YB * px.2 as i32 + 32768) >> 16) + 16)
}

#[inline(always)]
fn chroma_u(r: u32, g: u32, b: u32) -> i32 {
    (UR * r as i32 + UG * g as i32 + UB * b as i32 + 32768) >> 16
}

#[inline(always)]
fn chroma_v(r: u32, g: u32, b: u32) -> i32 {
    (VR * r as i32 + VG * g as i32 + VB * b as i32 + 32768) >> 16
}

#[inline(always)]
fn clamp_u8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(r: u8, g: u8, b: u8) -> Vec<u8> {
        let mut v = Vec::new();
        for _ in 0..16 {
            for _ in 0..16 {
                v.extend_from_slice(&[b, g, r, 255]);
            }
        }
        v
    }

    fn solid_rgba(r: u8, g: u8, b: u8) -> Vec<u8> {
        let mut v = Vec::new();
        for _ in 0..16 {
            for _ in 0..16 {
                v.extend_from_slice(&[r, g, b, 255]);
            }
        }
        v
    }

    fn planes(out: &[u8], w: usize, h: usize) -> (u8, u8, u8) {
        let y = out[0];
        let c = (w / 2) * (h / 2);
        (y, out[w * h], out[w * h + c])
    }

    /// The reference values come from FFmpeg's own conversion of the same
    /// colours (`ffmpeg -pix_fmt rgba -pix_fmt yuv420p`).
    #[test]
    fn matches_ffmpeg_reference_colours() {
        let cases: [(u8, u8, u8, u8, u8, u8); 7] = [
            // r, g, b -> Y, U, V as produced by FFmpeg (BT.601, limited range)
            (255, 0, 0, 81, 90, 240),
            (0, 255, 0, 145, 54, 34),
            (0, 0, 255, 41, 240, 110),
            (255, 255, 255, 235, 128, 128),
            (128, 128, 128, 126, 128, 128),
            (0, 0, 0, 16, 128, 128),
            (64, 64, 64, 71, 128, 128),
        ];
        for (r, g, b, ey, eu, ev) in cases {
            let src = solid(r, g, b);
            let mut out = vec![0u8; 16 * 16 * 3 / 2];
            assert!(rgba_to_i420(&src, 16, 16, SourceOrder::Bgra, &mut out));
            let (y, u, v) = planes(&out, 16, 16);
            assert_eq!(y, ey, "luma for {:?} (expected {}, got {})", (r, g, b), ey, y);
            assert_eq!(u, eu, "chroma U for {:?} (expected {}, got {})", (r, g, b), eu, u);
            assert_eq!(v, ev, "chroma V for {:?} (expected {}, got {})", (r, g, b), ev, v);
        }
    }

    #[test]
    fn red_and_blue_channels_are_not_swapped() {
        let mut out = vec![0u8; 16 * 16 * 3 / 2];
        let src = solid(255, 0, 0);
        assert!(rgba_to_i420(&src, 16, 16, SourceOrder::Bgra, &mut out));
        let (y, u, v) = planes(&out, 16, 16);
        assert_eq!((y, u, v), (81, 90, 240));

        let mut out = vec![0u8; 16 * 16 * 3 / 2];
        let src = solid_rgba(255, 0, 0);
        assert!(rgba_to_i420(&src, 16, 16, SourceOrder::Rgba, &mut out));
        let (y, u, v) = planes(&out, 16, 16);
        assert_eq!((y, u, v), (81, 90, 240));
    }

    #[test]
    #[ignore]
    fn bench_1080p_conversion() {
        let (w, h) = (1920usize, 1080usize);
        let src = vec![0x40u8; w * h * 4];
        let mut out = vec![0u8; w * h * 3 / 2];
        let start = std::time::Instant::now();
        let n = 20;
        for _ in 0..n {
            rgba_to_i420(&src, w, h, SourceOrder::Bgra, &mut out);
        }
        let per_frame = start.elapsed().as_secs_f64() * 1000.0 / n as f64;
        println!("1080p RGBA -> I420: {:.2} ms/frame", per_frame);
    }

    #[test]
    fn rejects_odd_dimensions() {
        let src = vec![0u8; 15 * 16 * 4];
        let mut out = vec![0u8; 15 * 16 * 3 / 2];
        assert!(!rgba_to_i420(&src, 15, 16, SourceOrder::Bgra, &mut out));
    }

    #[test]
    fn un_premultiplies_transparent_pixels() {
        // A half-transparent red: the straight colour is still pure red.
        let mut src = Vec::new();
        for _ in 0..16 {
            for _ in 0..16 {
                src.extend_from_slice(&[0, 0, 128, 128]);
            }
        }
        let mut out = vec![0u8; 16 * 16 * 3 / 2];
        assert!(rgba_to_i420(&src, 16, 16, SourceOrder::Bgra, &mut out));
        let (y, u, v) = planes(&out, 16, 16);
        assert_eq!((y, u, v), (81, 90, 240));
    }
}
