//! Test-only CSSOM serializer for the WPT per-property harness.
//!
//! Canonical CSSOM formatting lives here (and only here) so production
//! `Style` serde output is never bent to satisfy browser computed-value
//! strings. Covers every property in
//! `j2v_types::validator::fuzzy::KNOWN_CSS_PROPERTIES`: explicit typed
//! arms for lengths / colors / enums / numbers / strings, logical
//! properties mapped to their physical LTR counterparts, plus a generic
//! serde fallback so a newly added `Style` field still serializes
//! instead of silently returning `None`.

use j2v_types::style::{
    AspectRatio, BorderStyle, Display, GridPlacementValue, GridTemplateAreasValue, Perspective,
};
use j2v_types::values::{BoxEdges, Color, LengthPercentage, LengthPercentageAuto};
use j2v_types::Style;
use serde::Serialize;

fn fmt_num(v: f32) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let rounded = (v * 10000.0).round() / 10000.0;
    if (rounded - rounded.round()).abs() < 1e-4 {
        format!("{}", rounded.round() as i64)
    } else {
        let s = format!("{rounded:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn fmt_lp(v: &LengthPercentage) -> String {
    match v {
        LengthPercentage::Points(p) => format!("{}px", fmt_num(*p)),
        LengthPercentage::Percent(p) => format!("{}%", fmt_num(p * 100.0)),
        LengthPercentage::Relative(rel) => rel.to_string(),
        LengthPercentage::Calc(calc) => calc.to_css_string(),
    }
}

fn fmt_lpa(v: &LengthPercentageAuto) -> String {
    match v {
        LengthPercentageAuto::Auto => "auto".to_string(),
        LengthPercentageAuto::Points(p) => format!("{}px", fmt_num(*p)),
        LengthPercentageAuto::Percent(p) => format!("{}%", fmt_num(p * 100.0)),
        LengthPercentageAuto::Relative(rel) => rel.to_string(),
        LengthPercentageAuto::Calc(calc) => calc.to_css_string(),
    }
}

fn fmt_color(c: Color) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    if (c.a - 1.0).abs() < 0.001 {
        format!("rgb({r}, {g}, {b})")
    } else {
        format!("rgba({r}, {g}, {b}, {})", fmt_num(c.a))
    }
}

fn camel_to_kebab(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        match ch {
            '_' | ' ' => out.push('-'),
            'A'..='Z' => {
                if i > 0 && !out.ends_with('-') {
                    out.push('-');
                }
                out.push(ch.to_ascii_lowercase());
            }
            _ => out.push(ch.to_ascii_lowercase()),
        }
    }
    out
}

fn enum_css<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => camel_to_kebab(&s),
        Ok(other) => value_to_css(&other).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

fn opt_lp(v: &Option<LengthPercentage>) -> Option<String> {
    v.as_ref().map(fmt_lp)
}

fn opt_lpa(v: &Option<LengthPercentageAuto>) -> Option<String> {
    v.as_ref().map(fmt_lpa)
}

fn opt_color(v: &Option<Color>) -> Option<String> {
    v.as_ref().map(|c| fmt_color(*c))
}

/// `border-color` shorthand synthesized from the four side colors with
/// CSSOM 4→3→2→1 collapse.
fn border_color_css(style: &Style) -> Option<String> {
    let sides = [
        style.border_top_color,
        style.border_right_color,
        style.border_bottom_color,
        style.border_left_color,
    ];
    if sides.iter().all(|s| s.is_some()) {
        let fmt: Vec<String> = sides.iter().map(|s| fmt_color(s.unwrap())).collect();
        let collapsed = if fmt[0] == fmt[1] && fmt[1] == fmt[2] && fmt[2] == fmt[3] {
            fmt[0].clone()
        } else if fmt[0] == fmt[2] && fmt[1] == fmt[3] {
            format!("{} {}", fmt[0], fmt[1])
        } else if fmt[1] == fmt[3] {
            format!("{} {} {}", fmt[0], fmt[1], fmt[2])
        } else {
            fmt.join(" ")
        };
        Some(collapsed)
    } else {
        opt_color(&style.border_color)
    }
}

fn opt_str(v: &Option<String>) -> Option<String> {
    v.clone()
}

/// `flex-flow` shorthand synthesized from its longhands (omitted
/// component is the initial: `row` is dropped unless `nowrap` needs it).
fn flex_flow_css(style: &Style) -> Option<String> {
    if style.flex_direction.is_none() && style.flex_wrap.is_none() {
        return None;
    }
    let dir = style.flex_direction.unwrap_or(j2v_types::style::FlexDirection::Row);
    let wrap = style.flex_wrap.unwrap_or(j2v_types::style::FlexWrap::Nowrap);
    let dir_css = match dir {
        j2v_types::style::FlexDirection::Row => "row",
        j2v_types::style::FlexDirection::Column => "column",
        j2v_types::style::FlexDirection::RowReverse => "row-reverse",
        j2v_types::style::FlexDirection::ColumnReverse => "column-reverse",
    };
    let wrap_css = match wrap {
        j2v_types::style::FlexWrap::Nowrap => "nowrap",
        j2v_types::style::FlexWrap::Wrap => "wrap",
        j2v_types::style::FlexWrap::WrapReverse => "wrap-reverse",
    };
    let parts: Vec<&str> = match (dir_css, wrap_css) {
        ("row", "nowrap") => vec!["row"],
        (_, "nowrap") => vec![dir_css],
        ("row", _) => vec![wrap_css],
        _ => vec![dir_css, wrap_css],
    };
    Some(parts.join(" "))
}

/// One alignment part for `place-*` synthesis: recorded raw forms win
/// (with the `legacy` expansion place-items uses), typed values map
/// flex keywords to flow keywords like CSSOM computed serialization.
fn place_part_css(style: &Style, prop: &str) -> Option<String> {
    let nk = norm_key(prop);
    for (k, v) in &style.raw_css_decls {
        if norm_key(k) == nk {
            let raw = align_raw_css(v, prop);
            if prop == "justify-items" && raw == "normal" && v.trim().eq_ignore_ascii_case("legacy") {
                return Some("legacy center".to_string());
            }
            return Some(raw);
        }
    }
    let typed = format_computed_property(style, prop)?;
    let mapped: Vec<String> = typed
        .split_whitespace()
        .map(|t| match t {
            "flex-start" => "flow-start".to_string(),
            "flex-end" => "flow-end".to_string(),
            other => other.to_string(),
        })
        .collect();
    Some(mapped.join(" "))
}

fn place_css(
    style: &Style,
    align_prop: &str,
    justify_prop: &str,
    align_initial: &str,
    justify_initial: &str,
) -> Option<String> {
    let align = place_part_css(style, align_prop);
    let justify = place_part_css(style, justify_prop);
    if align.is_none() && justify.is_none() {
        return None;
    }
    let align_s = align.clone().unwrap_or_else(|| align_initial.to_string());
    let mut justify_s = justify.clone().unwrap_or_else(|| justify_initial.to_string());
    // `place-content: baseline` computes justify-content to `start`.
    if align_prop == "align-content"
        && justify.is_none()
        && align_s.split_whitespace().last().is_some_and(|t| t == "baseline")
    {
        justify_s = "start".to_string();
    }
    if align_s == justify_s {
        Some(align_s)
    } else {
        Some(format!("{align_s} {justify_s}"))
    }
}

/// `container` shorthand: defaults (`none` name, `normal` type) omitted.
fn container_css(style: &Style) -> Option<String> {
    let name = style.container_name.as_deref();
    let ty = style.container_type.as_deref();
    if name.is_none() && ty.is_none() {
        return None;
    }
    let ty_s = ty.unwrap_or("normal");
    let name_s = name.unwrap_or("none");
    if ty_s == "normal" {
        Some(name_s.to_string())
    } else {
        Some(format!("{name_s} / {ty_s}"))
    }
}

/// `grid-template` shorthand synthesized from its longhands. Areas form
/// interleaves quoted rows with their (non-auto) row tracks.
fn grid_template_css(style: &Style, prop: &str) -> Option<String> {
    let rows = style.grid_template_rows.as_deref();
    let cols = style.grid_template_columns.as_deref();
    let areas = style.grid_template_areas.as_ref();
    if rows.is_none() && cols.is_none() && areas.is_none() {
        return None;
    }
    let rows_none = rows.is_none_or(|r| r.eq_ignore_ascii_case("none"));
    let cols_none = cols.is_none_or(|c| c.eq_ignore_ascii_case("none"));
    let cols_css = cols.map(|c| format_grid_tracks(c, style, "grid-template-columns"));
    if let Some(area_val) = areas {
        let area_rows = area_val.to_rows();
        let row_tracks: Vec<String> = rows
            .map(|r| {
                tokenize_tracks(r)
                    .into_iter()
                    .filter(|t| !t.starts_with('['))
                    .collect()
            })
            .unwrap_or_default();
        let mut parts: Vec<String> = Vec::new();
        for (idx, row) in area_rows.iter().enumerate() {
            let quoted = format!("\"{}\"", row.trim());
            let track = row_tracks.get(idx).cloned();
            match track.as_deref() {
                None => parts.push(quoted),
                Some(t) if t.eq_ignore_ascii_case("auto") => parts.push(quoted),
                Some(t) => parts.push(format!("{quoted} {t}")),
            }
        }
        let left = parts.join(" ");
        return match (cols_none, cols_css) {
            (false, Some(c)) => Some(format!("{left} / {c}")),
            _ => Some(left),
        };
    }
    if rows_none && cols_none {
        return Some("none".to_string());
    }
    let rows_css = rows
        .map(|r| format_grid_tracks(r, style, "grid-template-rows"))
        .unwrap_or_else(|| "none".to_string());
    let cols_part = cols_css.unwrap_or_else(|| "none".to_string());
    let _ = prop;
    Some(format!("{rows_css} / {cols_part}"))
}

/// `grid` shorthand: auto-flow form when auto tracks/flow were recorded
/// through the shorthand, otherwise the template synthesis.
fn grid_css(style: &Style) -> Option<String> {
    let flow = style.grid_auto_flow;
    let auto_rows = style.grid_auto_rows.as_deref();
    let auto_cols = style.grid_auto_columns.as_deref();
    let is_column_flow = matches!(
        flow,
        Some(j2v_types::style::GridAutoFlow::Column)
            | Some(j2v_types::style::GridAutoFlow::ColumnDense)
    );
    if flow.is_some() || auto_rows.is_some() || auto_cols.is_some() {
        let dense = matches!(
            flow,
            Some(j2v_types::style::GridAutoFlow::RowDense)
                | Some(j2v_types::style::GridAutoFlow::ColumnDense)
        );
        let flow_kw = if dense { "auto-flow dense" } else { "auto-flow" };
        if is_column_flow {
            let rows_css = style
                .grid_template_rows
                .as_deref()
                .map(|r| format_grid_tracks(r, style, "grid-template-rows"))
                .unwrap_or_else(|| "none".to_string());
            let tracks = auto_cols.unwrap_or("auto");
            let cols_part = if tracks.eq_ignore_ascii_case("auto") {
                flow_kw.to_string()
            } else {
                format!("{flow_kw} {tracks}")
            };
            return Some(format!("{rows_css} / {cols_part}"));
        }
        if style.grid_auto_flow.is_some() || auto_rows.is_some() {
            let cols_css = style
                .grid_template_columns
                .as_deref()
                .map(|c| format_grid_tracks(c, style, "grid-template-columns"))
                .unwrap_or_else(|| "none".to_string());
            let tracks = auto_rows.unwrap_or("auto");
            let rows_part = if tracks.eq_ignore_ascii_case("auto") {
                flow_kw.to_string()
            } else {
                format!("{flow_kw} {tracks}")
            };
            return Some(format!("{rows_part} / {cols_css}"));
        }
    }
    grid_template_css(style, "grid")
}

fn aspect_ratio_css(r: AspectRatio) -> String {
    match r {
        AspectRatio::Auto => "auto".to_string(),
        AspectRatio::Ratio(w, h) => {
            if h == 1.0 {
                fmt_num(w)
            } else {
                format!("{} / {}", fmt_num(w), fmt_num(h))
            }
        }
        AspectRatio::AutoRatio(w, h) => format!("auto {} / {}", fmt_num(w), fmt_num(h)),
    }
}

fn corner_radius_css(
    h: &Option<LengthPercentage>,
    y: &Option<LengthPercentage>,
) -> Option<String> {
    h.as_ref().map(|h| {
        let hs = fmt_lp(h);
        match y {
            Some(y) => {
                let ys = fmt_lp(y);
                if ys != hs {
                    format!("{hs} {ys}")
                } else {
                    hs
                }
            }
            None => hs,
        }
    })
}

/// `border-radius` shorthand synthesized from the four corners
/// (CSSOM 4→3→2→1 collapse per axis, `h / v` when elliptical).
fn border_radius_css(style: &Style) -> Option<String> {
    let corners = [
        (
            &style.border_top_left_radius,
            &style.border_top_left_radius_y,
        ),
        (
            &style.border_top_right_radius,
            &style.border_top_right_radius_y,
        ),
        (
            &style.border_bottom_right_radius,
            &style.border_bottom_right_radius_y,
        ),
        (
            &style.border_bottom_left_radius,
            &style.border_bottom_left_radius_y,
        ),
    ];
    if corners.iter().all(|(h, _)| h.is_some()) || corners.iter().any(|(h, _)| h.is_some()) {
        let fill = style
            .border_radius
            .clone()
            .unwrap_or(LengthPercentage::Points(0.0));
        let hs: Vec<String> = corners
            .iter()
            .map(|(h, _)| fmt_lp(h.as_ref().unwrap_or(&fill)))
            .collect();
        let vs: Vec<String> = corners
            .iter()
            .map(|(h, y)| {
                fmt_lp(
                    y.as_ref()
                        .unwrap_or_else(|| h.as_ref().unwrap_or(&fill)),
                )
            })
            .collect();
        let h_css = collapse_box([hs[0].clone(), hs[1].clone(), hs[2].clone(), hs[3].clone()]);
        if vs == hs {
            return Some(h_css);
        }
        let v_css = collapse_box([vs[0].clone(), vs[1].clone(), vs[2].clone(), vs[3].clone()]);
        return Some(format!("{h_css} / {v_css}"));
    }
    opt_lp(&style.border_radius)
}

/// Canonicalizes a recorded two-token alignment raw declaration:
/// `safe`/`unsafe` forms serialize flex keywords as flow keywords,
/// and `justify-items: legacy` computes to `normal`.
fn align_raw_css(raw: &str, prop: &str) -> String {
    let tokens: Vec<String> = raw
        .trim()
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    if prop == "justify-items" && tokens.len() == 1 && tokens[0] == "legacy" {
        return "normal".to_string();
    }
    if tokens.len() == 2 && matches!(tokens[0].as_str(), "safe" | "unsafe") {
        let second = match tokens[1].as_str() {
            "flex-start" => "flow-start",
            "flex-end" => "flow-end",
            other => other,
        };
        return format!("{} {second}", tokens[0]);
    }
    tokens.join(" ")
}

// ---------------------------------------------------------------------------
// Grid track-list canonicalization (spacing, calc(), repeat expansion)
// ---------------------------------------------------------------------------

fn tokenize_tracks(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut paren = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => {
                paren += 1;
                cur.push(ch);
            }
            ')' => {
                if paren > 0 {
                    paren -= 1;
                }
                cur.push(ch);
            }
            '[' if paren == 0 => {
                if !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                    cur.clear();
                }
                cur.push(ch);
            }
            ']' if paren == 0 => {
                cur.push(ch);
                out.push(cur.trim().to_string());
                cur.clear();
            }
            c if c.is_whitespace() && paren == 0 => {
                if !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                    cur.clear();
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Minimal arithmetic evaluator for `calc()` over px/unitless
/// numbers (`10px - 0.5em` reaches here only after the computed pass
/// substituted relative units, as plain `px` terms).
fn eval_px_expr(s: &str) -> Option<f64> {
    struct P {
        toks: Vec<String>,
        pos: usize,
    }
    impl P {
        fn peek(&self) -> Option<&str> {
            self.toks.get(self.pos).map(|s| s.as_str())
        }
        fn expr(&mut self) -> Option<f64> {
            let mut v = self.term()?;
            loop {
                match self.peek() {
                    Some("+") => {
                        self.pos += 1;
                        v += self.term()?;
                    }
                    Some("-") => {
                        self.pos += 1;
                        v -= self.term()?;
                    }
                    _ => break,
                }
            }
            Some(v)
        }
        fn term(&mut self) -> Option<f64> {
            let mut v = self.factor()?;
            loop {
                match self.peek() {
                    Some("*") => {
                        self.pos += 1;
                        v *= self.factor()?;
                    }
                    Some("/") => {
                        self.pos += 1;
                        let d = self.factor()?;
                        if d == 0.0 {
                            return None;
                        }
                        v /= d;
                    }
                    _ => break,
                }
            }
            Some(v)
        }
        fn factor(&mut self) -> Option<f64> {
            let tok = self.peek()?.to_string();
            self.pos += 1;
            match tok.as_str() {
                "(" => {
                    let v = self.expr()?;
                    if self.peek() != Some(")") {
                        return None;
                    }
                    self.pos += 1;
                    Some(v)
                }
                "-" => Some(-self.factor()?),
                "+" => self.factor(),
                _ => {
                    let num = tok.strip_suffix("px").unwrap_or(&tok);
                    let v: f64 = num.parse().ok()?;
                    if v.is_finite() {
                        Some(v)
                    } else {
                        None
                    }
                }
            }
        }
    }
    let mut toks: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '(' | ')' | '+' | '*' | '/' => {
                if !cur.trim().is_empty() {
                    toks.push(cur.trim().to_string());
                    cur.clear();
                }
                toks.push(ch.to_string());
            }
            '-' => {
                // `-` is an operator unless it starts a number right
                // after `(` or another operator (unary handled by the
                // parser via a separate token).
                if !cur.trim().is_empty() {
                    toks.push(cur.trim().to_string());
                    cur.clear();
                }
                toks.push("-".to_string());
            }
            c if c.is_whitespace() => {}
            c => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        toks.push(cur.trim().to_string());
    }
    if toks.is_empty() {
        return None;
    }
    let mut p = P { toks, pos: 0 };
    let v = p.expr()?;
    if p.pos == p.toks.len() && v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn canonicalize_track_token(tok: &str, dim_px: Option<f32>) -> String {
    let t = tok.trim();
    if let Some(pct) = t.strip_suffix('%') {
        if let (Ok(v), Some(dim)) = (pct.trim().parse::<f32>(), dim_px) {
            if v.is_finite() {
                return format!("{}px", fmt_num(v / 100.0 * dim));
            }
        }
        return t.to_string();
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("calc(") && t.ends_with(')') {
        if let Some(v) = eval_px_expr(&t[5..t.len() - 1]) {
            return format!("{}px", fmt_num((v.max(0.0)) as f32));
        }
        return t.to_string();
    }
    for fname in ["minmax(", "fit-content("] {
        if lower.starts_with(fname) && t.ends_with(')') {
            let inner = &t[fname.len()..t.len() - 1];
            let args: Vec<String> = split_top_level_commas(inner)
                .iter()
                .map(|a| canonicalize_track_token(a.trim(), dim_px))
                .collect();
            return format!("{fname}{})", args.join(", "));
        }
    }
    t.to_string()
}

fn is_fixed_track_token(tok: &str) -> bool {
    let t = tok.trim();
    parse_number_unit(t).is_some()
        || t.to_ascii_lowercase().starts_with("calc(")
        || t.ends_with('%')
}

/// Formats a grid track list the way CSSOM serializes it for
/// `grid-template-*` computed values: bracket groups are spaced,
/// resolvable `calc()` tracks evaluate to clamped px, and on an
/// actual grid container `repeat()` expands (integer counts repeat,
/// `auto-fill` keeps one iteration of fixed tracks, `auto-fit`
/// zeroes them) with adjacent line-name groups merged.
fn format_grid_tracks(raw: &str, style: &Style, prop: &str) -> String {
    let is_template = prop.starts_with("grid-template");
    let dim_px = if prop.ends_with("columns") || prop.ends_with("auto-columns") {
        match &style.width {
            Some(j2v_types::values::LengthPercentageAuto::Points(p)) if p.is_finite() => Some(*p),
            _ => None,
        }
    } else {
        match &style.height {
            Some(j2v_types::values::LengthPercentageAuto::Points(p)) if p.is_finite() => Some(*p),
            _ => None,
        }
    };
    let expand = is_template
        && matches!(
            style.display,
            Some(Display::Grid) | Some(Display::InlineGrid)
        );
    let expand_dim = if expand { dim_px } else { None };
    let mut out: Vec<String> = Vec::new();
    for tok in tokenize_tracks(raw) {
        let lower = tok.to_ascii_lowercase();
        if expand && lower.starts_with("repeat(") && tok.ends_with(')') {
            let inner = &tok[7..tok.len() - 1];
            let (count_raw, sub_raw) = match split_first_top_level_comma(inner) {
                Some(pair) => pair,
                None => {
                    out.push(tok.clone());
                    continue;
                }
            };
            let count = count_raw.trim().to_ascii_lowercase();
            let sub_tokens = tokenize_tracks(sub_raw);
            if let Ok(n) = count.parse::<usize>() {
                if n >= 1 && n <= 64 {
                    for _ in 0..n {
                        for st in &sub_tokens {
                            out.push(canonicalize_track_token(st, expand_dim));
                        }
                    }
                } else {
                    out.push(tok.clone());
                }
            } else if count == "auto-fill" {
                for st in &sub_tokens {
                    if st.starts_with('[') || is_fixed_track_token(st) {
                        out.push(canonicalize_track_token(st, expand_dim));
                    } else {
                        out.push("0px".to_string());
                    }
                }
            } else if count == "auto-fit" {
                for st in &sub_tokens {
                    out.push(if st.starts_with('[') {
                        st.clone()
                    } else {
                        "0px".to_string()
                    });
                }
            } else {
                out.push(tok.clone());
            }
        } else {
            out.push(canonicalize_track_token(&tok, expand_dim));
        }
    }
    if expand {
        // Merge adjacent bracket groups; drop empty ones.
        let mut merged: Vec<String> = Vec::new();
        for tok in out {
            if tok.starts_with('[') && tok.ends_with(']') {
                let names: Vec<&str> = tok[1..tok.len() - 1].split_whitespace().collect();
                if names.is_empty() {
                    continue;
                }
                if let Some(last) = merged.last_mut() {
                    if last.starts_with('[') && last.ends_with(']') {
                        let joined = format!("{} {}", &last[1..last.len() - 1], names.join(" "));
                        *last = format!("[{joined}]");
                        continue;
                    }
                }
                merged.push(tok);
            } else {
                merged.push(tok);
            }
        }
        merged.join(" ")
    } else {
        out.join(" ")
    }
}

fn split_first_top_level_comma(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => return Some((&s[..i], &s[i + 1..])),
            _ => {}
        }
    }
    None
}

fn opt_enum<T: Serialize>(v: &Option<T>) -> Option<String> {
    v.as_ref().map(enum_css)
}

fn value_to_css(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Array(items) => {
            let parts: Vec<String> = items.iter().filter_map(value_to_css).collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" "))
            }
        }
        serde_json::Value::Object(_) => Some(v.to_string()),
        serde_json::Value::Null => None,
    }
}

/// CSSOM shorthand serialization collapses equal box values
/// (all-equal -> 1, vertical/horizontal pairs -> 2, left==right -> 3).
fn collapse_box([top, right, bottom, left]: [String; 4]) -> String {
    if top == right && right == bottom && bottom == left {
        top
    } else if top == bottom && right == left {
        format!("{top} {right}")
    } else if right == left {
        format!("{top} {right} {bottom}")
    } else {
        format!("{top} {right} {bottom} {left}")
    }
}

fn collapse_pair(a: String, b: String) -> String {
    if a == b {
        a
    } else {
        format!("{a} {b}")
    }
}

fn box_edges_css(e: &BoxEdges) -> String {
    collapse_box([
        fmt_lp(&e.top),
        fmt_lp(&e.right),
        fmt_lp(&e.bottom),
        fmt_lp(&e.left),
    ])
}

fn join_present(parts: Vec<Option<String>>) -> Option<String> {
    let present: Vec<String> = parts.into_iter().flatten().collect();
    if present.is_empty() {
        None
    } else {
        Some(present.join(" "))
    }
}

fn synth_border(
    raw: &Option<String>,
    w: &Option<LengthPercentage>,
    s: &Option<BorderStyle>,
    c: &Option<Color>,
) -> Option<String> {
    if let Some(r) = raw {
        return Some(r.clone());
    }
    join_present(vec![opt_lp(w), opt_enum(s), opt_color(c)])
}

fn padding_shorthand(style: &Style) -> Option<String> {
    if let Some(e) = style.padding.as_ref() {
        return Some(box_edges_css(e));
    }
    let sides = [
        opt_lp(&style.padding_top),
        opt_lp(&style.padding_right),
        opt_lp(&style.padding_bottom),
        opt_lp(&style.padding_left),
    ];
    if sides.iter().all(|s| s.is_some()) {
        return Some(collapse_box([
            sides[0].clone().unwrap(),
            sides[1].clone().unwrap(),
            sides[2].clone().unwrap(),
            sides[3].clone().unwrap(),
        ]));
    }
    join_present(sides.into_iter().collect())
}

fn margin_shorthand(style: &Style) -> Option<String> {
    if let Some(m) = style.margin.as_ref() {
        return Some(fmt_lpa(m));
    }
    let sides = [
        opt_lpa(&style.margin_top),
        opt_lpa(&style.margin_right),
        opt_lpa(&style.margin_bottom),
        opt_lpa(&style.margin_left),
    ];
    if sides.iter().all(|s| s.is_some()) {
        return Some(collapse_box([
            sides[0].clone().unwrap(),
            sides[1].clone().unwrap(),
            sides[2].clone().unwrap(),
            sides[3].clone().unwrap(),
        ]));
    }
    join_present(sides.into_iter().collect())
}

fn gap_shorthand(style: &Style) -> Option<String> {
    if let Some(g) = style.gap.as_ref() {
        return Some(fmt_lp(g));
    }
    match (opt_lp(&style.row_gap), opt_lp(&style.column_gap)) {
        (Some(r), Some(c)) => Some(collapse_pair(r, c)),
        (Some(r), None) => Some(r),
        (None, Some(c)) => Some(c),
        (None, None) => None,
    }
}

fn overflow_shorthand(style: &Style) -> Option<String> {
    if let Some(o) = style.overflow {
        return Some(enum_css(&o));
    }
    match (style.overflow_x, style.overflow_y) {
        (Some(x), Some(y)) => Some(collapse_pair(enum_css(&x), enum_css(&y))),
        (Some(x), None) => Some(enum_css(&x)),
        (None, Some(y)) => Some(enum_css(&y)),
        (None, None) => None,
    }
}

/// Normalized key matching `j2v_types::style_string::norm_key` semantics:
/// lowercase with `-`/`_` stripped and the `-webkit-` prefix folded away
/// for the text-stroke family.
fn norm_key(name: &str) -> String {
    let raw = name.trim().to_ascii_lowercase().replace(['-', '_'], "");
    match raw.as_str() {
        "webkittextstroke" => "textstroke".to_string(),
        "webkittextstrokewidth" => "textstrokewidth".to_string(),
        "webkittextstrokecolor" => "textstrokecolor".to_string(),
        _ => raw,
    }
}

fn kebab_to_camel_local(s: &str) -> String {
    let stripped = s.trim().trim_start_matches('-');
    let mut out = String::with_capacity(stripped.len());
    let mut capitalize_next = false;
    for c in stripped.chars() {
        if c == '-' || c == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            out.extend(c.to_uppercase());
            capitalize_next = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Logical longhands resolve to their physical LTR counterpart
/// (inline-start = left, block-start = top). Returns `None` when the
/// physical field is unset, so raw-decl / keyword fallbacks can still fire.
fn logical_direct(style: &Style, p: &str) -> Option<String> {
    let physical = match p {
        "inline-size" => "width",
        "min-inline-size" => "min-width",
        "max-inline-size" => "max-width",
        "block-size" => "height",
        "min-block-size" => "min-height",
        "max-block-size" => "max-height",
        "margin-inline-start" => "margin-left",
        "margin-inline-end" => "margin-right",
        "margin-block-start" => "margin-top",
        "margin-block-end" => "margin-bottom",
        "padding-inline-start" => "padding-left",
        "padding-inline-end" => "padding-right",
        "padding-block-start" => "padding-top",
        "padding-block-end" => "padding-bottom",
        "inset-inline-start" => "left",
        "inset-inline-end" => "right",
        "inset-block-start" => "top",
        "inset-block-end" => "bottom",
        "border-inline-start" => "border-left",
        "border-inline-end" => "border-right",
        "border-block-start" => "border-top",
        "border-block-end" => "border-bottom",
        "border-inline-start-width" => "border-left-width",
        "border-inline-end-width" => "border-right-width",
        "border-block-start-width" => "border-top-width",
        "border-block-end-width" => "border-bottom-width",
        "border-inline-start-style" => "border-left-style",
        "border-inline-end-style" => "border-right-style",
        "border-block-start-style" => "border-top-style",
        "border-block-end-style" => "border-bottom-style",
        "border-inline-start-color" => "border-left-color",
        "border-inline-end-color" => "border-right-color",
        "border-block-start-color" => "border-top-color",
        "border-block-end-color" => "border-bottom-color",
        "border-start-start-radius" => "border-top-left-radius",
        "border-start-end-radius" => "border-top-right-radius",
        "border-end-start-radius" => "border-bottom-left-radius",
        "border-end-end-radius" => "border-bottom-right-radius",
        _ => return None,
    };
    format_computed_property(style, physical)
}

fn logical_axis(style: &Style, p: &str) -> Option<String> {
    let pair = |a: &str, b: &str| match (
        format_computed_property(style, a),
        format_computed_property(style, b),
    ) {
        (Some(x), Some(y)) => Some(collapse_pair(x, y)),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    };
    match p {
        "margin-inline" => pair("margin-left", "margin-right"),
        "margin-block" => pair("margin-top", "margin-bottom"),
        "padding-inline" => pair("padding-left", "padding-right"),
        "padding-block" => pair("padding-top", "padding-bottom"),
        "inset-inline" => pair("left", "right"),
        "inset-block" => pair("top", "bottom"),
        "border-inline-width" => pair("border-left-width", "border-right-width"),
        "border-block-width" => pair("border-top-width", "border-bottom-width"),
        "border-inline-style" => pair("border-left-style", "border-right-style"),
        "border-block-style" => pair("border-top-style", "border-bottom-style"),
        "border-inline-color" => pair("border-left-color", "border-right-color"),
        "border-block-color" => pair("border-top-color", "border-bottom-color"),
        "border-inline" => pair("border-left", "border-right"),
        "border-block" => pair("border-top", "border-bottom"),
        "inset" => {
            let sides = [
                format_computed_property(style, "top"),
                format_computed_property(style, "right"),
                format_computed_property(style, "bottom"),
                format_computed_property(style, "left"),
            ];
            if sides.iter().all(|s| s.is_some()) {
                Some(collapse_box([
                    sides[0].clone().unwrap(),
                    sides[1].clone().unwrap(),
                    sides[2].clone().unwrap(),
                    sides[3].clone().unwrap(),
                ]))
            } else {
                join_present(sides.into_iter().collect())
            }
        }
        _ => None,
    }
}

/// Expands a serialized `flex` shorthand to its canonical computed
/// `<grow> <shrink> <basis>` form (CSSOM serializes the longhands).
/// Unparseable shapes are returned unchanged.
fn flex_css(raw: &str) -> String {
    let t = raw.trim();
    match t {
        "none" => return "0 0 auto".to_string(),
        "auto" => return "1 1 auto".to_string(),
        "initial" => return "0 1 auto".to_string(),
        _ => {}
    }
    let tokens = top_level_tokens(&normalize_css(t));
    if tokens.is_empty() || tokens.len() > 3 {
        return raw.to_string();
    }
    let is_number = |tok: &str| {
        !tok.is_empty() && parse_number_unit(tok).is_some_and(|(_, unit)| unit.is_empty())
    };
    let is_basis = |tok: &str| {
        !is_number(tok)
            && (tok.ends_with('%')
                || parse_number_unit(tok).is_some_and(|(_, unit)| !unit.is_empty())
                || matches!(
                    tok,
                    "auto" | "content" | "min-content" | "max-content" | "fit-content"
                )
                || tok.starts_with("fit-content(")
                || tok.starts_with("calc(")
                || tok.starts_with("minmax("))
    };
    let mut grow: Option<String> = None;
    let mut shrink: Option<String> = None;
    let mut basis: Option<String> = None;
    for tok in &tokens {
        if is_number(tok) && basis.is_none() && (grow.is_none() || shrink.is_none()) {
            if grow.is_none() {
                grow = Some(tok.clone());
            } else {
                shrink = Some(tok.clone());
            }
        } else if is_basis(tok) && basis.is_none() {
            basis = Some(tok.clone());
        } else {
            return raw.to_string();
        }
    }
    match (grow, shrink, basis) {
        (Some(g), Some(s), Some(b)) => format!("{g} {s} {b}"),
        (Some(g), Some(s), None) => format!("{g} {s} 0%"),
        (Some(g), None, Some(b)) => format!("{g} 1 {b}"),
        (Some(g), None, None) => format!("{g} 1 0%"),
        (None, None, Some(b)) => format!("1 1 {b}"),
        _ => raw.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Phase 5: individual transforms & motion path serializers
// ---------------------------------------------------------------------------

/// `(percent, px)` for a length token (or simple `calc()` sum). Relative
/// units use the 16px root fallback (post-compute values are already px).
fn lp_component(tok: &str) -> Option<(f32, f32)> {
    let t = tok.trim();
    if let Some(inner) = t
        .to_ascii_lowercase()
        .strip_prefix("calc(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let _ = inner;
        let body = &t[5..t.len() - 1];
        // Split into signed terms at top level.
        let mut pct = 0.0f32;
        let mut px = 0.0f32;
        let mut cur = String::new();
        let mut depth = 0i32;
        let mut terms: Vec<String> = Vec::new();
        for ch in body.chars() {
            match ch {
                '(' => {
                    depth += 1;
                    cur.push(ch);
                }
                ')' => {
                    depth -= 1;
                    cur.push(ch);
                }
                '+' | '-' if depth == 0 && !cur.trim().is_empty() => {
                    terms.push(cur.trim().to_string());
                    cur = String::new();
                    cur.push(ch);
                }
                c => cur.push(c),
            }
        }
        if !cur.trim().is_empty() {
            terms.push(cur.trim().to_string());
        }
        if terms.is_empty() {
            return None;
        }
        for term in terms {
            let compact: String = term.chars().filter(|c| !c.is_whitespace()).collect();
            let (v, u) = parse_number_unit(&compact)?;
            match u.as_str() {
                "%" => pct += v as f32,
                "px" => px += v as f32,
                "em" | "rem" => px += v as f32 * 16.0,
                "" if v == 0.0 => {}
                _ => return None,
            }
        }
        return Some((pct, px));
    }
    let (v, u) = parse_number_unit(t)?;
    match u.as_str() {
        "px" => Some((0.0, v as f32)),
        "%" => Some((v as f32, 0.0)),
        "em" | "rem" => Some((0.0, v as f32 * 16.0)),
        "" if v == 0.0 => Some((0.0, 0.0)),
        _ => None,
    }
}

fn fmt_lp_component(pct: f32, px: f32) -> String {
    if pct == 0.0 && px == 0.0 {
        "0px".to_string()
    } else if px == 0.0 {
        format!("{}%", fmt_num(pct))
    } else if pct == 0.0 {
        format!("{}px", fmt_num(px))
    } else if px > 0.0 {
        format!("calc({}% + {}px)", fmt_num(pct), fmt_num(px))
    } else {
        format!("calc({}% - {}px)", fmt_num(pct), fmt_num(-px))
    }
}

fn format_translate_css(raw: &str) -> String {
    let t = raw.trim();
    if t.eq_ignore_ascii_case("none") {
        return "none".to_string();
    }
    let toks = top_level_tokens(t);
    let mut comps: Vec<(f32, f32, bool)> = Vec::with_capacity(toks.len());
    for tok in &toks {
        let Some((pct, px)) = lp_component(tok) else {
            return toks.join(" ");
        };
        comps.push((pct, px, tok.contains('%')));
    }
    if comps.is_empty() {
        return t.to_string();
    }
    while comps.len() > 1 {
        let (_, _, pct_typed) = *comps.last().unwrap();
        let (pct, px, _) = *comps.last().unwrap();
        if pct == 0.0 && px == 0.0 && !pct_typed {
            comps.pop();
        } else {
            break;
        }
    }
    comps
        .iter()
        .map(|(pct, px, pct_typed)| {
            if *pct == 0.0 && *px == 0.0 && *pct_typed {
                "0%".to_string()
            } else {
                fmt_lp_component(*pct, *px)
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

fn scale_token_value(tok: &str) -> Option<f32> {
    let t = tok.trim();
    if let Ok(v) = t.parse::<f32>() {
        return v.is_finite().then_some(v);
    }
    if let Some(pct) = t.strip_suffix('%') {
        if let Ok(v) = pct.trim().parse::<f32>() {
            return v.is_finite().then_some(v / 100.0);
        }
    }
    if t.to_ascii_lowercase().contains("random(") {
        return None;
    }
    let inner = t
        .to_ascii_lowercase()
        .starts_with("calc(")
        .then(|| &t[5..t.len().saturating_sub(1)])?;
    // Fold sign(...) subexpressions, then %-numbers to plain factors.
    let mut expr = inner.to_string();
    loop {
        let lower = expr.to_ascii_lowercase();
        let Some(sp) = lower.find("sign(") else { break };
        let open = sp + 5 - 1;
        let mut depth = 0i32;
        let mut close = None;
        for (idx, ch) in expr[open..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + idx);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close?;
        let arg = &expr[open + 1..close];
        let v = eval_px_expr(arg)?;
        let sign = if v > 0.0 { "1" } else if v < 0.0 { "-1" } else { "0" };
        expr = format!("{}{}{}", &expr[..sp], sign, &expr[close + 1..]);
    }
    // Rewrite `N%` to `N/100` and reject leftover dimension units.
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::with_capacity(expr.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() || chars[i] == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let num: f64 = chars[start..i].iter().collect::<String>().parse().ok()?;
            if i < chars.len() && chars[i] == '%' {
                i += 1;
                out.push_str(&fmt_num((num / 100.0) as f32));
            } else if i < chars.len() && chars[i].is_ascii_alphabetic() {
                return None;
            } else {
                out.push_str(&fmt_num(num as f32));
            }
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    let v = eval_px_expr(&out)?;
    v.is_finite().then_some(v as f32)
}

fn format_scale_css(raw: &str) -> String {
    let t = raw.trim();
    if t.eq_ignore_ascii_case("none") {
        return "none".to_string();
    }
    let toks = top_level_tokens(t);
    let mut vals: Vec<f32> = Vec::with_capacity(toks.len());
    for tok in &toks {
        let Some(v) = scale_token_value(tok) else {
            return toks.join(" ");
        };
        vals.push(v);
    }
    if vals.is_empty() {
        return t.to_string();
    }
    let mut parts: Vec<String> = vals.iter().map(|v| fmt_num(*v)).collect();
    while parts.len() == 3 && parts[2] == "1" {
        parts.pop();
    }
    while parts.len() == 2 && parts[1] == parts[0] {
        parts.pop();
    }
    parts.join(" ")
}

fn angle_token_deg_css(tok: &str) -> Option<f32> {
    let t = tok.trim();
    if let Some((v, u)) = parse_number_unit(t) {
        if let Some(deg) = angle_to_deg(v, &u) {
            return Some(deg as f32);
        }
    }
    if t.to_ascii_lowercase().starts_with("calc(") && t.ends_with(')') {
        let inner = &t[5..t.len() - 1];
        // Convert dimensions to deg then evaluate px-style arithmetic.
        let chars: Vec<char> = inner.chars().collect();
        let mut out = String::with_capacity(inner.len());
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_ascii_digit() || chars[i] == '.' {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let num: f64 = chars[start..i].iter().collect::<String>().parse().ok()?;
                let ustart = i;
                while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '%') {
                    i += 1;
                }
                let unit: String = chars[ustart..i].iter().collect::<String>().to_ascii_lowercase();
                let deg = match unit.as_str() {
                    "deg" | "" => num,
                    "grad" => num * 0.9,
                    "rad" => num * 180.0 / std::f64::consts::PI,
                    "turn" => num * 360.0,
                    "%" => num / 100.0,
                    _ => num,
                };
                out.push_str(&fmt_num(deg as f32));
                continue;
            }
            out.push(chars[i]);
            i += 1;
        }
        return eval_px_expr(&out).map(|v| v as f32);
    }
    None
}

fn is_angle_token_css(tok: &str) -> bool {
    let t = tok.trim();
    if let Some((_, u)) = parse_number_unit(t) {
        return matches!(u.as_str(), "deg" | "grad" | "rad" | "turn");
    }
    t.to_ascii_lowercase().starts_with("calc(")
}

fn format_rotate_css(raw: &str) -> String {
    let t = raw.trim();
    if t.eq_ignore_ascii_case("none") {
        return "none".to_string();
    }
    let toks = top_level_tokens(t);
    let mut angle_tok: Option<String> = None;
    let mut axis_toks: Vec<String> = Vec::new();
    for tok in &toks {
        if angle_tok.is_none() && is_angle_token_css(tok) {
            angle_tok = Some(tok.clone());
        } else {
            axis_toks.push(tok.clone());
        }
    }
    let Some(angle_tok) = angle_tok else {
        return toks.join(" ");
    };
    let deg = angle_token_deg_css(&angle_tok);
    let angle_str = |d: f32| format!("{}deg", fmt_num(d));
    match axis_toks.as_slice() {
        [] => match deg {
            Some(d) => angle_str(d),
            None => angle_tok,
        },
        [only] => {
            let kw = only.to_ascii_lowercase();
            match kw.as_str() {
                "x" | "y" => match deg {
                    Some(d) => format!("{kw} {}", angle_str(d)),
                    None => format!("{kw} {angle_tok}"),
                },
                "z" => match deg {
                    Some(d) => angle_str(d),
                    None => angle_tok,
                },
                _ => toks.join(" "),
            }
        }
        [a, b, c] => {
            let nums: Option<Vec<f32>> = [a, b, c]
                .iter()
                .map(|t| t.trim().parse::<f32>().ok())
                .collect();
            let Some(nums) = nums else {
                return toks.join(" ");
            };
            let nonzero: Vec<(usize, f32)> = nums
                .iter()
                .enumerate()
                .filter(|(_, v)| **v != 0.0)
                .map(|(i, v)| (i, *v))
                .collect();
            match nonzero.as_slice() {
                [] => match deg {
                    // Explicit all-zero axes serialize verbatim.
                    Some(d) => format!(
                        "{} {} {} {}",
                        fmt_num(nums[0]),
                        fmt_num(nums[1]),
                        fmt_num(nums[2]),
                        angle_str(d)
                    ),
                    None => angle_tok,
                },
                [(idx, v)] => {
                    let Some(mut d) = deg else {
                        return toks.join(" ");
                    };
                    if *v < 0.0 {
                        d = -d;
                    }
                    match idx {
                        0 => format!("x {}", angle_str(d)),
                        1 => format!("y {}", angle_str(d)),
                        _ => angle_str(d),
                    }
                }
                _ => match deg {
                    Some(d) => format!(
                        "{} {} {} {}",
                        fmt_num(nums[0]),
                        fmt_num(nums[1]),
                        fmt_num(nums[2]),
                        angle_str(d)
                    ),
                    None => toks.join(" "),
                },
            }
        }
        _ => toks.join(" "),
    }
}

fn format_offset_distance_css(raw: &str) -> String {
    let t = raw.trim();
    match lp_component(t) {
        Some((pct, px)) => fmt_lp_component(pct, px),
        None => t.to_string(),
    }
}

fn format_offset_rotate_css(raw: &str) -> String {
    let t = raw.trim();
    let toks = top_level_tokens(t);
    let mut kw: Option<String> = None;
    let mut angle_tok: Option<String> = None;
    for tok in &toks {
        let lower = tok.to_ascii_lowercase();
        if lower == "auto" || lower == "reverse" {
            kw = Some(lower);
        } else if is_angle_token_css(tok) {
            angle_tok = Some(tok.clone());
        } else {
            return t.to_string();
        }
    }
    let deg = angle_tok.as_deref().and_then(angle_token_deg_css);
    match (kw.as_deref(), angle_tok.as_deref(), deg) {
        (None, Some(_), Some(d)) => format!("{}deg", fmt_num(d)),
        (Some("auto"), None, _) => "auto".to_string(),
        (Some("reverse"), None, _) => "auto 180deg".to_string(),
        (Some(k), Some(_), Some(d)) => {
            let total = d + if k == "reverse" { 180.0 } else { 0.0 };
            format!("auto {}deg", fmt_num(total))
        }
        _ => t.to_string(),
    }
}

const OFFSET_PATH_BOXES: [&str; 8] = [
    "margin-box",
    "border-box",
    "padding-box",
    "content-box",
    "fill-box",
    "stroke-box",
    "view-box",
    "half-border-box",
];

fn format_offset_path_css(raw: &str) -> String {
    let t = raw.trim();
    if t.eq_ignore_ascii_case("none") {
        return "none".to_string();
    }
    let toks = top_level_tokens(t);
    let mut bx: Option<String> = None;
    let mut shape_toks: Vec<String> = toks.clone();
    if shape_toks.len() == 1
        && OFFSET_PATH_BOXES.contains(&shape_toks[0].to_ascii_lowercase().as_str())
    {
        return shape_toks[0].to_ascii_lowercase();
    }
    if shape_toks.len() > 1 {
        let last = shape_toks.last().unwrap().to_ascii_lowercase();
        let first = shape_toks.first().unwrap().to_ascii_lowercase();
        if OFFSET_PATH_BOXES.contains(&last.as_str()) {
            bx = Some(shape_toks.pop().unwrap().to_ascii_lowercase());
        } else if OFFSET_PATH_BOXES.contains(&first.as_str()) {
            bx = Some(shape_toks.remove(0).to_ascii_lowercase());
        }
    }
    let shape = shape_toks.join(" ");
    let canonical = format_offset_path_shape(&shape);
    match bx.as_deref() {
        None | Some("border-box") => canonical,
        Some(b) => format!("{canonical} {b}"),
    }
}

fn format_offset_path_shape(shape: &str) -> String {
    let t = shape.trim();
    if let Some((name, inner)) = split_function(t) {
        if !t.ends_with(')') {
            return t.to_string();
        }
        match name {
            "path" | "url" | "inset" => return t.to_string(),
            "shape" => {
                // `small … rotate 0deg` arc flags are defaults and drop.
                let mut s = t.replace(" small rotate 0deg", "");
                s = s.replace(" rotate 0deg", "");
                return s;
            }
            "ray" => {
                let toks = top_level_tokens(inner);
                let at_idx = toks.iter().position(|x| x.eq_ignore_ascii_case("at"));
                let mut angle: Option<String> = None;
                let mut size: Option<String> = None;
                let mut contain = false;
                let classify = |tok: &str,
                                    angle: &mut Option<String>,
                                    size: &mut Option<String>,
                                    contain: &mut bool| {
                    let lower = tok.to_ascii_lowercase();
                    if matches!(
                        lower.as_str(),
                        "closest-side" | "farthest-side" | "closest-corner" | "farthest-corner" | "sides"
                    ) {
                        *size = Some(lower);
                    } else if lower == "contain" {
                        *contain = true;
                    } else if is_angle_token_css(tok) {
                        *angle = Some(tok.to_string());
                    }
                };
                let (pre, post): (&[String], &[String]) = match at_idx {
                    Some(idx) => (&toks[..idx], &toks[idx + 1..]),
                    None => (&toks[..], &[]),
                };
                for tok in pre {
                    classify(tok, &mut angle, &mut size, &mut contain);
                }
                let mut pos_toks: Vec<String> = Vec::new();
                let mut rest = post;
                if at_idx.is_some() {
                    let mut consumed = 0usize;
                    while consumed < rest.len()
                        && consumed < 4
                        && !is_angle_token_css(&rest[consumed])
                        && !matches!(
                            rest[consumed].to_ascii_lowercase().as_str(),
                            "closest-side" | "farthest-side" | "closest-corner" | "farthest-corner" | "sides" | "contain"
                        )
                    {
                        pos_toks.push(rest[consumed].clone());
                        consumed += 1;
                    }
                    rest = &post[consumed..];
                }
                for tok in rest {
                    classify(tok, &mut angle, &mut size, &mut contain);
                }
                let Some(angle_tok) = angle else {
                    return t.to_string();
                };
                let angle_str = match angle_token_deg_css(&angle_tok) {
                    Some(d) => format!("{}deg", fmt_num(d)),
                    None => angle_tok,
                };
                let mut parts: Vec<String> = vec![angle_str];
                if let Some(sz) = &size {
                    if sz != "closest-side" {
                        parts.push(sz.clone());
                    }
                }
                if contain {
                    parts.push("contain".to_string());
                }
                let mut body = parts.join(" ");
                if at_idx.is_some() && !pos_toks.is_empty() {
                    let pos = canonicalize_gradient_position(&pos_toks)
                        .unwrap_or_else(|| pos_toks.join(" "));
                    body.push_str(&format!(" at {pos}"));
                }
                return format!("ray({body})");
            }
            "circle" => {
                let toks = top_level_tokens(inner);
                let at_idx = toks.iter().position(|x| x.eq_ignore_ascii_case("at"));
                let radii: &[String] = match at_idx {
                    Some(idx) => &toks[..idx],
                    None => &toks[..],
                };
                let mut radii_out: Vec<String> = radii.to_vec();
                if radii_out.len() == 1 && radii_out[0].eq_ignore_ascii_case("closest-side") {
                    radii_out.clear();
                }
                let mut body = radii_out.join(" ");
                if let Some(idx) = at_idx {
                    let pos_toks = &toks[idx + 1..];
                    let pos = canonicalize_gradient_position(pos_toks)
                        .unwrap_or_else(|| pos_toks.join(" "));
                    if !body.is_empty() {
                        body.push(' ');
                    }
                    body.push_str(&format!("at {pos}"));
                }
                return format!("circle({body})");
            }
            "ellipse" => {
                let toks = top_level_tokens(inner);
                let at_idx = toks.iter().position(|x| x.eq_ignore_ascii_case("at"));
                let radii: &[String] = match at_idx {
                    Some(idx) => &toks[..idx],
                    None => &toks[..],
                };
                let mut radii_out: Vec<String> = radii.to_vec();
                if !radii_out.is_empty()
                    && radii_out.iter().all(|r| r.eq_ignore_ascii_case("closest-side"))
                {
                    radii_out.clear();
                }
                let mut body = radii_out.join(" ");
                if let Some(idx) = at_idx {
                    let pos_toks = &toks[idx + 1..];
                    let pos = canonicalize_gradient_position(pos_toks)
                        .unwrap_or_else(|| pos_toks.join(" "));
                    if !body.is_empty() {
                        body.push(' ');
                    }
                    body.push_str(&format!("at {pos}"));
                }
                return format!("ellipse({body})");
            }
            "polygon" => {
                let segments = split_top_level_commas(inner);
                if segments.is_empty() {
                    return t.to_string();
                }
                let first_toks = top_level_tokens(segments[0].trim());
                let mut evenodd = false;
                let mut idx = 0usize;
                if idx < first_toks.len() && first_toks[idx].eq_ignore_ascii_case("evenodd") {
                    evenodd = true;
                    idx += 1;
                } else if idx < first_toks.len() && first_toks[idx].eq_ignore_ascii_case("nonzero") {
                    idx += 1;
                }
                let mut header: Vec<String> = if evenodd { vec!["evenodd".to_string()] } else { Vec::new() };
                let mut point_segs: Vec<String> = segments[1..].to_vec();
                if idx < first_toks.len() && first_toks[idx].eq_ignore_ascii_case("round") {
                    let radii = &first_toks[idx + 1..];
                    let all_zero = !radii.is_empty()
                        && radii.iter().all(|r| {
                            parse_number_unit(r).is_some_and(|(v, _)| v == 0.0)
                        });
                    if !all_zero {
                        header.push("round".to_string());
                        header.extend(radii.iter().cloned());
                    }
                    // Header-only first segment is consumed entirely.
                } else if idx < first_toks.len() {
                    // First segment is a point.
                    point_segs.insert(0, segments[0].trim().to_string());
                }
                let points: Vec<String> = point_segs.iter().map(|s| s.trim().to_string()).collect();
                let body = if header.is_empty() {
                    points.join(", ")
                } else {
                    format!("{}, {}", header.join(" "), points.join(", "))
                };
                return format!("polygon({body})");
            }
            "xywh" => {
                let toks_all = top_level_tokens(inner);
                if toks_all.len() < 4 {
                    return t.to_string();
                }
                let comps: Option<Vec<(f32, f32)>> =
                    toks_all[..4].iter().map(|tok| lp_component(tok)).collect();
                let Some(comps) = comps else {
                    return t.to_string();
                };
                let sub = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0, a.1 - b.1);
                let full = (100.0, 0.0);
                let top = comps[1];
                let right = sub(full, (comps[0].0 + comps[2].0, comps[0].1 + comps[2].1));
                let bottom = sub(full, (comps[1].0 + comps[3].0, comps[1].1 + comps[3].1));
                let left = comps[0];
                let round = format_round_clause_css(&toks_all[4..]);
                let vals = collapse_box([
                    fmt_lp_component(top.0, top.1),
                    fmt_lp_component(right.0, right.1),
                    fmt_lp_component(bottom.0, bottom.1),
                    fmt_lp_component(left.0, left.1),
                ]);
                return format!("inset({vals}{round})");
            }
            "rect" => {
                let toks_all = top_level_tokens(inner);
                if toks_all.len() < 4 {
                    return t.to_string();
                }
                let comp = |tok: &str| -> Option<(f32, f32)> {
                    if tok.eq_ignore_ascii_case("auto") {
                        Some((0.0, 0.0))
                    } else {
                        lp_component(tok)
                    }
                };
                let comps: Option<Vec<(f32, f32)>> =
                    toks_all[..4].iter().map(|tok| comp(tok)).collect();
                let Some(comps) = comps else {
                    return t.to_string();
                };
                let is_auto = |i: usize| toks_all[i].eq_ignore_ascii_case("auto");
                let full = (100.0, 0.0);
                let top = comps[0];
                let right = if is_auto(1) {
                    (0.0, 0.0)
                } else {
                    (full.0 - comps[1].0, -comps[1].1)
                };
                let bottom = if is_auto(2) {
                    (0.0, 0.0)
                } else {
                    (full.0 - comps[2].0, -comps[2].1)
                };
                let left = comps[3];
                let fmt_edge = |c: (f32, f32), auto: bool| -> String {
                    if auto {
                        "0%".to_string()
                    } else {
                        fmt_lp_component(c.0, c.1)
                    }
                };
                let round = format_round_clause_css(&toks_all[4..]);
                let vals = collapse_box([
                    fmt_edge(top, is_auto(0)),
                    fmt_edge(right, is_auto(1)),
                    fmt_edge(bottom, is_auto(2)),
                    fmt_edge(left, is_auto(3)),
                ]);
                return format!("inset({vals}{round})");
            }
            _ => return t.to_string(),
        }
    }
    t.to_string()
}

fn format_round_clause_css(toks: &[String]) -> String {
    if toks.is_empty() || !toks[0].eq_ignore_ascii_case("round") {
        return String::new();
    }
    let radii = &toks[1..];
    if radii.is_empty() {
        return String::new();
    }
    let all_zero = radii
        .iter()
        .all(|r| r == "/" || parse_number_unit(r).is_some_and(|(v, _)| v == 0.0));
    if all_zero {
        String::new()
    } else {
        format!(" round {}", radii.join(" "))
    }
}

/// Synthesizes the `offset` shorthand serialization from its longhands.
fn offset_shorthand_css(style: &Style) -> Option<String> {
    let pos = style.offset_position.as_deref();
    let path = style.offset_path.as_deref();
    let dist = style.offset_distance.as_deref();
    let rot = style.offset_rotate.as_deref();
    let anchor = style.offset_anchor.as_deref();
    if pos.is_none() && path.is_none() && dist.is_none() && rot.is_none() && anchor.is_none() {
        return style.offset.clone();
    }
    let dist_default = dist.is_none_or(|d| matches!(d.trim(), "0px" | "0" | "0%"));
    let rot_default = rot.is_none_or(|r| r.trim().eq_ignore_ascii_case("auto"));
    let mut parts: Vec<String> = Vec::new();
    if let Some(p) = pos {
        if !p.trim().eq_ignore_ascii_case("normal") {
            parts.push(p.trim().to_string());
        }
    }
    let include_path = path.is_some_and(|p| !p.trim().eq_ignore_ascii_case("none"))
        || path.is_some() && (!dist_default || !rot_default);
    if include_path {
        parts.push(path.unwrap().trim().to_string());
    }
    if !dist_default {
        parts.push(dist.unwrap().trim().to_string());
    }
    if !rot_default {
        parts.push(rot.unwrap().trim().to_string());
    }
    if let Some(a) = anchor {
        if !a.trim().eq_ignore_ascii_case("auto") {
            parts.push(format!("/ {}", a.trim()));
        }
    }
    if parts.is_empty() {
        return style.offset.clone();
    }
    Some(parts.join(" "))
}

/// Synthesizes the `font` shorthand from its sub-properties.
fn font_shorthand_css(style: &Style) -> Option<String> {
    use j2v_types::style::{FontStyle, FontStretch, FontVariantCaps, FontWeight};
    let size = style.font_size.as_ref().map(fmt_lp)?;
    let family = style.font_family.clone()?;
    let mut parts: Vec<String> = Vec::new();
    if let Some(fs) = style.font_style {
        if fs != FontStyle::Normal {
            parts.push(fs.as_css_str());
        }
    }
    if let Some(caps) = style.font_variant_caps {
        if caps != FontVariantCaps::Normal {
            parts.push(caps.as_css_str().to_string());
        }
    }
    if let Some(w) = style.font_weight {
        if w != FontWeight::Numeric(400) {
            parts.push(w.to_u16().to_string());
        }
    }
    if let Some(stretch) = &style.font_stretch {
        if *stretch != FontStretch::NORMAL {
            parts.push(stretch.as_css_str());
        }
    }
    let mut size_part = size;
    if let Some(lh) = &style.line_height {
        size_part.push('/');
        size_part.push_str(&fmt_num(lh.to_px()));
    }
    parts.push(size_part);
    parts.push(family);
    Some(parts.join(" "))
}

/// Synthesizes the `font-variant` shorthand from its longhands.
fn font_variant_css(style: &Style) -> Option<String> {
    use j2v_types::style::{FontVariantCaps, FontVariantLigatures, FontVariantNumeric};
    let lig = style.font_variant_ligatures;
    let caps = style.font_variant_caps;
    let numeric = style.font_variant_numeric;
    if lig.is_none() && caps.is_none() && numeric.is_none() {
        return None;
    }
    let caps_normal = caps.is_none_or(|c| c == FontVariantCaps::Normal);
    let numeric_normal = numeric.is_none_or(|n| n == FontVariantNumeric::Normal);
    if lig.is_some_and(|l| l.is_all_off()) && caps_normal && numeric_normal {
        return Some("none".to_string());
    }
    let mut parts: Vec<String> = Vec::new();
    if let Some(l) = lig {
        if l != FontVariantLigatures::Normal {
            parts.push(l.as_css_str());
        }
    }
    if let Some(c) = caps {
        if c != FontVariantCaps::Normal {
            parts.push(c.as_css_str().to_string());
        }
    }
    if let Some(n) = numeric {
        if n != FontVariantNumeric::Normal {
            parts.push(n.as_css_str());
        }
    }
    if parts.is_empty() {
        Some("normal".to_string())
    } else {
        Some(parts.join(" "))
    }
}

fn text_wrap_mode_css(style: &Style) -> Option<String> {
    if let Some(m) = style.text_wrap_mode {
        return Some(m.as_css_str().to_string());
    }
    style.text_wrap.map(|tw| {
        if tw == j2v_types::style::TextWrap::Nowrap {
            "nowrap".to_string()
        } else {
            "wrap".to_string()
        }
    })
}

fn text_wrap_style_css(style: &Style) -> Option<String> {
    if let Some(s) = style.text_wrap_style {
        return Some(s.as_css_str().to_string());
    }
    style.text_wrap.map(|tw| match tw {
        j2v_types::style::TextWrap::Balance => "balance".to_string(),
        j2v_types::style::TextWrap::Pretty => "pretty".to_string(),
        j2v_types::style::TextWrap::Stable => "stable".to_string(),
        _ => "auto".to_string(),
    })
}

fn white_space_collapse_css(style: &Style) -> Option<String> {
    if let Some(c) = style.white_space_collapse {
        return Some(c.as_css_str().to_string());
    }
    style.white_space.map(|ws| {
        use j2v_types::style::WhiteSpace;
        match ws {
            WhiteSpace::Normal | WhiteSpace::Nowrap => "collapse".to_string(),
            WhiteSpace::Pre | WhiteSpace::PreWrap => "preserve".to_string(),
            WhiteSpace::PreLine => "preserve-breaks".to_string(),
        }
    })
}

/// Synthesizes the `border-image` shorthand serialization from its
/// longhands (source formatted as an image layer), falling back to the
/// recorded shorthand string.
fn border_image_css(style: &Style) -> Option<String> {
    if style.border_image_source.is_none()
        && style.border_image_slice.is_none()
        && style.border_image_width.is_none()
        && style.border_image_outset.is_none()
        && style.border_image_repeat.is_none()
    {
        return style.border_image.clone();
    }
    let parts = j2v_types::style_string::BorderImageParts {
        source: style
            .border_image_source
            .as_deref()
            .map(format_image_layers),
        slice: style.border_image_slice.clone(),
        width: style.border_image_width.clone(),
        outset: style.border_image_outset.clone(),
        repeat: style.border_image_repeat.clone(),
        fill: false,
    };
    Some(j2v_types::style_string::serialize_border_image_parts(&parts))
}

/// `list-style` shorthand synthesized from its longhands (initial
/// components omitted), falling back to the recorded shorthand string.
fn list_style_css(style: &Style) -> Option<String> {
    if style.list_style_type.is_none()
        && style.list_style_position.is_none()
        && style.list_style_image.is_none()
    {
        return style.list_style.clone();
    }
    Some(j2v_types::style_string::serialize_list_style_parts(
        style.list_style_type.as_deref().unwrap_or("disc"),
        style
            .list_style_position
            .unwrap_or(j2v_types::style::ListStylePosition::Outside),
        style.list_style_image.as_deref().unwrap_or("none"),
    ))
}

/// `columns` shorthand: the authored canonical string wins (it preserves
/// the slash form); longhand-only styles synthesize width-then-count.
fn columns_css(style: &Style) -> Option<String> {
    if let Some(c) = &style.columns {
        return Some(c.clone());
    }
    if style.column_width.is_none() && style.column_count.is_none() {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    if let Some(w) = &style.column_width {
        let s = fmt_lpa(w);
        if s != "auto" {
            parts.push(s);
        }
    }
    if let Some(c) = &style.column_count {
        if !c.eq_ignore_ascii_case("auto") {
            parts.push(c.clone());
        }
    }
    if parts.is_empty() {
        Some("auto".to_string())
    } else {
        Some(parts.join(" "))
    }
}

/// `column-rule` shorthand synthesized from its longhands (initial
/// `medium`/`none`/`currentcolor` components omitted).
fn column_rule_css(style: &Style) -> Option<String> {
    if style.column_rule_width.is_none()
        && style.column_rule_style.is_none()
        && style.column_rule_color.is_none()
    {
        return style.column_rule.clone();
    }
    let color = style.column_rule_color.as_ref().map(|c| fmt_color(*c));
    Some(j2v_types::style_string::serialize_column_rule_parts(
        style.column_rule_width.as_deref(),
        style.column_rule_style,
        color.as_deref(),
    ))
}

/// Serializes `style`'s computed value for kebab-case property `prop`
/// the way CSSOM (`getComputedStyle`) would. `None` means the property
/// has no recorded value on this style.
pub fn format_computed_property(style: &Style, prop: &str) -> Option<String> {
    let p = prop.trim().to_ascii_lowercase();

    if let Some(v) = logical_direct(style, &p) {
        return Some(v);
    }
    if let Some(v) = logical_axis(style, &p) {
        return Some(v);
    }

    // Recorded multi-keyword raw declarations (alignment overflow
    // modifiers, `display: inline list-item`, two-value `object-fit`)
    // serialize canonically ahead of the typed enum arms.
    if matches!(
        p.as_str(),
        "display"
            | "object-fit"
            | "align-items"
            | "align-self"
            | "align-content"
            | "justify-content"
            | "justify-items"
            | "justify-self"
            | "text-decoration"
            | "text-wrap"
            | "line-clamp"
    ) {
        let nk = norm_key(&p);
        for (k, v) in &style.raw_css_decls {
            if norm_key(k) == nk {
                return Some(if p.starts_with("align-") || p.starts_with("justify-") {
                    align_raw_css(v, &p)
                } else {
                    v.trim().to_string()
                });
            }
        }
    }

    let direct: Option<String> = match p.as_str() {
        // Enums (kebab-case via serde renames).
        "display" => opt_enum(&style.display),
        "flex-direction" => opt_enum(&style.flex_direction),
        "flex-wrap" => opt_enum(&style.flex_wrap),
        "justify-content" => opt_enum(&style.justify_content),
        "align-items" => opt_enum(&style.align_items),
        "align-self" => opt_enum(&style.align_self),
        "align-content" => opt_enum(&style.align_content),
        "flex-flow" => flex_flow_css(style),
        "place-content" => place_css(style, "align-content", "justify-content", "normal", "normal"),
        "place-items" => place_css(style, "align-items", "justify-items", "normal", "normal"),
        "place-self" => place_css(style, "align-self", "justify-self", "auto", "auto"),
        "grid" => grid_css(style),
        "grid-template" => grid_template_css(style, "grid-template"),
        "overflow-inline" => opt_enum(&style.overflow_x.or(style.overflow)),
        "overflow-block" => opt_enum(&style.overflow_y.or(style.overflow)),
        "word-wrap" => opt_enum(&style.overflow_wrap),
        "container" => container_css(style),
        "image-rendering" => opt_enum(&style.image_rendering),
        "empty-cells" => opt_enum(&style.empty_cells),
        "grid-auto-flow" => opt_enum(&style.grid_auto_flow),
        "justify-items" => opt_enum(&style.justify_items),
        "justify-self" => opt_enum(&style.justify_self),
        "box-sizing" => opt_enum(&style.box_sizing),
        "position" => opt_enum(&style.position),
        "visibility" => opt_enum(&style.visibility),
        "font-style" => style.font_style.map(|f| f.as_css_str()),
        "text-align" => opt_enum(&style.text_align),
        "direction" => opt_enum(&style.direction),
        "text-decoration" => opt_enum(&style.text_decoration),
        "overflow" => overflow_shorthand(style),
        "overflow-x" => opt_enum(&style.overflow_x),
        "overflow-y" => opt_enum(&style.overflow_y),
        "border-style" => opt_enum(&style.border_style),
        "border-top-style" => opt_enum(&style.border_top_style),
        "border-right-style" => opt_enum(&style.border_right_style),
        "border-bottom-style" => opt_enum(&style.border_bottom_style),
        "border-left-style" => opt_enum(&style.border_left_style),
        "outline-style" => opt_enum(&style.outline_style),
        "object-fit" => opt_enum(&style.object_fit),
        "background-clip" => opt_str(&style.background_clip),
        // Phase 7: background origin/position axes & border-image.
        "background-origin" => opt_str(&style.background_origin),
        "background-position-x" => opt_str(&style.background_position_x),
        "background-position-y" => opt_str(&style.background_position_y),
        "border-image" => border_image_css(style),
        "border-image-source" => style
            .border_image_source
            .as_deref()
            .map(format_image_layers),
        "border-image-slice" => opt_str(&style.border_image_slice),
        "border-image-width" => opt_str(&style.border_image_width),
        "border-image-outset" => opt_str(&style.border_image_outset),
        "border-image-repeat" => opt_str(&style.border_image_repeat),
        "mask-clip" => opt_str(&style.mask_clip),
        "mask-origin" => opt_str(&style.mask_origin),
        "mask-mode" => opt_str(&style.mask_mode),
        "mask-composite" => opt_str(&style.mask_composite),
        // Phase 8: editorial lists, counters & multi-column.
        "list-style" => list_style_css(style),
        "list-style-type" => opt_str(&style.list_style_type),
        "list-style-position" => opt_enum(&style.list_style_position),
        "list-style-image" => style
            .list_style_image
            .as_deref()
            .map(format_image_layers),
        "counter-reset" => opt_str(&style.counter_reset),
        "counter-increment" => opt_str(&style.counter_increment),
        "counter-set" => opt_str(&style.counter_set),
        "columns" => columns_css(style),
        "column-count" => opt_str(&style.column_count),
        "column-width" => opt_lpa(&style.column_width),
        "column-rule" => column_rule_css(style),
        "column-rule-width" => opt_str(&style.column_rule_width),
        "column-rule-style" => opt_enum(&style.column_rule_style),
        "column-rule-color" => opt_color(&style.column_rule_color),
        "column-span" => opt_enum(&style.column_span),
        "mix-blend-mode" => opt_enum(&style.mix_blend_mode),
        "background-blend-mode" => opt_str(&style.background_blend_mode),
        "isolation" => opt_enum(&style.isolation),
        "font-variant-numeric" => style.font_variant_numeric.map(|f| f.as_css_str()),
        // Phase 6 typography.
        "font" => font_shorthand_css(style),
        "font-stretch" | "font-width" => style
            .font_stretch
            .as_ref()
            .map(|f| f.as_css_str()),
        "font-kerning" => style.font_kerning.map(|f| f.as_css_str().to_string()),
        "font-variant" => font_variant_css(style),
        "font-variant-caps" => style
            .font_variant_caps
            .map(|c| c.as_css_str().to_string()),
        "font-variant-ligatures" => style
            .font_variant_ligatures
            .map(|l| l.as_css_str()),
        "font-variation-settings" => opt_str(&style.font_variation_settings),
        "text-indent" => style.text_indent.as_ref().map(|t| t.as_css_str()),
        "text-align-last" => style
            .text_align_last
            .map(|a| a.as_css_str().to_string()),
        "tab-size" => style.tab_size.as_ref().map(|t| t.as_css_str()),
        "text-decoration-line" => style
            .text_decoration_line
            .map(|l| l.as_css_str()),
        "text-underline-offset" => style
            .text_underline_offset
            .as_ref()
            .map(|o| o.as_css_str()),
        "text-underline-position" => style
            .text_underline_position
            .map(|p| p.as_css_str()),
        "text-decoration-skip-ink" => style
            .text_decoration_skip_ink
            .map(|s| s.as_css_str().to_string()),
        "text-wrap-mode" => text_wrap_mode_css(style),
        "text-wrap-style" => text_wrap_style_css(style),
        "white-space-collapse" => white_space_collapse_css(style),
        "-webkit-text-fill-color" | "webkit-text-fill-color" => {
            opt_color(&style.webkit_text_fill_color)
        }
        "text-transform" => style.text_transform.map(|t| t.as_css_str().to_string()),
        "white-space" => opt_enum(&style.white_space),
        "text-wrap" => opt_enum(&style.text_wrap),
        "text-overflow" => opt_enum(&style.text_overflow),
        "word-break" => opt_enum(&style.word_break),
        "overflow-wrap" => opt_enum(&style.overflow_wrap),
        "text-decoration-style" => opt_enum(&style.text_decoration_style),
        "vertical-align" => opt_enum(&style.vertical_align),
        "border-collapse" => opt_enum(&style.border_collapse),
        "table-layout" => opt_enum(&style.table_layout),
        "caption-side" => opt_enum(&style.caption_side),
        "backface-visibility" => opt_enum(&style.backface_visibility),
        "transform-style" => opt_enum(&style.transform_style),
        "background-repeat" => opt_str(&style.background_repeat),
        "mask-repeat" => opt_str(&style.mask_repeat),
        "mask-type" => opt_enum(&style.mask_type),
        // Lengths with `auto`.
        "flex-basis" => opt_lpa(&style.flex_basis),
        "width" => opt_lpa(&style.width),
        "height" => opt_lpa(&style.height),
        "min-width" => opt_lpa(&style.min_width),
        "min-height" => opt_lpa(&style.min_height),
        "max-width" => opt_lpa(&style.max_width),
        "max-height" => opt_lpa(&style.max_height),
        "margin-top" => opt_lpa(&style.margin_top),
        "margin-right" => opt_lpa(&style.margin_right),
        "margin-bottom" => opt_lpa(&style.margin_bottom),
        "margin-left" => opt_lpa(&style.margin_left),
        "top" => opt_lpa(&style.top),
        "right" => opt_lpa(&style.right),
        "bottom" => opt_lpa(&style.bottom),
        "left" => opt_lpa(&style.left),
        "x" => opt_lpa(&style.x),
        "y" => opt_lpa(&style.y),
        // Plain lengths.
        "font-size" => opt_lp(&style.font_size),
        // Computed `line-height` serializes as a px length: the stored
        // value is a multiplier of the element's own font size.
        "line-height" => style.line_height.as_ref().map(|lh| {
            let fs = match &style.font_size {
                Some(j2v_types::LengthPercentage::Points(px)) => *px,
                _ => 16.0,
            };
            format!("{}px", fmt_num(lh.to_px() * fs))
        }),
        "letter-spacing" => opt_lp(&style.letter_spacing),
        "word-spacing" => opt_lp(&style.word_spacing),
        "padding-top" => opt_lp(&style.padding_top),
        "padding-right" => opt_lp(&style.padding_right),
        "padding-bottom" => opt_lp(&style.padding_bottom),
        "padding-left" => opt_lp(&style.padding_left),
        "row-gap" => opt_lp(&style.row_gap),
        "column-gap" => opt_lp(&style.column_gap),
        "grid-gap" => opt_lp(&style.grid_gap),
        "grid-row-gap" => opt_lp(&style.grid_row_gap),
        "grid-column-gap" => opt_lp(&style.grid_column_gap),
        "border-radius" => border_radius_css(style),
        "border-top-left-radius" => {
            corner_radius_css(&style.border_top_left_radius, &style.border_top_left_radius_y)
        }
        "border-top-right-radius" => {
            corner_radius_css(&style.border_top_right_radius, &style.border_top_right_radius_y)
        }
        "border-bottom-left-radius" => {
            corner_radius_css(
                &style.border_bottom_left_radius,
                &style.border_bottom_left_radius_y,
            )
        }
        "border-bottom-right-radius" => corner_radius_css(
            &style.border_bottom_right_radius,
            &style.border_bottom_right_radius_y,
        ),
        "border-width" => opt_lp(&style.border_width),
        "border-top-width" => opt_lp(&style.border_top_width),
        "border-right-width" => opt_lp(&style.border_right_width),
        "border-bottom-width" => opt_lp(&style.border_bottom_width),
        "border-left-width" => opt_lp(&style.border_left_width),
        "outline-width" => opt_lp(&style.outline_width),
        "outline-offset" => opt_lp(&style.outline_offset),
        "text-stroke-width" => opt_lp(&style.text_stroke_width),
        "-webkit-text-stroke-width" => opt_lp(&style.text_stroke_width),
        "text-decoration-thickness" => opt_lp(&style.text_decoration_thickness),
        "baseline-shift" => opt_lp(&style.baseline_shift),
        "border-spacing" => opt_lp(&style.border_spacing),
        // Colors.
        "color" => opt_color(&style.color),
        "background-color" => opt_color(&style.background_color),
        "border-color" => border_color_css(style),
        "border-top-color" => opt_color(&style.border_top_color),
        "border-right-color" => opt_color(&style.border_right_color),
        "border-bottom-color" => opt_color(&style.border_bottom_color),
        "border-left-color" => opt_color(&style.border_left_color),
        "outline-color" => opt_color(&style.outline_color),
        "text-stroke-color" => opt_color(&style.text_stroke_color),
        "-webkit-text-stroke-color" => opt_color(&style.text_stroke_color),
        "text-decoration-color" => opt_color(&style.text_decoration_color),
        // Numbers.
        "flex-grow" => style.flex_grow.map(fmt_num),
        "flex-shrink" => style.flex_shrink.map(fmt_num),
        "opacity" => style.opacity.map(fmt_num),
        "aspect-ratio" => style.aspect_ratio.map(aspect_ratio_css),
        "order" => style.order.map(|v| v.to_string()),
        "z-index" => style.z_index.map(|v| v.to_string()),
        "line-clamp" => style.line_clamp.map(|v| v.to_string()),
        "max-lines" => style.max_lines.map(|v| v.to_string()),
        // Strings.
        "font-family" => opt_str(&style.font_family),
        "content" => opt_str(&style.content),
        "background" => opt_str(&style.background),
        "box-shadow" => opt_str(&style.box_shadow),
        "transform" => opt_str(&style.transform),
        "object-position" => opt_str(&style.object_position),
        "backdrop-filter" => style
            .backdrop_filter
            .as_deref()
            .map(|s| format_filter_list(s, style.color)),
        "filter" => style
            .filter
            .as_deref()
            .map(|s| format_filter_list(s, style.color)),
        "text-shadow" => opt_str(&style.text_shadow),
        "font-feature-settings" => opt_str(&style.font_feature_settings),
        "grid-template-columns" => style
            .grid_template_columns
            .as_deref()
            .map(|s| format_grid_tracks(s, style, "grid-template-columns")),
        "grid-template-rows" => style
            .grid_template_rows
            .as_deref()
            .map(|s| format_grid_tracks(s, style, "grid-template-rows")),
        "grid-column" => opt_str(&style.grid_column),
        "grid-row" => opt_str(&style.grid_row),
        "grid-auto-columns" => style
            .grid_auto_columns
            .as_deref()
            .map(|s| format_grid_tracks(s, style, "grid-auto-columns")),
        "grid-auto-rows" => style
            .grid_auto_rows
            .as_deref()
            .map(|s| format_grid_tracks(s, style, "grid-auto-rows")),
        "grid-area" => opt_str(&style.grid_area),
        "container-type" => opt_str(&style.container_type),
        "container-name" => opt_str(&style.container_name),
        "transform-origin" => opt_str(&style.transform_origin),
        "translate" => style.translate.as_deref().map(format_translate_css),
        "scale" => style.scale.as_deref().map(format_scale_css),
        "rotate" => style.rotate.as_deref().map(format_rotate_css),
        "transform-box" => opt_str(&style.transform_box),
        "offset" => offset_shorthand_css(style),
        "offset-path" => style.offset_path.as_deref().map(format_offset_path_css),
        "offset-distance" => style
            .offset_distance
            .as_deref()
            .map(format_offset_distance_css),
        "offset-rotate" => style
            .offset_rotate
            .as_deref()
            .map(format_offset_rotate_css),
        "offset-anchor" => opt_str(&style.offset_anchor),
        "offset-position" => opt_str(&style.offset_position),
        "perspective-origin" => opt_str(&style.perspective_origin),
        "background-image" => style
            .background_image
            .as_deref()
            .map(format_image_layers),
        "background-size" => opt_str(&style.background_size),
        "background-position" => opt_str(&style.background_position),
        "clip-path" => opt_str(&style.clip_path),
        "mask" => style.mask.as_deref().map(format_image_layers),
        "mask-image" => style.mask_image.as_deref().map(format_image_layers),
        "mask-size" => opt_str(&style.mask_size),
        "mask-position" => opt_str(&style.mask_position),
        "animation" => opt_str(&style.animation),
        "animation-name" => opt_str(&style.animation_name),
        "animation-duration" => opt_str(&style.animation_duration),
        "animation-timing-function" => opt_str(&style.animation_timing_function),
        "animation-delay" => opt_str(&style.animation_delay),
        "animation-iteration-count" => opt_str(&style.animation_iteration_count),
        "animation-direction" => opt_str(&style.animation_direction),
        "animation-fill-mode" => opt_str(&style.animation_fill_mode),
        "animation-play-state" => opt_str(&style.animation_play_state),
        "animation-composition" => opt_str(&style.animation_composition),
        "text-stroke" => opt_str(&style.text_stroke),
        "-webkit-text-stroke" => opt_str(&style.text_stroke),
        // Shorthands synthesized from component fields.
        "border" => synth_border(
            &style.border,
            &style.border_width,
            &style.border_style,
            &style.border_color,
        ),
        "border-top" => synth_border(
            &style.border_top,
            &style.border_top_width,
            &style.border_top_style,
            &style.border_top_color,
        ),
        "border-right" => synth_border(
            &style.border_right,
            &style.border_right_width,
            &style.border_right_style,
            &style.border_right_color,
        ),
        "border-bottom" => synth_border(
            &style.border_bottom,
            &style.border_bottom_width,
            &style.border_bottom_style,
            &style.border_bottom_color,
        ),
        "border-left" => synth_border(
            &style.border_left,
            &style.border_left_width,
            &style.border_left_style,
            &style.border_left_color,
        ),
        "outline" => synth_border(
            &style.outline,
            &style.outline_width,
            &style.outline_style,
            &style.outline_color,
        ),
        "padding" => padding_shorthand(style),
        "margin" => margin_shorthand(style),
        "gap" => gap_shorthand(style),
        // Special typed fields.
        "font-weight" => style.font_weight.map(|w| w.to_u16().to_string()),
        "perspective" => style.perspective.as_ref().map(|persp| match persp {
            Perspective::Number(n) => format!("{}px", fmt_num(*n)),
            Perspective::Length(s) => {
                let t = s.trim();
                match t.parse::<f32>() {
                    Ok(n) => format!("{}px", fmt_num(n)),
                    Err(_) => t.to_string(),
                }
            }
        }),
        "flex" => match style.flex.as_ref() {
            Some(v) => value_to_css(v).map(|s| flex_css(&s)),
            None => None,
        },
        "grid-column-start" => style.grid_column_start.as_ref().map(grid_placement_css),
        "grid-column-end" => style.grid_column_end.as_ref().map(grid_placement_css),
        "grid-row-start" => style.grid_row_start.as_ref().map(grid_placement_css),
        "grid-row-end" => style.grid_row_end.as_ref().map(grid_placement_css),
        "grid-template-areas" => match style.grid_template_areas.as_ref() {
            Some(GridTemplateAreasValue::Single(s)) => Some(s.clone()),
            Some(GridTemplateAreasValue::Multiple(rows)) => Some(rows.join(" ")),
            None => None,
        },
        _ => None,
    };
    if direct.is_some() {
        return direct;
    }

    // Deferred raw declarations (`var()`/math/logical before compute).
    let nk = norm_key(&p);
    for (k, v) in &style.raw_css_decls {
        if norm_key(k) == nk {
            return Some(v.trim().to_string());
        }
    }
    // CSS-wide keywords recorded instead of a typed value.
    for (k, v) in &style.css_keywords {
        if norm_key(k) == nk {
            return Some(v.as_str().to_string());
        }
    }
    // Generic fallback: any typed field the explicit arms missed still
    // serializes from its serde (camelCase) key rather than vanishing.
    if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(style) {
        if let Some(v) = map.get(&kebab_to_camel_local(&p)) {
            return value_to_css(v);
        }
        if let Some(v) = map.get(p.as_str()) {
            return value_to_css(v);
        }
    }
    None
}

fn grid_placement_css(v: &GridPlacementValue) -> String {
    match v {
        GridPlacementValue::Index(i) => i.to_string(),
        GridPlacementValue::Custom(s) => s.clone(),
    }
}

// ---------------------------------------------------------------------------
// Tolerant value comparator
// ---------------------------------------------------------------------------

fn normalize_css(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for c in s.trim().chars() {
        if c.is_whitespace() {
            if !out.is_empty() && !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(c.to_ascii_lowercase());
            last_space = false;
        }
    }
    out.replace(", ", ",")
        .replace("( ", "(")
        .replace(" )", ")")
        .replace(" / ", "/")
        .replace(" /", "/")
        .replace("/ ", "/")
}

fn top_level_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                if depth > 0 {
                    depth -= 1;
                }
                cur.push(ch);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn colors_equivalent(a: &str, b: &str) -> bool {
    let (Some(ca), Some(cb)) = (Color::parse(a), Color::parse(b)) else {
        return false;
    };
    let tol = 1.5 / 255.0;
    (ca.r - cb.r).abs() <= tol
        && (ca.g - cb.g).abs() <= tol
        && (ca.b - cb.b).abs() <= tol
        && (ca.a - cb.a).abs() <= tol
}

fn parse_number_unit(token: &str) -> Option<(f64, String)> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let mut split_at = t.len();
    for (i, c) in t.char_indices() {
        if c.is_ascii_alphabetic() || c == '%' {
            split_at = i;
            break;
        }
    }
    let (num_str, unit) = t.split_at(split_at);
    let value: f64 = num_str.trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    Some((value, unit.trim().to_ascii_lowercase()))
}

fn parse_ratio_or_number(s: &str) -> Option<f64> {
    let t = s.trim();
    if let Some((a, b)) = t.split_once('/') {
        if a.contains('(') || b.contains('(') {
            return None;
        }
        let den: f64 = b.trim().parse().ok()?;
        if den == 0.0 {
            return None;
        }
        let num: f64 = a.trim().parse().ok()?;
        let v = num / den;
        return if v.is_finite() { Some(v) } else { None };
    }
    let v: f64 = t.parse().ok()?;
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn unit_tolerance(unit: &str) -> f64 {
    match unit {
        "" => 0.01,
        _ => 0.05,
    }
}

fn font_weight_number(token: &str) -> Option<f64> {
    match token {
        "normal" => Some(400.0),
        "bold" => Some(700.0),
        _ => None,
    }
}

fn split_function(token: &str) -> Option<(&str, &str)> {
    let open = token.find('(')?;
    if !token.ends_with(')') {
        return None;
    }
    Some((&token[..open], &token[open + 1..token.len() - 1]))
}

fn split_top_level_commas(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn is_zero_token(token: &str) -> bool {
    parse_number_unit(token).is_some_and(|(v, _)| v == 0.0)
}

fn angle_to_deg(value: f64, unit: &str) -> Option<f64> {
    match unit {
        "deg" => Some(value),
        "grad" => Some(value * 0.9),
        "rad" => Some(value * 180.0 / std::f64::consts::PI),
        "turn" => Some(value * 360.0),
        _ => None,
    }
}

/// Corner directions are unordered (`to left bottom` == `to bottom left`).
fn gradient_direction_equivalent(a: &str, b: &str) -> bool {
    let is_dir = |t: &str| matches!(t, "top" | "bottom" | "left" | "right");
    let ta: Vec<&str> = a.split(' ').collect();
    let tb: Vec<&str> = b.split(' ').collect();
    ta.len() == tb.len()
        && ta.len() >= 2
        && ta[0] == "to"
        && tb[0] == "to"
        && ta[1..].iter().all(|t| is_dir(t))
        && tb[1..].iter().all(|t| is_dir(t))
        && ta[1..].iter().collect::<std::collections::HashSet<_>>()
            == tb[1..].iter().collect::<std::collections::HashSet<_>>()
}

fn tokens_equivalent(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if colors_equivalent(a, b) {
        return true;
    }
    // Font-weight keywords vs the numeric CSSOM serialization.
    if let Some(wa) = font_weight_number(a) {
        if let Ok(wb) = b.parse::<f64>() {
            return (wa - wb).abs() <= 0.01;
        }
    }
    if let Some(wb) = font_weight_number(b) {
        if let Ok(wa) = a.parse::<f64>() {
            return (wa - wb).abs() <= 0.01;
        }
    }
    // Functional notation (`rgb(...)`, `translate(...)`, `calc(...)`):
    // same name, comma-separated arguments compared recursively with
    // the same tolerances. Only functions whose CSS grammar omits a
    // trailing zero second argument (`translate`, `skew`) may drop it.
    if let (Some((name_a, args_a)), Some((name_b, args_b))) = (split_function(a), split_function(b))
    {
        if name_a != name_b {
            return false;
        }
        let mut parts_a = split_top_level_commas(args_a);
        let mut parts_b = split_top_level_commas(args_b);
        let allows_trailing_zero_omission = matches!(name_a, "translate" | "skew");
        if allows_trailing_zero_omission {
            while parts_a.len() > parts_b.len()
                && parts_a.last().is_some_and(|t| is_zero_token(t.trim()))
            {
                parts_a.pop();
            }
            while parts_b.len() > parts_a.len()
                && parts_b.last().is_some_and(|t| is_zero_token(t.trim()))
            {
                parts_b.pop();
            }
        }
        if parts_a.len() != parts_b.len() {
            return false;
        }
        return parts_a
            .iter()
            .zip(&parts_b)
            .all(|(x, y)| css_values_equivalent(x, y));
    }
    // Ratios (`16/9`) vs unitless numbers, or ratio vs ratio.
    if (a.contains('/') || b.contains('/')) && !a.contains('(') && !b.contains('(') {
        if let (Some(va), Some(vb)) = (parse_ratio_or_number(a), parse_ratio_or_number(b)) {
            return (va - vb).abs() <= 0.01;
        }
    }
    // Numeric tokens: units must match exactly (never px vs %, px vs
    // em), except angle units which canonicalize to degrees and zero
    // lengths (`0` == `0px`, never `0%`).
    if let (Some((va, ua)), Some((vb, ub))) = (parse_number_unit(a), parse_number_unit(b)) {
        if ua != ub {
            // Zero lengths are equivalent across length units (`0` == `0px`),
            // but percentages (`0%`) are a distinct CSS type.
            let len_units = [
                "", "px", "em", "rem", "vw", "vh", "vmin", "vmax", "cm", "mm", "in", "pt", "pc",
                "ch", "ex", "svw", "svh", "lvw", "lvh", "dvw", "dvh",
            ];
            if va == 0.0
                && vb == 0.0
                && len_units.contains(&ua.as_str())
                && len_units.contains(&ub.as_str())
            {
                return true;
            }
            return match (angle_to_deg(va, &ua), angle_to_deg(vb, &ub)) {
                (Some(da), Some(db)) => (da - db).abs() <= 0.05,
                _ => false,
            };
        }
        return (va - vb).abs() <= unit_tolerance(&ua);
    }
    false
}

/// Compares an actual CSSOM-serialized value against an expected WPT
/// value: case-insensitive, whitespace-normalized, with tight numeric
/// tolerances (`±0.05` for `px`/`deg`/other dimensioned units, `±0.01`
/// for unitless floats and ratios, `±1.5/255` per RGB channel) and no
/// cross-unit confusion.
pub fn css_values_equivalent(actual: &str, expected: &str) -> bool {
    let na = normalize_css(actual);
    let nb = normalize_css(expected);
    if na == nb {
        return true;
    }
    if colors_equivalent(&na, &nb) {
        return true;
    }
    // Whole-value unitless numbers / ratios (e.g. `16 / 9` vs `1.7778`).
    if let (Some(va), Some(vb)) = (parse_ratio_or_number(&na), parse_ratio_or_number(&nb)) {
        if !na.contains('(') && !nb.contains('(') {
            return (va - vb).abs() <= 0.01;
        }
    }
    if gradient_direction_equivalent(&na, &nb) {
        return true;
    }
    let ta = top_level_tokens(&na);
    let tb = top_level_tokens(&nb);
    if ta.len() != tb.len() {
        return false;
    }
    ta.iter()
        .zip(tb.iter())
        .all(|(x, y)| tokens_equivalent(x, y))
}

// ---------------------------------------------------------------------------
// Test-only CSSOM canonicalization for `filter`, `backdrop-filter`, gradients
// ---------------------------------------------------------------------------

fn parse_filter_factor(arg: &str) -> Option<f32> {
    let t = arg.trim();
    if let Some(pct) = t.strip_suffix('%') {
        pct.trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v / 100.0)
    } else {
        t.parse::<f32>().ok().filter(|v| v.is_finite())
    }
}

fn norm_length_zero_px(tok: &str) -> String {
    let t = tok.trim();
    if t == "0" || t == "+0" || t == "-0" {
        return "0px".to_string();
    }
    if let Some((v, u)) = parse_number_unit(t) {
        if v == 0.0 && u.is_empty() {
            return "0px".to_string();
        }
        return format!("{}{u}", fmt_num(v as f32));
    }
    t.to_string()
}

fn format_filter_list(raw: &str, current_color: Option<Color>) -> String {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("none") {
        return "none".to_string();
    }
    let tokens = top_level_tokens(trimmed);
    let mut out = Vec::with_capacity(tokens.len());
    for tok in &tokens {
        let Some((name, inner)) = split_function(tok) else {
            out.push(tok.clone());
            continue;
        };
        let lname = name.trim().to_ascii_lowercase();
        let arg = inner.trim();
        let formatted = match lname.as_str() {
            "blur" => {
                if arg.is_empty() {
                    "blur(0px)".to_string()
                } else if let Some((v, u)) = parse_number_unit(arg) {
                    let clamped = v.max(0.0) as f32;
                    if clamped == 0.0 {
                        "blur(0px)".to_string()
                    } else {
                        format!("blur({}{u})", fmt_num(clamped))
                    }
                } else {
                    format!("blur({arg})")
                }
            }
            "brightness" | "contrast" | "saturate" => {
                if arg.is_empty() {
                    format!("{lname}(1)")
                } else if let Some(v) = parse_filter_factor(arg) {
                    format!("{lname}({})", fmt_num(v.max(0.0)))
                } else {
                    format!("{lname}({arg})")
                }
            }
            "grayscale" | "invert" | "opacity" | "sepia" => {
                if arg.is_empty() {
                    format!("{lname}(1)")
                } else if let Some(v) = parse_filter_factor(arg) {
                    format!("{lname}({})", fmt_num(v.clamp(0.0, 1.0)))
                } else {
                    format!("{lname}({arg})")
                }
            }
            "hue-rotate" => {
                if arg.is_empty() {
                    "hue-rotate(0deg)".to_string()
                } else if let Some((v, u)) = parse_number_unit(arg) {
                    if v == 0.0 {
                        "hue-rotate(0deg)".to_string()
                    } else if let Some(deg) = angle_to_deg(v, &u) {
                        format!("hue-rotate({}deg)", fmt_num(deg as f32))
                    } else {
                        format!("hue-rotate({arg})")
                    }
                } else {
                    format!("hue-rotate({arg})")
                }
            }
            "drop-shadow" => {
                let parts = top_level_tokens(arg);
                let mut color: Option<Color> = None;
                let mut lengths: Vec<String> = Vec::new();
                for (idx, p) in parts.iter().enumerate() {
                    if color.is_none()
                        && (idx == 0 || idx + 1 == parts.len())
                        && parse_number_unit(p).is_none()
                    {
                        if let Some(c) = Color::parse(p) {
                            color = Some(c);
                            continue;
                        }
                    }
                    lengths.push(norm_length_zero_px(p));
                }
                if lengths.len() == 2 || lengths.len() == 3 {
                    let c = color.unwrap_or_else(|| current_color.unwrap_or(Color::BLACK));
                    let blur = lengths.get(2).cloned().unwrap_or_else(|| "0px".to_string());
                    format!(
                        "drop-shadow({} {} {} {})",
                        fmt_color(c),
                        lengths[0],
                        lengths[1],
                        blur
                    )
                } else {
                    format!("drop-shadow({arg})")
                }
            }
            "url" => {
                let unquoted = arg
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .or_else(|| arg.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
                    .unwrap_or(arg);
                format!("url(\"{unquoted}\")")
            }
            _ => tok.clone(),
        };
        out.push(formatted);
    }
    out.join(" ")
}

#[derive(Clone)]
enum GradPosAxis {
    Percent(f32),
    Token(String),
}

impl GradPosAxis {
    fn to_css(&self) -> String {
        match self {
            GradPosAxis::Percent(p) => format!("{}%", fmt_num(*p)),
            GradPosAxis::Token(t) => t.clone(),
        }
    }
}

fn grad_pos_kw(tok: &str) -> Option<&'static str> {
    match tok.to_ascii_lowercase().as_str() {
        "left" => Some("left"),
        "right" => Some("right"),
        "top" => Some("top"),
        "bottom" => Some("bottom"),
        "center" => Some("center"),
        _ => None,
    }
}

fn grad_pos_kw_base(kw: &str) -> (bool, f32) {
    match kw {
        "left" => (true, 0.0),
        "right" => (true, 100.0),
        "top" => (false, 0.0),
        "bottom" => (false, 100.0),
        _ => (true, 50.0),
    }
}

fn grad_pos_val(tok: &str) -> Option<GradPosAxis> {
    let t = tok.trim();
    if t == "0" || t == "+0" || t == "-0" {
        return Some(GradPosAxis::Percent(0.0));
    }
    if let Some(pct) = t.strip_suffix('%') {
        return pct
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(GradPosAxis::Percent);
    }
    if t.to_ascii_lowercase().starts_with("calc(") && t.ends_with(')') {
        return Some(GradPosAxis::Token(t.to_string()));
    }
    let (v, u) = parse_number_unit(t)?;
    if u.is_empty() {
        return None;
    }
    Some(GradPosAxis::Token(format!("{}{u}", fmt_num(v as f32))))
}

fn grad_pos_with_offset(base_pct: f32, off: &str) -> Option<GradPosAxis> {
    match grad_pos_val(off)? {
        GradPosAxis::Percent(p) => Some(GradPosAxis::Percent(if base_pct >= 100.0 {
            100.0 - p
        } else {
            p
        })),
        GradPosAxis::Token(tok) => Some(GradPosAxis::Token(if base_pct >= 100.0 {
            if let Some(rest) = tok.strip_prefix('-') {
                format!("calc(100% + {rest})")
            } else {
                format!("calc(100% - {tok})")
            }
        } else {
            tok
        })),
    }
}

fn canonicalize_gradient_position(tokens: &[String]) -> Option<String> {
    let kw = |i: usize| tokens.get(i).and_then(|t| grad_pos_kw(t));
    let val = |i: usize| tokens.get(i).and_then(|t| grad_pos_val(t));
    let (x, y) = match tokens.len() {
        1 => {
            if let Some(k) = kw(0) {
                let (is_x, base) = grad_pos_kw_base(k);
                if k == "center" {
                    (GradPosAxis::Percent(50.0), GradPosAxis::Percent(50.0))
                } else if is_x {
                    (GradPosAxis::Percent(base), GradPosAxis::Percent(50.0))
                } else {
                    (GradPosAxis::Percent(50.0), GradPosAxis::Percent(base))
                }
            } else {
                (val(0)?, GradPosAxis::Percent(50.0))
            }
        }
        2 => match (kw(0), kw(1), val(0), val(1)) {
            (Some(a), Some(b), _, _) => {
                let (ax, bx) = (grad_pos_kw_base(a), grad_pos_kw_base(b));
                if a == "center" && b == "center" {
                    (GradPosAxis::Percent(50.0), GradPosAxis::Percent(50.0))
                } else if ax.0 && a != "center" {
                    (
                        GradPosAxis::Percent(ax.1),
                        GradPosAxis::Percent(if b == "center" { 50.0 } else { bx.1 }),
                    )
                } else if !ax.0 && a != "center" {
                    (
                        GradPosAxis::Percent(if b == "center" { 50.0 } else { bx.1 }),
                        GradPosAxis::Percent(ax.1),
                    )
                } else if bx.0 && b != "center" {
                    (GradPosAxis::Percent(bx.1), GradPosAxis::Percent(50.0))
                } else if !bx.0 && b != "center" {
                    (GradPosAxis::Percent(50.0), GradPosAxis::Percent(bx.1))
                } else {
                    return None;
                }
            }
            (Some(a), None, _, Some(v)) => {
                let (is_x, base) = grad_pos_kw_base(a);
                if a == "center" {
                    (GradPosAxis::Percent(50.0), v)
                } else if is_x {
                    (GradPosAxis::Percent(base), v)
                } else {
                    (v, GradPosAxis::Percent(base))
                }
            }
            (None, Some(b), Some(v), _) => {
                let (is_x, base) = grad_pos_kw_base(b);
                if b == "center" {
                    (v, GradPosAxis::Percent(50.0))
                } else if is_x {
                    (GradPosAxis::Percent(base), v)
                } else {
                    (v, GradPosAxis::Percent(base))
                }
            }
            (None, None, Some(x), Some(y)) => (x, y),
            _ => return None,
        },
        3 => {
            if let (Some(a), Some(off), Some(b)) = (kw(0), tokens.get(1), kw(2)) {
                if a != "center" {
                    let (a_is_x, a_base) = grad_pos_kw_base(a);
                    let (b_is_x, b_base) = grad_pos_kw_base(b);
                    if b == "center" || b_is_x != a_is_x {
                        let with_off = grad_pos_with_offset(a_base, off)?;
                        let other = GradPosAxis::Percent(if b == "center" { 50.0 } else { b_base });
                        if a_is_x {
                            (with_off, other)
                        } else {
                            (other, with_off)
                        }
                    } else {
                        return None;
                    }
                } else {
                    return None;
                }
            } else if let (Some(a), Some(b), Some(off)) = (kw(0), kw(1), tokens.get(2)) {
                if b != "center" {
                    let (a_is_x, a_base) = grad_pos_kw_base(a);
                    let (b_is_x, b_base) = grad_pos_kw_base(b);
                    if a == "center" || b_is_x != a_is_x {
                        let with_off = grad_pos_with_offset(b_base, off)?;
                        let other = GradPosAxis::Percent(if a == "center" { 50.0 } else { a_base });
                        if b_is_x {
                            (with_off, other)
                        } else {
                            (other, with_off)
                        }
                    } else {
                        return None;
                    }
                } else {
                    return None;
                }
            } else {
                return None;
            }
        }
        4 => {
            let (a, b) = (kw(0)?, kw(2)?);
            if a == "center" || b == "center" {
                return None;
            }
            let (a_is_x, a_base) = grad_pos_kw_base(a);
            let (b_is_x, b_base) = grad_pos_kw_base(b);
            if a_is_x == b_is_x {
                return None;
            }
            let va = grad_pos_with_offset(a_base, &tokens[1])?;
            let vb = grad_pos_with_offset(b_base, &tokens[3])?;
            if a_is_x {
                (va, vb)
            } else {
                (vb, va)
            }
        }
        _ => return None,
    };
    Some(format!("{} {}", x.to_css(), y.to_css()))
}

fn canonicalize_radial_before_at(tokens: &[String], is_radial: bool) -> Vec<String> {
    let normed: Vec<String> = tokens
        .iter()
        .map(|t| {
            if t == "0" || t == "+0" || t == "-0" {
                "0px".to_string()
            } else {
                t.clone()
            }
        })
        .collect();
    if is_radial {
        if normed.len() == 2
            && normed[0].eq_ignore_ascii_case("circle")
            && parse_number_unit(&normed[1]).is_some()
        {
            return vec![normed[1].clone()];
        }
        if normed.len() == 3
            && normed[0].eq_ignore_ascii_case("ellipse")
            && parse_number_unit(&normed[1]).is_some()
            && parse_number_unit(&normed[2]).is_some()
        {
            return vec![normed[1].clone(), normed[2].clone()];
        }
    }
    normed
}

fn format_gradient_fn(lname: &str, inner: &str) -> String {
    let args = split_top_level_commas(inner);
    if args.is_empty() {
        return format!("{lname}({inner})");
    }
    let is_radial = lname.contains("radial");
    let mut formatted_args = Vec::with_capacity(args.len());
    for (idx, arg) in args.iter().enumerate() {
        let tokens = top_level_tokens(arg.trim());
        if tokens.is_empty() {
            continue;
        }
        if idx == 0 {
            if let Some(at_pos) = tokens.iter().position(|t| t.eq_ignore_ascii_case("at")) {
                let before = canonicalize_radial_before_at(&tokens[..at_pos], is_radial);
                let after = canonicalize_gradient_position(&tokens[at_pos + 1..])
                    .unwrap_or_else(|| tokens[at_pos + 1..].join(" "));
                let mut parts = before;
                parts.push("at".to_string());
                parts.push(after);
                formatted_args.push(parts.join(" "));
                continue;
            }
            if is_radial
                && (tokens[0].eq_ignore_ascii_case("circle")
                    || tokens[0].eq_ignore_ascii_case("ellipse"))
            {
                let before = canonicalize_radial_before_at(&tokens, true);
                formatted_args.push(before.join(" "));
                continue;
            }
        }
        // Color stop (or color hint): normalize leading color token if present.
        let mut stop_tokens = tokens;
        if parse_number_unit(&stop_tokens[0]).is_none() {
            if let Some(c) = Color::parse(&stop_tokens[0]) {
                stop_tokens[0] = fmt_color(c);
            }
        }
        formatted_args.push(stop_tokens.join(" "));
    }
    format!("{lname}({})", formatted_args.join(", "))
}

fn format_image_layers(raw: &str) -> String {
    let layers = split_top_level_commas(raw);
    let mut out_layers = Vec::with_capacity(layers.len());
    for layer in &layers {
        let tokens = top_level_tokens(layer.trim());
        let mut out_tokens = Vec::with_capacity(tokens.len());
        for tok in &tokens {
            if let Some((name, inner)) = split_function(tok) {
                let lname = name.trim().to_ascii_lowercase();
                if matches!(
                    lname.as_str(),
                    "linear-gradient"
                        | "repeating-linear-gradient"
                        | "radial-gradient"
                        | "repeating-radial-gradient"
                        | "conic-gradient"
                        | "repeating-conic-gradient"
                ) {
                    out_tokens.push(format_gradient_fn(&lname, inner));
                    continue;
                }
            }
            out_tokens.push(tok.clone());
        }
        out_layers.push(out_tokens.join(" "));
    }
    out_layers.join(", ")
}
