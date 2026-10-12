use j2v_types::style::ObjectFit;
use skia_safe::{Canvas, Image, Paint, Rect};

pub fn render_image(
    canvas: &Canvas,
    image: &Image,
    dest_rect: Rect,
    object_fit: ObjectFit,
) {
    let img_w = image.width() as f32;
    let img_h = image.height() as f32;
    let box_w = dest_rect.width();
    let box_h = dest_rect.height();

    if img_w <= 0.0 || img_h <= 0.0 || box_w <= 0.0 || box_h <= 0.0 {
        return;
    }

    let (src_rect, target_rect) = match object_fit {
        ObjectFit::Fill => (
            Rect::from_xywh(0.0, 0.0, img_w, img_h),
            dest_rect,
        ),
        ObjectFit::Contain => {
            let scale = (box_w / img_w).min(box_h / img_h);
            let w = img_w * scale;
            let h = img_h * scale;
            let x = dest_rect.left() + (box_w - w) / 2.0;
            let y = dest_rect.top() + (box_h - h) / 2.0;
            (
                Rect::from_xywh(0.0, 0.0, img_w, img_h),
                Rect::from_xywh(x, y, w, h),
            )
        }
        ObjectFit::Cover => {
            let scale = (box_w / img_w).max(box_h / img_h);
            let visible_src_w = box_w / scale;
            let visible_src_h = box_h / scale;
            let sx = (img_w - visible_src_w) / 2.0;
            let sy = (img_h - visible_src_h) / 2.0;
            (
                Rect::from_xywh(sx, sy, visible_src_w, visible_src_h),
                dest_rect,
            )
        }
        ObjectFit::None => {
            let w = img_w.min(box_w);
            let h = img_h.min(box_h);
            (
                Rect::from_xywh(0.0, 0.0, w, h),
                Rect::from_xywh(dest_rect.left(), dest_rect.top(), w, h),
            )
        }
    };

    let paint = Paint::default();
    canvas.draw_image_rect(
        image,
        Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
        target_rect,
        &paint,
    );
}
