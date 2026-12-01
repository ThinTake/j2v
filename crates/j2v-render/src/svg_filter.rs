use std::collections::HashMap;
use std::sync::Arc;

use skia_safe::{
    color_filters, image_filters, shaders, BlendMode, Canvas, Color, Color4f,
    ColorChannel as SkColorChannel, ColorFilter, ColorSpace, IPoint, ISize, ImageFilter,
    PictureRecorder, Point3, Rect, TileMode,
};
use usvg::filter::{
    ColorChannel, ColorInterpolation, ColorMatrixKind, CompositeOperator, EdgeMode, Filter, Input,
    Kind, LightSource, MorphologyOperator, TransferFunction,
};

fn non_zero_rect_to_skia(r: usvg::NonZeroRect) -> Rect {
    Rect::from_xywh(r.x(), r.y(), r.width(), r.height())
}

fn color_to_skia(c: usvg::Color, opacity: f32) -> Color {
    Color::from_argb(
        (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
        c.red,
        c.green,
        c.blue,
    )
}

fn color_to_skia4f(c: usvg::Color, opacity: f32) -> Color4f {
    Color4f::new(
        c.red as f32 / 255.0,
        c.green as f32 / 255.0,
        c.blue as f32 / 255.0,
        opacity.clamp(0.0, 1.0),
    )
}

fn source_alpha_filter() -> Option<ImageFilter> {
    let cf = color_filters::blend(Color::BLACK, BlendMode::SrcIn)?;
    image_filters::color_filter(cf, None, None)
}

fn resolve_input(
    input: &Input,
    results: &HashMap<String, (ImageFilter, Rect)>,
    default_region: Rect,
) -> (Option<ImageFilter>, Rect) {
    match input {
        Input::SourceGraphic => (None, default_region),
        Input::SourceAlpha => (source_alpha_filter(), default_region),
        Input::Reference(name) => match results.get(name) {
            Some((filter, rect)) => (Some(filter.clone()), *rect),
            None => (None, default_region),
        },
    }
}

fn wrap_color_space(
    filter: Option<ImageFilter>,
    interp: ColorInterpolation,
    crop: &Rect,
) -> Option<ImageFilter> {
    let filter = filter?;
    if interp == ColorInterpolation::LinearRGB {
        let to_srgb = color_filters::linear_to_srgb_gamma();
        image_filters::color_filter(to_srgb, filter, crop)
    } else {
        Some(filter)
    }
}

fn resolve_input_in_space(
    input: &Input,
    interp: ColorInterpolation,
    results: &HashMap<String, (ImageFilter, Rect)>,
    default_region: Rect,
) -> (Option<ImageFilter>, Rect) {
    let (resolved, rect) = resolve_input(input, results, default_region);
    if interp == ColorInterpolation::LinearRGB {
        let to_linear = color_filters::srgb_to_linear_gamma();
        (image_filters::color_filter(to_linear, resolved, None), rect)
    } else {
        (resolved, rect)
    }
}

fn build_transfer_table(func: &TransferFunction) -> Option<[u8; 256]> {
    let mut table = [0u8; 256];
    match func {
        TransferFunction::Identity => return None,
        TransferFunction::Table(vals) => {
            if vals.is_empty() {
                return None;
            }
            let n = vals.len();
            for (i, slot) in table.iter_mut().enumerate() {
                let c = i as f32 / 255.0;
                let out = if n == 1 {
                    vals[0]
                } else if c >= 1.0 {
                    vals[n - 1]
                } else {
                    let scaled = c * (n - 1) as f32;
                    let k = (scaled.floor() as usize).min(n - 2);
                    let frac = scaled - k as f32;
                    vals[k] + frac * (vals[k + 1] - vals[k])
                };
                *slot = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        TransferFunction::Discrete(vals) => {
            if vals.is_empty() {
                return None;
            }
            let n = vals.len();
            for (i, slot) in table.iter_mut().enumerate() {
                let c = i as f32 / 255.0;
                let k = if c >= 1.0 {
                    n - 1
                } else {
                    ((c * n as f32).floor() as usize).min(n - 1)
                };
                *slot = (vals[k].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        TransferFunction::Linear { slope, intercept } => {
            for (i, slot) in table.iter_mut().enumerate() {
                let c = i as f32 / 255.0;
                *slot = ((slope * c + intercept).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        TransferFunction::Gamma {
            amplitude,
            exponent,
            offset,
        } => {
            for (i, slot) in table.iter_mut().enumerate() {
                let c = i as f32 / 255.0;
                let out = amplitude * c.powf(*exponent) + offset;
                *slot = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    Some(table)
}

fn color_channel_to_skia(ch: ColorChannel) -> SkColorChannel {
    match ch {
        ColorChannel::R => SkColorChannel::R,
        ColorChannel::G => SkColorChannel::G,
        ColorChannel::B => SkColorChannel::B,
        ColorChannel::A => SkColorChannel::A,
    }
}

fn distant_light_dir(azimuth_deg: f32, elevation_deg: f32) -> Point3 {
    let az = azimuth_deg.to_radians();
    let el = elevation_deg.to_radians();
    Point3::new(el.cos() * az.cos(), el.cos() * az.sin(), el.sin())
}

fn color_matrix_filter(kind: &ColorMatrixKind) -> ColorFilter {
    match kind {
        ColorMatrixKind::Matrix(vals) => {
            let mut m = [0.0f32; 20];
            for (dst, src) in m.iter_mut().zip(vals.iter()) {
                *dst = *src;
            }
            color_filters::matrix_row_major(&m, None)
        }
        ColorMatrixKind::Saturate(s) => {
            let s = s.get();
            let m = [
                0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s, 0.0, 0.0,
                0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s, 0.0, 0.0,
                0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s, 0.0, 0.0,
                0.0,               0.0,               0.0,               1.0, 0.0,
            ];
            color_filters::matrix_row_major(&m, None)
        }
        ColorMatrixKind::HueRotate(deg) => {
            let rad = deg.to_radians();
            let cos_a = rad.cos();
            let sin_a = rad.sin();
            let m = [
                0.213 + 0.787 * cos_a - 0.213 * sin_a,
                0.715 - 0.715 * cos_a - 0.715 * sin_a,
                0.072 - 0.072 * cos_a + 0.928 * sin_a,
                0.0,
                0.0,
                0.213 - 0.213 * cos_a + 0.143 * sin_a,
                0.715 + 0.285 * cos_a + 0.140 * sin_a,
                0.072 - 0.072 * cos_a - 0.283 * sin_a,
                0.0,
                0.0,
                0.213 - 0.213 * cos_a - 0.787 * sin_a,
                0.715 - 0.715 * cos_a + 0.715 * sin_a,
                0.072 + 0.928 * cos_a + 0.072 * sin_a,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
            ];
            color_filters::matrix_row_major(&m, None)
        }
        ColorMatrixKind::LuminanceToAlpha => skia_safe::luma_color_filter::new(),
    }
}

fn build_single_filter<F>(filter: &Filter, render_group: &F) -> Option<ImageFilter>
where
    F: Fn(&Canvas, &usvg::Group),
{
    let filter_rect = non_zero_rect_to_skia(filter.rect());
    if filter.primitives().is_empty() {
        return Some(image_filters::empty());
    }

    let mut results: HashMap<String, (ImageFilter, Rect)> = HashMap::new();
    let mut last_filter: Option<ImageFilter> = None;

    for prim in filter.primitives() {
        let crop = non_zero_rect_to_skia(prim.rect());
        let interp = prim.color_interpolation();

        let built: Option<ImageFilter> = match prim.kind() {
            Kind::Flood(fe) => {
                let col = color_to_skia4f(fe.color(), fe.opacity().get());
                let shader = shaders::color_in_space(col, ColorSpace::new_srgb());
                image_filters::shader(shader, &crop)
            }
            Kind::GaussianBlur(fe) => {
                let (input, _) = resolve_input_in_space(fe.input(), interp, &results, filter_rect);
                let blurred = image_filters::blur(
                    (fe.std_dev_x().get(), fe.std_dev_y().get()),
                    TileMode::Decal,
                    input,
                    &crop,
                );
                wrap_color_space(blurred, interp, &crop)
            }
            Kind::DropShadow(fe) => {
                let (input, _) = resolve_input(fe.input(), &results, filter_rect);
                let col = color_to_skia4f(fe.color(), fe.opacity().get());
                image_filters::drop_shadow(
                    (fe.dx(), fe.dy()),
                    (fe.std_dev_x().get(), fe.std_dev_y().get()),
                    col,
                    Some(ColorSpace::new_srgb()),
                    input,
                    &crop,
                )
            }
            Kind::Offset(fe) => {
                let (input, _) = resolve_input(fe.input(), &results, filter_rect);
                image_filters::offset((fe.dx(), fe.dy()), input, &crop)
            }
            Kind::Blend(fe) => {
                let (in1, _) = resolve_input_in_space(fe.input1(), interp, &results, filter_rect);
                let (in2, _) = resolve_input_in_space(fe.input2(), interp, &results, filter_rect);
                let blended = image_filters::blend(
                    super::svg::convert_blend_mode(fe.mode()),
                    in2,
                    in1,
                    &crop,
                );
                wrap_color_space(blended, interp, &crop)
            }
            Kind::Composite(fe) => {
                let (in1, _) = resolve_input_in_space(fe.input1(), interp, &results, filter_rect);
                let (in2, _) = resolve_input_in_space(fe.input2(), interp, &results, filter_rect);
                let composited = match fe.operator() {
                    CompositeOperator::Over => {
                        image_filters::blend(BlendMode::SrcOver, in2, in1, &crop)
                    }
                    CompositeOperator::In => {
                        image_filters::blend(BlendMode::SrcIn, in2, in1, &crop)
                    }
                    CompositeOperator::Out => {
                        image_filters::blend(BlendMode::SrcOut, in2, in1, &crop)
                    }
                    CompositeOperator::Atop => {
                        image_filters::blend(BlendMode::SrcATop, in2, in1, &crop)
                    }
                    CompositeOperator::Xor => {
                        image_filters::blend(BlendMode::Xor, in2, in1, &crop)
                    }
                    CompositeOperator::Arithmetic { k1, k2, k3, k4 } => {
                        image_filters::arithmetic(k1, k2, k3, k4, true, in2, in1, &crop)
                    }
                };
                wrap_color_space(composited, interp, &crop)
            }
            Kind::Merge(fe) => {
                let inputs: Vec<Option<ImageFilter>> = fe
                    .inputs()
                    .iter()
                    .map(|i| resolve_input_in_space(i, interp, &results, filter_rect).0)
                    .collect();
                let merged = image_filters::merge(inputs, &crop);
                wrap_color_space(merged, interp, &crop)
            }
            Kind::ColorMatrix(fe) => {
                let (input, _) = resolve_input_in_space(fe.input(), interp, &results, filter_rect);
                let cf = color_matrix_filter(fe.kind());
                let filtered = image_filters::color_filter(cf, input, &crop);
                wrap_color_space(filtered, interp, &crop)
            }
            Kind::ComponentTransfer(fe) => {
                let (input, _) = resolve_input_in_space(fe.input(), interp, &results, filter_rect);
                let tr = build_transfer_table(fe.func_r());
                let tg = build_transfer_table(fe.func_g());
                let tb = build_transfer_table(fe.func_b());
                let ta = build_transfer_table(fe.func_a());
                let filtered = color_filters::table_argb(
                    ta.as_ref(),
                    tr.as_ref(),
                    tg.as_ref(),
                    tb.as_ref(),
                )
                .and_then(|cf| image_filters::color_filter(cf, input, &crop));
                wrap_color_space(filtered, interp, &crop)
            }
            Kind::Morphology(fe) => {
                let (input, _) = resolve_input(fe.input(), &results, filter_rect);
                let radii = (fe.radius_x().get(), fe.radius_y().get());
                match fe.operator() {
                    MorphologyOperator::Dilate => image_filters::dilate(radii, input, &crop),
                    MorphologyOperator::Erode => image_filters::erode(radii, input, &crop),
                }
            }
            Kind::ConvolveMatrix(fe) => {
                let (input, _) = resolve_input_in_space(fe.input(), interp, &results, filter_rect);
                let mat = fe.matrix();
                let size = ISize::new(mat.columns() as i32, mat.rows() as i32);
                let offset = IPoint::new(mat.target_x() as i32, mat.target_y() as i32);
                let tile_mode = match fe.edge_mode() {
                    EdgeMode::None => TileMode::Decal,
                    EdgeMode::Duplicate => TileMode::Clamp,
                    EdgeMode::Wrap => TileMode::Repeat,
                };
                let conv = image_filters::matrix_convolution(
                    size,
                    mat.data(),
                    1.0 / fe.divisor().get(),
                    fe.bias(),
                    offset,
                    tile_mode,
                    !fe.preserve_alpha(),
                    input,
                    &crop,
                );
                wrap_color_space(conv, interp, &crop)
            }
            Kind::DisplacementMap(fe) => {
                let (color_in, _) = resolve_input(fe.input1(), &results, filter_rect);
                let (disp_in, _) = resolve_input(fe.input2(), &results, filter_rect);
                image_filters::displacement_map(
                    (
                        color_channel_to_skia(fe.x_channel_selector()),
                        color_channel_to_skia(fe.y_channel_selector()),
                    ),
                    fe.scale(),
                    disp_in,
                    color_in,
                    &crop,
                )
            }
            Kind::Tile(fe) => {
                let (input, src_rect) = resolve_input(fe.input(), &results, filter_rect);
                image_filters::tile(src_rect, crop, input)
            }
            Kind::Turbulence(fe) => {
                let tile_size = if fe.stitch_tiles() {
                    Some(ISize::new(
                        crop.width().round().max(1.0) as i32,
                        crop.height().round().max(1.0) as i32,
                    ))
                } else {
                    None
                };
                let freq = (fe.base_frequency_x().get(), fe.base_frequency_y().get());
                let shader = match fe.kind() {
                    usvg::filter::TurbulenceKind::FractalNoise => shaders::fractal_noise(
                        freq,
                        fe.num_octaves() as usize,
                        fe.seed() as f32,
                        tile_size,
                    ),
                    usvg::filter::TurbulenceKind::Turbulence => shaders::turbulence(
                        freq,
                        fe.num_octaves() as usize,
                        fe.seed() as f32,
                        tile_size,
                    ),
                };
                shader.and_then(|s| image_filters::shader(s, &crop))
            }
            Kind::Image(fe) => {
                let mut recorder = PictureRecorder::new();
                let rec_canvas = recorder.begin_recording(crop, false);
                render_group(rec_canvas, fe.root());
                recorder
                    .finish_recording_as_picture(None)
                    .and_then(|pic| image_filters::picture(pic, &crop))
            }
            Kind::DiffuseLighting(fe) => {
                let (input, _) = resolve_input(fe.input(), &results, filter_rect);
                let col = color_to_skia(fe.lighting_color(), 1.0);
                let ss = fe.surface_scale();
                let kd = fe.diffuse_constant();
                match fe.light_source() {
                    LightSource::DistantLight(l) => image_filters::distant_lit_diffuse(
                        distant_light_dir(l.azimuth, l.elevation),
                        col,
                        ss,
                        kd,
                        input,
                        &crop,
                    ),
                    LightSource::PointLight(l) => image_filters::point_lit_diffuse(
                        Point3::new(l.x, l.y, l.z),
                        col,
                        ss,
                        kd,
                        input,
                        &crop,
                    ),
                    LightSource::SpotLight(l) => {
                        let cutoff = l.limiting_cone_angle.unwrap_or(180.0).clamp(0.0, 180.0);
                        image_filters::spot_lit_diffuse(
                            Point3::new(l.x, l.y, l.z),
                            Point3::new(l.points_at_x, l.points_at_y, l.points_at_z),
                            l.specular_exponent.get(),
                            cutoff,
                            col,
                            ss,
                            kd,
                            input,
                            &crop,
                        )
                    }
                }
            }
            Kind::SpecularLighting(fe) => {
                let (input, _) = resolve_input(fe.input(), &results, filter_rect);
                let col = color_to_skia(fe.lighting_color(), 1.0);
                let ss = fe.surface_scale();
                let ks = fe.specular_constant();
                let shininess = fe.specular_exponent();
                match fe.light_source() {
                    LightSource::DistantLight(l) => image_filters::distant_lit_specular(
                        distant_light_dir(l.azimuth, l.elevation),
                        col,
                        ss,
                        ks,
                        shininess,
                        input,
                        &crop,
                    ),
                    LightSource::PointLight(l) => image_filters::point_lit_specular(
                        Point3::new(l.x, l.y, l.z),
                        col,
                        ss,
                        ks,
                        shininess,
                        input,
                        &crop,
                    ),
                    LightSource::SpotLight(l) => {
                        let cutoff = l.limiting_cone_angle.unwrap_or(180.0).clamp(0.0, 180.0);
                        image_filters::spot_lit_specular(
                            Point3::new(l.x, l.y, l.z),
                            Point3::new(l.points_at_x, l.points_at_y, l.points_at_z),
                            l.specular_exponent.get(),
                            cutoff,
                            col,
                            ss,
                            ks,
                            shininess,
                            input,
                            &crop,
                        )
                    }
                }
            }
        };

        if let Some(f) = built {
            results.insert(prim.result().to_string(), (f.clone(), crop));
            last_filter = Some(f);
        }
    }

    last_filter.and_then(|f| image_filters::crop(filter_rect, TileMode::Decal, f))
}

/// Compiles a chain of `usvg::filter::Filter`s into a single Skia `ImageFilter`.
pub(crate) fn build_image_filter<F>(filters: &[Arc<Filter>], render_group: F) -> Option<ImageFilter>
where
    F: Fn(&Canvas, &usvg::Group),
{
    let mut composed: Option<ImageFilter> = None;
    for filter in filters {
        if let Some(next) = build_single_filter(filter, &render_group) {
            composed = match composed {
                Some(prev) => image_filters::compose(next, prev),
                None => Some(next),
            };
        }
    }
    composed
}
