use skia_safe::{Path, PathBuilder, PathFillType, Point, RRect, Rect};

/// Parses a CSS `clip-path` string and generates a Skia `Path` positioned relative
/// to the given element's bounding rectangle `rect`.
///
/// Supported shapes:
/// - `circle([<radius>] [at <position>])`
/// - `ellipse([<rx> <ry>] [at <position>])`
/// - `polygon([<fill-rule>,] <x1> <y1>, <x2> <y2>, ...)`
/// - `inset(<top> [<right> <bottom> <left>] [round <radius>])`
/// - `path([<fill-rule>,] "<svg-path-data>")`
pub fn parse_clip_path(input: &str, rect: Rect) -> Option<Path> {
    let s = input.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("none") {
        return None;
    }

    if s.starts_with("circle(") && s.ends_with(')') {
        parse_circle(&s[7..s.len() - 1].trim(), rect)
    } else if s.starts_with("ellipse(") && s.ends_with(')') {
        parse_ellipse(&s[8..s.len() - 1].trim(), rect)
    } else if s.starts_with("polygon(") && s.ends_with(')') {
        parse_polygon(&s[8..s.len() - 1].trim(), rect)
    } else if s.starts_with("inset(") && s.ends_with(')') {
        parse_inset(&s[6..s.len() - 1].trim(), rect)
    } else if s.starts_with("path(") && s.ends_with(')') {
        parse_svg_path(&s[5..s.len() - 1].trim(), rect)
    } else {
        None
    }
}

/// Parses `circle([<shape-radius>] [at <position>])`
fn parse_circle(inner: &str, rect: Rect) -> Option<Path> {
    let w = rect.width();
    let h = rect.height();
    let diag = ((w * w + h * h) * 0.5).sqrt();

    let mut radius = (w.min(h) * 0.5).max(0.0); // Default: closest-side
    let mut cx = rect.left() + w * 0.5;
    let mut cy = rect.top() + h * 0.5;

    if !inner.is_empty() {
        let (radius_part, pos_part) = if let Some(at_idx) = inner.find("at ") {
            (&inner[..at_idx].trim(), Some(&inner[at_idx + 3..].trim()))
        } else {
            (&inner.trim(), None)
        };

        if !radius_part.is_empty() {
            if radius_part.eq_ignore_ascii_case("closest-side") {
                radius = w.min(h) * 0.5;
            } else if radius_part.eq_ignore_ascii_case("farthest-side") {
                radius = w.max(h) * 0.5;
            } else if let Some(r) = parse_length_or_pct(radius_part, diag) {
                radius = r;
            }
        }

        if let Some(pos_str) = pos_part {
            let (px, py) = parse_position_coords(pos_str, rect);
            cx = px;
            cy = py;
        }
    }

    let mut builder = PathBuilder::new();
    builder.add_circle((cx, cy), radius, None);
    Some(builder.detach())
}

/// Parses `ellipse([<rx> <ry>] [at <position>])`
fn parse_ellipse(inner: &str, rect: Rect) -> Option<Path> {
    let w = rect.width();
    let h = rect.height();

    let mut rx = w * 0.5;
    let mut ry = h * 0.5;
    let mut cx = rect.left() + rx;
    let mut cy = rect.top() + ry;

    if !inner.is_empty() {
        let (radii_part, pos_part) = if let Some(at_idx) = inner.find("at ") {
            (&inner[..at_idx].trim(), Some(&inner[at_idx + 3..].trim()))
        } else {
            (&inner.trim(), None)
        };

        if !radii_part.is_empty() {
            let parts: Vec<&str> = radii_part.split_whitespace().collect();
            if parts.len() >= 2 {
                if let Some(r) = parse_length_or_pct(parts[0], w) {
                    rx = r;
                }
                if let Some(r) = parse_length_or_pct(parts[1], h) {
                    ry = r;
                }
            } else if parts.len() == 1 {
                if let Some(r) = parse_length_or_pct(parts[0], w.min(h)) {
                    rx = r;
                    ry = r;
                }
            }
        }

        if let Some(pos_str) = pos_part {
            let (px, py) = parse_position_coords(pos_str, rect);
            cx = px;
            cy = py;
        }
    }

    let oval_rect = Rect::from_xywh(cx - rx, cy - ry, 2.0 * rx, 2.0 * ry);
    let mut builder = PathBuilder::new();
    builder.add_oval(oval_rect, None, None);
    Some(builder.detach())
}

/// Parses `polygon([<fill-rule>,] <x1> <y1>, <x2> <y2>, ...)`
fn parse_polygon(inner: &str, rect: Rect) -> Option<Path> {
    let w = rect.width();
    let h = rect.height();

    let mut raw_points: Vec<&str> = inner.split(',').map(|s| s.trim()).collect();
    if raw_points.is_empty() {
        return None;
    }

    let mut fill_type = PathFillType::Winding;
    let first = raw_points[0].to_lowercase();
    if first == "evenodd" {
        fill_type = PathFillType::EvenOdd;
        raw_points.remove(0);
    } else if first == "nonzero" {
        fill_type = PathFillType::Winding;
        raw_points.remove(0);
    }

    let mut pts: Vec<Point> = Vec::with_capacity(raw_points.len());
    for pt_str in raw_points {
        let coords: Vec<&str> = pt_str.split_whitespace().collect();
        if coords.len() != 2 {
            continue;
        }
        let x = parse_length_or_pct(coords[0], w)?;
        let y = parse_length_or_pct(coords[1], h)?;
        pts.push(Point::new(rect.left() + x, rect.top() + y));
    }

    if pts.len() < 3 {
        return None;
    }

    let mut builder = PathBuilder::new();
    builder.set_fill_type(fill_type);
    builder.add_polygon(&pts, true);
    Some(builder.detach())
}

/// Parses `inset(<top> [<right> <bottom> <left>] [round <radius>])`
fn parse_inset(inner: &str, rect: Rect) -> Option<Path> {
    let w = rect.width();
    let h = rect.height();

    let (insets_part, round_part) = if let Some(round_idx) = inner.find("round ") {
        (&inner[..round_idx].trim(), Some(&inner[round_idx + 6..].trim()))
    } else {
        (&inner.trim(), None)
    };

    let tokens: Vec<&str> = insets_part.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }

    let (top, right, bottom, left) = match tokens.len() {
        1 => {
            let v = parse_length_or_pct(tokens[0], h.min(w))?;
            (v, v, v, v)
        }
        2 => {
            let tb = parse_length_or_pct(tokens[0], h)?;
            let lr = parse_length_or_pct(tokens[1], w)?;
            (tb, lr, tb, lr)
        }
        3 => {
            let t = parse_length_or_pct(tokens[0], h)?;
            let lr = parse_length_or_pct(tokens[1], w)?;
            let b = parse_length_or_pct(tokens[2], h)?;
            (t, lr, b, lr)
        }
        _ => {
            let t = parse_length_or_pct(tokens[0], h)?;
            let r = parse_length_or_pct(tokens[1], w)?;
            let b = parse_length_or_pct(tokens[2], h)?;
            let l = parse_length_or_pct(tokens[3], w)?;
            (t, r, b, l)
        }
    };

    let inset_rect = Rect::from_xywh(
        rect.left() + left,
        rect.top() + top,
        (w - left - right).max(0.0),
        (h - top - bottom).max(0.0),
    );

    let mut builder = PathBuilder::new();
    if let Some(r_str) = round_part {
        let r_val = parse_length_or_pct(r_str, w.min(h)).unwrap_or(0.0);
        if r_val > 0.0 {
            let rrect = RRect::new_rect_xy(inset_rect, r_val, r_val);
            builder.add_rrect(rrect, None, None);
            return Some(builder.detach());
        }
    }

    builder.add_rect(inset_rect, None, None);
    Some(builder.detach())
}

/// Parses `path([<fill-rule>,] "<svg-path-data>")`
fn parse_svg_path(inner: &str, rect: Rect) -> Option<Path> {
    let clean = inner.trim().trim_matches('\'').trim_matches('"');
    let mut fill_type = PathFillType::Winding;
    let svg_d = if let Some(comma_idx) = clean.find(',') {
        let prefix = clean[..comma_idx].trim().to_lowercase();
        if prefix == "evenodd" {
            fill_type = PathFillType::EvenOdd;
            clean[comma_idx + 1..].trim().trim_matches('\'').trim_matches('"')
        } else if prefix == "nonzero" {
            fill_type = PathFillType::Winding;
            clean[comma_idx + 1..].trim().trim_matches('\'').trim_matches('"')
        } else {
            clean
        }
    } else {
        clean
    };

    let mut path = Path::from_svg(svg_d)?;
    path.set_fill_type(fill_type);

    // Offset relative to element origin if rect.left != 0 or rect.top != 0
    if rect.left() != 0.0 || rect.top() != 0.0 {
        path = path.with_offset((rect.left(), rect.top()));
    }

    Some(path)
}

fn parse_length_or_pct(token: &str, basis: f32) -> Option<f32> {
    let t = token.trim();
    if t.ends_with('%') {
        let pct = t.trim_end_matches('%').trim().parse::<f32>().ok()?;
        Some((pct / 100.0) * basis)
    } else if t.ends_with("px") {
        t.trim_end_matches("px").trim().parse::<f32>().ok()
    } else {
        t.parse::<f32>().ok()
    }
}

fn parse_position_coords(pos_str: &str, rect: Rect) -> (f32, f32) {
    let w = rect.width();
    let h = rect.height();
    let tokens: Vec<&str> = pos_str.split_whitespace().collect();

    let mut cx = rect.left() + w * 0.5;
    let mut cy = rect.top() + h * 0.5;

    if tokens.len() >= 2 {
        if let Some(x) = parse_coord(tokens[0], w, rect.left(), true) {
            cx = x;
        }
        if let Some(y) = parse_coord(tokens[1], h, rect.top(), false) {
            cy = y;
        }
    } else if tokens.len() == 1 {
        match tokens[0] {
            "center" => {
                cx = rect.left() + w * 0.5;
                cy = rect.top() + h * 0.5;
            }
            "top" => {
                cy = rect.top();
            }
            "bottom" => {
                cy = rect.bottom();
            }
            "left" => {
                cx = rect.left();
            }
            "right" => {
                cx = rect.right();
            }
            other => {
                if let Some(x) = parse_coord(other, w, rect.left(), true) {
                    cx = x;
                }
            }
        }
    }

    (cx, cy)
}

fn parse_coord(token: &str, size: f32, origin: f32, is_x: bool) -> Option<f32> {
    match token {
        "center" => Some(origin + size * 0.5),
        "left" => if is_x { Some(origin) } else { None },
        "right" => if is_x { Some(origin + size) } else { None },
        "top" => if !is_x { Some(origin) } else { None },
        "bottom" => if !is_x { Some(origin + size) } else { None },
        _ => parse_length_or_pct(token, size).map(|val| origin + val),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_circle_clip() {
        let rect = Rect::from_wh(200.0, 200.0);
        let path = parse_clip_path("circle(50% at 50% 50%)", rect).unwrap();
        let b = path.bounds();
        assert_eq!(b.left(), 0.0);
        assert_eq!(b.right(), 200.0);
        assert_eq!(b.top(), 0.0);
        assert_eq!(b.bottom(), 200.0);
    }

    #[test]
    fn test_parse_ellipse_clip() {
        let rect = Rect::from_wh(200.0, 100.0);
        let path = parse_clip_path("ellipse(50% 50% at center)", rect).unwrap();
        let b = path.bounds();
        assert_eq!(b.left(), 0.0);
        assert_eq!(b.right(), 200.0);
        assert_eq!(b.top(), 0.0);
        assert_eq!(b.bottom(), 100.0);
    }

    #[test]
    fn test_parse_polygon_diamond() {
        let rect = Rect::from_wh(100.0, 100.0);
        let path = parse_clip_path("polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)", rect).unwrap();
        assert!(!path.is_empty());
        let b = path.bounds();
        assert_eq!(b.left(), 0.0);
        assert_eq!(b.right(), 100.0);
        assert_eq!(b.top(), 0.0);
        assert_eq!(b.bottom(), 100.0);
    }

    #[test]
    fn test_parse_inset_clip() {
        let rect = Rect::from_wh(200.0, 100.0);
        let path = parse_clip_path("inset(10px 20px round 5px)", rect).unwrap();
        let b = path.bounds();
        assert_eq!(b.left(), 20.0);
        assert_eq!(b.top(), 10.0);
        assert_eq!(b.right(), 180.0);
        assert_eq!(b.bottom(), 90.0);
    }

    #[test]
    fn test_parse_svg_path_clip() {
        let rect = Rect::from_wh(100.0, 100.0);
        let path = parse_clip_path("path('M 0 0 L 100 0 L 100 100 Z')", rect).unwrap();
        assert!(!path.is_empty());
    }
}
