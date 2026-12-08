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
    convert_yuv420::<false>(src, width, height, order, out)
}

/// Converts a premultiplied BGRA/RGBA frame to semi-planar NV12 (YUV 4:2:0).
///
/// `out` must be `width * height * 3 / 2` bytes: the Y plane first, then
/// interleaved `U, V, U, V...` chroma pairs. `width` and `height` must be even.
pub fn rgba_to_nv12(
    src: &[u8],
    width: usize,
    height: usize,
    order: SourceOrder,
    out: &mut [u8],
) -> bool {
    convert_yuv420::<true>(src, width, height, order, out)
}

fn convert_yuv420<const NV12: bool>(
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
        SourceOrder::Bgra => convert::<true, NV12>(src, width, height, out),
        SourceOrder::Rgba => convert::<false, NV12>(src, width, height, out),
    }
}

/// Converts a premultiplied BGRA/RGBA frame to planar YUVA 4:2:0.
///
/// `out` must be `width * height * 5 / 2` bytes: the Y, U and V planes
/// exactly as [`rgba_to_i420`] produces them, followed by a
/// full-resolution alpha plane. The colour planes are byte-identical to
/// the opaque conversion, so switching a render to alpha output does not
/// change its colours.
///
/// Alpha is not affected by premultiplication, so the alpha plane is a
/// straight copy of the source channel. The encoder expects straight
/// (un-premultiplied) colour next to it, which the YUV conversion already
/// produces.
pub fn rgba_to_yuva420p(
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
    let alpha_offset = y_size + 2 * c_size;
    if src.len() < y_size * 4 || out.len() < alpha_offset + y_size {
        return false;
    }

    let (color, alpha) = out.split_at_mut(alpha_offset);
    let converted = match order {
        SourceOrder::Bgra => convert::<true, false>(src, width, height, color),
        SourceOrder::Rgba => convert::<false, false>(src, width, height, color),
    };
    if !converted {
        return false;
    }

    for (dst, px) in alpha.iter_mut().zip(src.chunks_exact(4)) {
        *dst = px[3];
    }
    true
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

#[inline(always)]
fn write_chroma<const NV12: bool>(
    rest: &mut [u8],
    c_size: usize,
    c_index: usize,
    u: u8,
    v: u8,
) {
    if NV12 {
        let off = c_index * 2;
        rest[off] = u;
        rest[off + 1] = v;
    } else {
        rest[c_index] = u;
        rest[c_size + c_index] = v;
    }
}

fn convert<const BGRA: bool, const NV12: bool>(
    src: &[u8],
    width: usize,
    height: usize,
    out: &mut [u8],
) -> bool {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if std::is_x86_feature_detected!("avx2") {
            // SAFETY: `is_x86_feature_detected!("avx2")` guarantees AVX2/SSE4.1
            // availability on this CPU, and `convert_yuv420` validated `src` and
            // `out` sizes plus even `width`/`height`.
            return unsafe { convert_avx2::<BGRA, NV12>(src, width, height, out) };
        }
    }
    convert_scalar::<BGRA, NV12>(src, width, height, out)
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn convert_block<const BGRA: bool, const NV12: bool>(
    row0: &[u8],
    row1: &[u8],
    y0: &mut [u8],
    y1: &mut [u8],
    rest: &mut [u8],
    c_size: usize,
    c_index: usize,
    x: usize,
) {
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
    let u = clamp_u8(chroma_u(r, g, b) + 128);
    let v = clamp_u8(chroma_v(r, g, b) + 128);
    write_chroma::<NV12>(rest, c_size, c_index, u, v);
}

/// Scalar fallback conversion, monomorphised on channel order and planar/NV12 layout.
fn convert_scalar<const BGRA: bool, const NV12: bool>(
    src: &[u8],
    width: usize,
    height: usize,
    out: &mut [u8],
) -> bool {
    let y_size = width * height;
    let c_size = (width / 2) * (height / 2);
    let (y_plane, rest) = out.split_at_mut(y_size);

    let mut c_index = 0usize;
    for y in (0..height).step_by(2) {
        let row0 = &src[y * width * 4..(y + 1) * width * 4];
        let row1 = &src[(y + 1) * width * 4..(y + 2) * width * 4];
        let (y0, y1) = y_plane.split_at_mut((y + 1) * width);
        let y0 = &mut y0[y * width..];
        let y1 = &mut y1[..width];

        let mut x = 0usize;
        while x < width {
            convert_block::<BGRA, NV12>(row0, row1, y0, y1, rest, c_size, c_index, x);
            c_index += 1;
            x += 2;
        }
    }
    true
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
unsafe fn convert_avx2<const BGRA: bool, const NV12: bool>(
    src: &[u8],
    width: usize,
    height: usize,
    out: &mut [u8],
) -> bool {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    let y_size = width * height;
    let c_size = (width / 2) * (height / 2);
    let (y_plane, rest) = out.split_at_mut(y_size);

    let mask_ff = _mm256_set1_epi32(0xFF);
    let all_ff_bytes = _mm256_set1_epi8(-1);
    let zero_256 = _mm256_setzero_si256();
    let c255_256 = _mm256_set1_epi32(255);
    let round_256 = _mm256_set1_epi32(32_768);
    let y_bias_256 = _mm256_set1_epi32(16);
    let v_yr = _mm256_set1_epi32(YR);
    let v_yg = _mm256_set1_epi32(YG);
    let v_yb = _mm256_set1_epi32(YB);

    let zero_128 = _mm_setzero_si128();
    let c255_128 = _mm_set1_epi32(255);
    let c2_128 = _mm_set1_epi32(2);
    let round_128 = _mm_set1_epi32(32_768);
    let uv_bias_128 = _mm_set1_epi32(128);
    let v_ur = _mm_set1_epi32(UR);
    let v_ug = _mm_set1_epi32(UG);
    let v_ub = _mm_set1_epi32(UB);
    let v_vr = _mm_set1_epi32(VR);
    let v_vg = _mm_set1_epi32(VG);
    let v_vb = _mm_set1_epi32(VB);

    let c2_256 = _mm256_set1_epi32(2);
    let uv_bias_256 = _mm256_set1_epi32(128);
    let v_ur_256 = _mm256_set1_epi32(UR);
    let v_ug_256 = _mm256_set1_epi32(UG);
    let v_ub_256 = _mm256_set1_epi32(UB);
    let v_vr_256 = _mm256_set1_epi32(VR);
    let v_vg_256 = _mm256_set1_epi32(VG);
    let v_vb_256 = _mm256_set1_epi32(VB);

    let mut c_index = 0usize;
    for y in (0..height).step_by(2) {
        let row0 = &src[y * width * 4..(y + 1) * width * 4];
        let row1 = &src[(y + 1) * width * 4..(y + 2) * width * 4];
        let (y0, y1) = y_plane.split_at_mut((y + 1) * width);
        let y0 = &mut y0[y * width..];
        let y1 = &mut y1[..width];

        let mut x = 0usize;
        while x + 16 <= width {
            debug_assert!(x * 4 + 64 <= row0.len() && x * 4 + 64 <= row1.len());
            debug_assert!(x + 16 <= y0.len() && x + 16 <= y1.len());
            debug_assert!(c_index + 8 <= c_size);

            let v0a = _mm256_loadu_si256(row0.as_ptr().add(x * 4) as *const __m256i);
            let v0b = _mm256_loadu_si256(row0.as_ptr().add(x * 4 + 32) as *const __m256i);
            let v1a = _mm256_loadu_si256(row1.as_ptr().add(x * 4) as *const __m256i);
            let v1b = _mm256_loadu_si256(row1.as_ptr().add(x * 4 + 32) as *const __m256i);

            let and_all = _mm256_and_si256(_mm256_and_si256(v0a, v0b), _mm256_and_si256(v1a, v1b));
            let eq_ff = _mm256_cmpeq_epi8(and_all, all_ff_bytes);
            let mask = _mm256_movemask_epi8(eq_ff) as u32;
            if (mask & 0x8888_8888u32) != 0x8888_8888u32 {
                for dx in (0..16).step_by(2) {
                    convert_block::<BGRA, NV12>(row0, row1, y0, y1, rest, c_size, c_index, x + dx);
                    c_index += 1;
                }
                x += 16;
                continue;
            }

            let (r0a, b0a, r0b, b0b, r1a, b1a, r1b, b1b) = if BGRA {
                (
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v0a), mask_ff),
                    _mm256_and_si256(v0a, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v0b), mask_ff),
                    _mm256_and_si256(v0b, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v1a), mask_ff),
                    _mm256_and_si256(v1a, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v1b), mask_ff),
                    _mm256_and_si256(v1b, mask_ff),
                )
            } else {
                (
                    _mm256_and_si256(v0a, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v0a), mask_ff),
                    _mm256_and_si256(v0b, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v0b), mask_ff),
                    _mm256_and_si256(v1a, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v1a), mask_ff),
                    _mm256_and_si256(v1b, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v1b), mask_ff),
                )
            };
            let g0a = _mm256_and_si256(_mm256_srli_epi32::<8>(v0a), mask_ff);
            let g0b = _mm256_and_si256(_mm256_srli_epi32::<8>(v0b), mask_ff);
            let g1a = _mm256_and_si256(_mm256_srli_epi32::<8>(v1a), mask_ff);
            let g1b = _mm256_and_si256(_mm256_srli_epi32::<8>(v1b), mask_ff);

            // Row 0 luma (16 pixels -> one 16-byte store)
            let ly0a = _mm256_min_epi32(
                _mm256_max_epi32(
                    _mm256_add_epi32(
                        _mm256_srai_epi32::<16>(_mm256_add_epi32(
                            _mm256_add_epi32(
                                _mm256_mullo_epi32(v_yr, r0a),
                                _mm256_mullo_epi32(v_yg, g0a),
                            ),
                            _mm256_add_epi32(_mm256_mullo_epi32(v_yb, b0a), round_256),
                        )),
                        y_bias_256,
                    ),
                    zero_256,
                ),
                c255_256,
            );
            let ly0b = _mm256_min_epi32(
                _mm256_max_epi32(
                    _mm256_add_epi32(
                        _mm256_srai_epi32::<16>(_mm256_add_epi32(
                            _mm256_add_epi32(
                                _mm256_mullo_epi32(v_yr, r0b),
                                _mm256_mullo_epi32(v_yg, g0b),
                            ),
                            _mm256_add_epi32(_mm256_mullo_epi32(v_yb, b0b), round_256),
                        )),
                        y_bias_256,
                    ),
                    zero_256,
                ),
                c255_256,
            );
            let y0_16 = _mm256_permute4x64_epi64::<0xD8>(_mm256_packus_epi32(ly0a, ly0b));
            let y0_8 = _mm_packus_epi16(
                _mm256_castsi256_si128(y0_16),
                _mm256_extracti128_si256::<1>(y0_16),
            );
            _mm_storeu_si128(y0.as_mut_ptr().add(x) as *mut __m128i, y0_8);

            // Row 1 luma (16 pixels -> one 16-byte store)
            let ly1a = _mm256_min_epi32(
                _mm256_max_epi32(
                    _mm256_add_epi32(
                        _mm256_srai_epi32::<16>(_mm256_add_epi32(
                            _mm256_add_epi32(
                                _mm256_mullo_epi32(v_yr, r1a),
                                _mm256_mullo_epi32(v_yg, g1a),
                            ),
                            _mm256_add_epi32(_mm256_mullo_epi32(v_yb, b1a), round_256),
                        )),
                        y_bias_256,
                    ),
                    zero_256,
                ),
                c255_256,
            );
            let ly1b = _mm256_min_epi32(
                _mm256_max_epi32(
                    _mm256_add_epi32(
                        _mm256_srai_epi32::<16>(_mm256_add_epi32(
                            _mm256_add_epi32(
                                _mm256_mullo_epi32(v_yr, r1b),
                                _mm256_mullo_epi32(v_yg, g1b),
                            ),
                            _mm256_add_epi32(_mm256_mullo_epi32(v_yb, b1b), round_256),
                        )),
                        y_bias_256,
                    ),
                    zero_256,
                ),
                c255_256,
            );
            let y1_16 = _mm256_permute4x64_epi64::<0xD8>(_mm256_packus_epi32(ly1a, ly1b));
            let y1_8 = _mm_packus_epi16(
                _mm256_castsi256_si128(y1_16),
                _mm256_extracti128_si256::<1>(y1_16),
            );
            _mm_storeu_si128(y1.as_mut_ptr().add(x) as *mut __m128i, y1_8);

            // 2x2 block averages for 8 chroma samples in full 256-bit AVX2
            let sra = _mm256_add_epi32(r0a, r1a);
            let srb = _mm256_add_epi32(r0b, r1b);
            let sga = _mm256_add_epi32(g0a, g1a);
            let sgb = _mm256_add_epi32(g0b, g1b);
            let sba = _mm256_add_epi32(b0a, b1a);
            let sbb = _mm256_add_epi32(b0b, b1b);

            let r_pa = _mm256_add_epi32(sra, _mm256_shuffle_epi32::<0xB1>(sra));
            let r_pb = _mm256_add_epi32(srb, _mm256_shuffle_epi32::<0xB1>(srb));
            let r_sum8 = _mm256_permute4x64_epi64::<0xD8>(_mm256_castps_si256(_mm256_shuffle_ps::<0x88>(
                _mm256_castsi256_ps(r_pa),
                _mm256_castsi256_ps(r_pb),
            )));

            let g_pa = _mm256_add_epi32(sga, _mm256_shuffle_epi32::<0xB1>(sga));
            let g_pb = _mm256_add_epi32(sgb, _mm256_shuffle_epi32::<0xB1>(sgb));
            let g_sum8 = _mm256_permute4x64_epi64::<0xD8>(_mm256_castps_si256(_mm256_shuffle_ps::<0x88>(
                _mm256_castsi256_ps(g_pa),
                _mm256_castsi256_ps(g_pb),
            )));

            let b_pa = _mm256_add_epi32(sba, _mm256_shuffle_epi32::<0xB1>(sba));
            let b_pb = _mm256_add_epi32(sbb, _mm256_shuffle_epi32::<0xB1>(sbb));
            let b_sum8 = _mm256_permute4x64_epi64::<0xD8>(_mm256_castps_si256(_mm256_shuffle_ps::<0x88>(
                _mm256_castsi256_ps(b_pa),
                _mm256_castsi256_ps(b_pb),
            )));

            let r_avg8 = _mm256_srli_epi32::<2>(_mm256_add_epi32(r_sum8, c2_256));
            let g_avg8 = _mm256_srli_epi32::<2>(_mm256_add_epi32(g_sum8, c2_256));
            let b_avg8 = _mm256_srli_epi32::<2>(_mm256_add_epi32(b_sum8, c2_256));

            let u8_vec = _mm256_min_epi32(
                _mm256_max_epi32(
                    _mm256_add_epi32(
                        _mm256_srai_epi32::<16>(_mm256_add_epi32(
                            _mm256_add_epi32(
                                _mm256_mullo_epi32(v_ur_256, r_avg8),
                                _mm256_mullo_epi32(v_ug_256, g_avg8),
                            ),
                            _mm256_add_epi32(_mm256_mullo_epi32(v_ub_256, b_avg8), round_256),
                        )),
                        uv_bias_256,
                    ),
                    zero_256,
                ),
                c255_256,
            );

            let v8_vec = _mm256_min_epi32(
                _mm256_max_epi32(
                    _mm256_add_epi32(
                        _mm256_srai_epi32::<16>(_mm256_add_epi32(
                            _mm256_add_epi32(
                                _mm256_mullo_epi32(v_vr_256, r_avg8),
                                _mm256_mullo_epi32(v_vg_256, g_avg8),
                            ),
                            _mm256_add_epi32(_mm256_mullo_epi32(v_vb_256, b_avg8), round_256),
                        )),
                        uv_bias_256,
                    ),
                    zero_256,
                ),
                c255_256,
            );

            if NV12 {
                let lo_uv = _mm256_unpacklo_epi32(u8_vec, v8_vec);
                let hi_uv = _mm256_unpackhi_epi32(u8_vec, v8_vec);
                let interleaved_0 = _mm256_permute2x128_si256::<0x20>(lo_uv, hi_uv);
                let interleaved_1 = _mm256_permute2x128_si256::<0x31>(lo_uv, hi_uv);
                let uv16 = _mm256_permute4x64_epi64::<0xD8>(_mm256_packus_epi32(
                    interleaved_0,
                    interleaved_1,
                ));
                let uv8 = _mm_packus_epi16(
                    _mm256_castsi256_si128(uv16),
                    _mm256_extracti128_si256::<1>(uv16),
                );
                _mm_storeu_si128(rest.as_mut_ptr().add(c_index * 2) as *mut __m128i, uv8);
            } else {
                let uv16 = _mm256_permute4x64_epi64::<0xD8>(_mm256_packus_epi32(u8_vec, v8_vec));
                let uv8 = _mm_packus_epi16(
                    _mm256_castsi256_si128(uv16),
                    _mm256_extracti128_si256::<1>(uv16),
                );
                let packed_u = _mm_cvtsi128_si64(uv8) as u64;
                let packed_v = _mm_cvtsi128_si64(_mm_srli_si128::<8>(uv8)) as u64;
                std::ptr::write_unaligned(rest.as_mut_ptr().add(c_index) as *mut u64, packed_u);
                std::ptr::write_unaligned(
                    rest.as_mut_ptr().add(c_size + c_index) as *mut u64,
                    packed_v,
                );
            }

            c_index += 8;
            x += 16;
        }

        while x + 8 <= width {
            debug_assert!(x * 4 + 32 <= row0.len() && x * 4 + 32 <= row1.len());
            debug_assert!(x + 8 <= y0.len() && x + 8 <= y1.len());
            debug_assert!(c_index + 4 <= c_size);

            let v0 = _mm256_loadu_si256(row0.as_ptr().add(x * 4) as *const __m256i);
            let v1 = _mm256_loadu_si256(row1.as_ptr().add(x * 4) as *const __m256i);

            // Fast all-opaque check across all 16 pixels in the 8x2 tile.
            let and_rows = _mm256_and_si256(v0, v1);
            let eq_ff = _mm256_cmpeq_epi8(and_rows, all_ff_bytes);
            let mask = _mm256_movemask_epi8(eq_ff) as u32;
            if (mask & 0x8888_8888u32) != 0x8888_8888u32 {
                for dx in (0..8).step_by(2) {
                    convert_block::<BGRA, NV12>(row0, row1, y0, y1, rest, c_size, c_index, x + dx);
                    c_index += 1;
                }
                x += 8;
                continue;
            }

            let (r0, b0, r1, b1) = if BGRA {
                (
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v0), mask_ff),
                    _mm256_and_si256(v0, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v1), mask_ff),
                    _mm256_and_si256(v1, mask_ff),
                )
            } else {
                (
                    _mm256_and_si256(v0, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v0), mask_ff),
                    _mm256_and_si256(v1, mask_ff),
                    _mm256_and_si256(_mm256_srli_epi32::<16>(v1), mask_ff),
                )
            };
            let g0 = _mm256_and_si256(_mm256_srli_epi32::<8>(v0), mask_ff);
            let g1 = _mm256_and_si256(_mm256_srli_epi32::<8>(v1), mask_ff);

            // Luma for row0 and row1: ((YR*r + YG*g + YB*b + 32768) >> 16) + 16
            let ly0_sum = _mm256_add_epi32(
                _mm256_add_epi32(
                    _mm256_mullo_epi32(v_yr, r0),
                    _mm256_mullo_epi32(v_yg, g0),
                ),
                _mm256_add_epi32(_mm256_mullo_epi32(v_yb, b0), round_256),
            );
            let ly0 = _mm256_min_epi32(
                _mm256_max_epi32(
                    _mm256_add_epi32(_mm256_srai_epi32::<16>(ly0_sum), y_bias_256),
                    zero_256,
                ),
                c255_256,
            );
            let p16_0 = _mm_packus_epi32(
                _mm256_castsi256_si128(ly0),
                _mm256_extracti128_si256::<1>(ly0),
            );
            let p8_0 = _mm_packus_epi16(p16_0, p16_0);
            std::ptr::write_unaligned(
                y0.as_mut_ptr().add(x) as *mut u64,
                _mm_cvtsi128_si64(p8_0) as u64,
            );

            let ly1_sum = _mm256_add_epi32(
                _mm256_add_epi32(
                    _mm256_mullo_epi32(v_yr, r1),
                    _mm256_mullo_epi32(v_yg, g1),
                ),
                _mm256_add_epi32(_mm256_mullo_epi32(v_yb, b1), round_256),
            );
            let ly1 = _mm256_min_epi32(
                _mm256_max_epi32(
                    _mm256_add_epi32(_mm256_srai_epi32::<16>(ly1_sum), y_bias_256),
                    zero_256,
                ),
                c255_256,
            );
            let p16_1 = _mm_packus_epi32(
                _mm256_castsi256_si128(ly1),
                _mm256_extracti128_si256::<1>(ly1),
            );
            let p8_1 = _mm_packus_epi16(p16_1, p16_1);
            std::ptr::write_unaligned(
                y1.as_mut_ptr().add(x) as *mut u64,
                _mm_cvtsi128_si64(p8_1) as u64,
            );

            // 2x2 block averages for 4 chroma samples
            let sr = _mm256_add_epi32(r0, r1);
            let sg = _mm256_add_epi32(g0, g1);
            let sb = _mm256_add_epi32(b0, b1);

            let h_rg = _mm256_hadd_epi32(sr, sg);
            let lo_rg = _mm256_castsi256_si128(h_rg);
            let hi_rg = _mm256_extracti128_si256::<1>(h_rg);
            let r_sum = _mm_unpacklo_epi64(lo_rg, hi_rg);
            let g_sum = _mm_unpackhi_epi64(lo_rg, hi_rg);

            let h_b = _mm256_hadd_epi32(sb, sb);
            let lo_b = _mm256_castsi256_si128(h_b);
            let hi_b = _mm256_extracti128_si256::<1>(h_b);
            let b_sum = _mm_unpacklo_epi64(lo_b, hi_b);

            let r_avg = _mm_srli_epi32::<2>(_mm_add_epi32(r_sum, c2_128));
            let g_avg = _mm_srli_epi32::<2>(_mm_add_epi32(g_sum, c2_128));
            let b_avg = _mm_srli_epi32::<2>(_mm_add_epi32(b_sum, c2_128));

            let u_sum = _mm_add_epi32(
                _mm_add_epi32(_mm_mullo_epi32(v_ur, r_avg), _mm_mullo_epi32(v_ug, g_avg)),
                _mm_add_epi32(_mm_mullo_epi32(v_ub, b_avg), round_128),
            );
            let u4 = _mm_min_epi32(
                _mm_max_epi32(
                    _mm_add_epi32(_mm_srai_epi32::<16>(u_sum), uv_bias_128),
                    zero_128,
                ),
                c255_128,
            );

            let v_sum = _mm_add_epi32(
                _mm_add_epi32(_mm_mullo_epi32(v_vr, r_avg), _mm_mullo_epi32(v_vg, g_avg)),
                _mm_add_epi32(_mm_mullo_epi32(v_vb, b_avg), round_128),
            );
            let v4 = _mm_min_epi32(
                _mm_max_epi32(
                    _mm_add_epi32(_mm_srai_epi32::<16>(v_sum), uv_bias_128),
                    zero_128,
                ),
                c255_128,
            );

            if NV12 {
                let lo_uv = _mm_unpacklo_epi32(u4, v4);
                let hi_uv = _mm_unpackhi_epi32(u4, v4);
                let uv16 = _mm_packus_epi32(lo_uv, hi_uv);
                let uv8 = _mm_packus_epi16(uv16, uv16);
                std::ptr::write_unaligned(
                    rest.as_mut_ptr().add(c_index * 2) as *mut u64,
                    _mm_cvtsi128_si64(uv8) as u64,
                );
            } else {
                let uv16 = _mm_packus_epi32(u4, v4);
                let uv8 = _mm_packus_epi16(uv16, uv16);
                let packed64 = _mm_cvtsi128_si64(uv8) as u64;
                std::ptr::write_unaligned(
                    rest.as_mut_ptr().add(c_index) as *mut u32,
                    packed64 as u32,
                );
                std::ptr::write_unaligned(
                    rest.as_mut_ptr().add(c_size + c_index) as *mut u32,
                    (packed64 >> 32) as u32,
                );
            }

            c_index += 4;
            x += 8;
        }

        while x < width {
            convert_block::<BGRA, NV12>(row0, row1, y0, y1, rest, c_size, c_index, x);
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
        let mut src = vec![0x40u8; w * h * 4];
        for px in src.chunks_exact_mut(4) {
            px[3] = 255;
        }
        let mut out = vec![0u8; w * h * 3 / 2];
        let start = std::time::Instant::now();
        let n = 20;
        for _ in 0..n {
            rgba_to_i420(&src, w, h, SourceOrder::Bgra, &mut out);
        }
        let per_frame = start.elapsed().as_secs_f64() * 1000.0 / n as f64;
        println!("1080p opaque RGBA -> I420: {:.2} ms/frame", per_frame);
    }

    #[test]
    fn rejects_odd_dimensions() {
        let src = vec![0u8; 15 * 16 * 4];
        let mut out = vec![0u8; 15 * 16 * 3 / 2];
        assert!(!rgba_to_i420(&src, 15, 16, SourceOrder::Bgra, &mut out));
    }

    /// The colour planes of a YUVA frame must be identical to the opaque
    /// conversion, so turning alpha on never shifts colours.
    #[test]
    fn yuva_colour_planes_match_i420() {
        let (w, h) = (16usize, 16usize);
        let mut src = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                // Premultiplied BGRA with a varying alpha.
                let a = ((x * 16 + y) % 256) as u8;
                let r = (x * 16) as u8;
                let g = (y * 16) as u8;
                let b = 200u8;
                src.extend_from_slice(&[
                    (b as u32 * a as u32 / 255) as u8,
                    (g as u32 * a as u32 / 255) as u8,
                    (r as u32 * a as u32 / 255) as u8,
                    a,
                ]);
            }
        }

        let mut i420 = vec![0u8; w * h * 3 / 2];
        assert!(rgba_to_i420(&src, w, h, SourceOrder::Bgra, &mut i420));

        let mut yuva = vec![0u8; w * h * 5 / 2];
        assert!(rgba_to_yuva420p(&src, w, h, SourceOrder::Bgra, &mut yuva));

        let color_len = w * h * 3 / 2;
        assert_eq!(&yuva[..color_len], &i420[..], "colour planes must match I420");

        // The alpha plane is a straight copy of the source alpha channel.
        for (i, dst) in yuva[color_len..].iter().enumerate() {
            assert_eq!(*dst, src[i * 4 + 3], "alpha mismatch at pixel {}", i);
        }
    }

    #[test]
    fn yuva_preserves_translucent_alpha() {
        let mut src = Vec::new();
        for _ in 0..16 * 16 {
            src.extend_from_slice(&[0, 0, 0, 0]); // fully transparent
        }
        let mut out = vec![0u8; 16 * 16 * 5 / 2];
        assert!(rgba_to_yuva420p(&src, 16, 16, SourceOrder::Rgba, &mut out));
        let color_len = 16 * 16 * 3 / 2;
        assert!(out[color_len..].iter().all(|a| *a == 0));
    }

    #[test]
    fn yuva_rejects_short_buffers_and_odd_dimensions() {
        let src = vec![0u8; 16 * 16 * 4];
        let mut short = vec![0u8; 16 * 16 * 3 / 2];
        assert!(!rgba_to_yuva420p(&src, 16, 16, SourceOrder::Bgra, &mut short));

        let mut out = vec![0u8; 15 * 16 * 5 / 2];
        assert!(!rgba_to_yuva420p(&src, 15, 16, SourceOrder::Bgra, &mut out));
    }

    #[test]
    #[ignore]
    fn bench_1080p_yuva_conversion() {
        let (w, h) = (1920usize, 1080usize);
        let src = vec![0x40u8; w * h * 4];
        let mut out = vec![0u8; w * h * 5 / 2];
        let start = std::time::Instant::now();
        let n = 20;
        for _ in 0..n {
            rgba_to_yuva420p(&src, w, h, SourceOrder::Bgra, &mut out);
        }
        let per_frame = start.elapsed().as_secs_f64() * 1000.0 / n as f64;
        println!("1080p RGBA -> YUVA420p: {:.2} ms/frame", per_frame);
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

    #[test]
    fn nv12_matches_i420_planes() {
        for &(w, h) in &[(16usize, 16usize), (34, 18), (66, 38)] {
            let mut src = Vec::with_capacity(w * h * 4);
            for y in 0..h {
                for x in 0..w {
                    let a = if (x + y) % 5 == 0 { 128 } else { 255 };
                    let r = ((x * 17 + y * 3) % 256) as u8;
                    let g = ((x * 5 + y * 23) % 256) as u8;
                    let b = ((x * 11 + y * 13) % 256) as u8;
                    src.extend_from_slice(&[
                        (b as u32 * a as u32 / 255) as u8,
                        (g as u32 * a as u32 / 255) as u8,
                        (r as u32 * a as u32 / 255) as u8,
                        a,
                    ]);
                }
            }

            for order in [SourceOrder::Bgra, SourceOrder::Rgba] {
                let mut i420 = vec![0u8; w * h * 3 / 2];
                let mut nv12 = vec![0u8; w * h * 3 / 2];
                assert!(rgba_to_i420(&src, w, h, order, &mut i420));
                assert!(rgba_to_nv12(&src, w, h, order, &mut nv12));

                let y_len = w * h;
                let c_len = (w / 2) * (h / 2);
                assert_eq!(&nv12[..y_len], &i420[..y_len], "Y plane mismatch");
                let u_plane = &i420[y_len..y_len + c_len];
                let v_plane = &i420[y_len + c_len..];
                let uv_plane = &nv12[y_len..];
                for i in 0..c_len {
                    assert_eq!(uv_plane[i * 2], u_plane[i], "U mismatch at {}", i);
                    assert_eq!(uv_plane[i * 2 + 1], v_plane[i], "V mismatch at {}", i);
                }
            }
        }
    }

    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    #[test]
    fn avx2_is_bit_identical_to_scalar() {
        if !std::is_x86_feature_detected!("avx2") {
            return;
        }
        let (w, h) = (1922usize, 108usize);
        let alphas = [0u8, 1, 64, 128, 254, 255];
        let mut src = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let a = if y < 60 && x < 1800 {
                    255
                } else {
                    alphas[(x + y * 3) % alphas.len()]
                };
                let r = if x < 16 {
                    255
                } else if x < 32 {
                    0
                } else {
                    ((x * 7 + y * 13) % 256) as u8
                };
                let g = if x >= 16 && x < 32 {
                    255
                } else {
                    ((x * 11 + y * 5) % 256) as u8
                };
                let b = if x >= 32 && x < 48 {
                    255
                } else {
                    ((x * 19 + y * 29) % 256) as u8
                };
                src.extend_from_slice(&[
                    (b as u32 * a as u32 / 255) as u8,
                    (g as u32 * a as u32 / 255) as u8,
                    (r as u32 * a as u32 / 255) as u8,
                    a,
                ]);
            }
        }

        let mut fast_out = vec![0u8; w * h * 3 / 2];
        let mut scalar_out = vec![0u8; w * h * 3 / 2];

        for &bgra in &[true, false] {
            for &nv12 in &[false, true] {
                fast_out.fill(0);
                scalar_out.fill(0);
                if bgra {
                    if nv12 {
                        assert!(unsafe { convert_avx2::<true, true>(&src, w, h, &mut fast_out) });
                        assert!(convert_scalar::<true, true>(&src, w, h, &mut scalar_out));
                    } else {
                        assert!(unsafe { convert_avx2::<true, false>(&src, w, h, &mut fast_out) });
                        assert!(convert_scalar::<true, false>(&src, w, h, &mut scalar_out));
                    }
                } else if nv12 {
                    assert!(unsafe { convert_avx2::<false, true>(&src, w, h, &mut fast_out) });
                    assert!(convert_scalar::<false, true>(&src, w, h, &mut scalar_out));
                } else {
                    assert!(unsafe { convert_avx2::<false, false>(&src, w, h, &mut fast_out) });
                    assert!(convert_scalar::<false, false>(&src, w, h, &mut scalar_out));
                }
                assert_eq!(
                    fast_out, scalar_out,
                    "AVX2 diverged from scalar for bgra={} nv12={}",
                    bgra, nv12
                );
            }
        }
    }
}
