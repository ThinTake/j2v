use j2v_types::style as j2v_style;
use j2v_types::values::LengthPercentageAuto;
use taffy::prelude as tf;

pub fn convert_style(style: &j2v_style::Style) -> tf::Style {
    let mut tf_style = tf::Style::default();

    // 1. Display & Flex Direction
    tf_style.display = match style.display {
        Some(j2v_style::Display::Flex) => tf::Display::Flex,
        Some(j2v_style::Display::Grid) => tf::Display::Grid,
        Some(j2v_style::Display::None) => tf::Display::None,
        None => tf::Display::Flex,
    };

    tf_style.flex_direction = match style.flex_direction {
        Some(j2v_style::FlexDirection::Row) => tf::FlexDirection::Row,
        Some(j2v_style::FlexDirection::Column) => tf::FlexDirection::Column,
        Some(j2v_style::FlexDirection::RowReverse) => tf::FlexDirection::RowReverse,
        Some(j2v_style::FlexDirection::ColumnReverse) => tf::FlexDirection::ColumnReverse,
        None => tf::FlexDirection::Row,
    };

    tf_style.flex_wrap = match style.flex_wrap {
        Some(j2v_style::FlexWrap::Wrap) => tf::FlexWrap::Wrap,
        Some(j2v_style::FlexWrap::WrapReverse) => tf::FlexWrap::WrapReverse,
        Some(j2v_style::FlexWrap::Nowrap) | None => tf::FlexWrap::NoWrap,
    };


    // 2. Alignment & Distribution
    tf_style.justify_content = style.justify_content.map(|j| match j {
        j2v_style::JustifyContent::FlexStart => tf::JustifyContent::FlexStart,
        j2v_style::JustifyContent::FlexEnd => tf::JustifyContent::FlexEnd,
        j2v_style::JustifyContent::Center => tf::JustifyContent::Center,
        j2v_style::JustifyContent::SpaceBetween => tf::JustifyContent::SpaceBetween,
        j2v_style::JustifyContent::SpaceAround => tf::JustifyContent::SpaceAround,
        j2v_style::JustifyContent::SpaceEvenly => tf::JustifyContent::SpaceEvenly,
    });

    tf_style.align_items = style.align_items.map(|a| match a {
        j2v_style::AlignItems::FlexStart => tf::AlignItems::FlexStart,
        j2v_style::AlignItems::FlexEnd => tf::AlignItems::FlexEnd,
        j2v_style::AlignItems::Center => tf::AlignItems::Center,
        j2v_style::AlignItems::Baseline => tf::AlignItems::Baseline,
        j2v_style::AlignItems::Stretch => tf::AlignItems::Stretch,
    });

    tf_style.align_self = style.align_self.and_then(|a| match a {
        j2v_style::AlignSelf::Auto => None,
        j2v_style::AlignSelf::FlexStart => Some(tf::AlignSelf::FlexStart),
        j2v_style::AlignSelf::FlexEnd => Some(tf::AlignSelf::FlexEnd),
        j2v_style::AlignSelf::Center => Some(tf::AlignSelf::Center),
        j2v_style::AlignSelf::Baseline => Some(tf::AlignSelf::Baseline),
        j2v_style::AlignSelf::Stretch => Some(tf::AlignSelf::Stretch),
    });

    tf_style.align_content = style.align_content.map(|a| match a {
        j2v_style::AlignContent::FlexStart => tf::AlignContent::FlexStart,
        j2v_style::AlignContent::FlexEnd => tf::AlignContent::FlexEnd,
        j2v_style::AlignContent::Center => tf::AlignContent::Center,
        j2v_style::AlignContent::SpaceBetween => tf::AlignContent::SpaceBetween,
        j2v_style::AlignContent::SpaceAround => tf::AlignContent::SpaceAround,
        j2v_style::AlignContent::Stretch => tf::AlignContent::Stretch,
    });

    // 3. Dimensions
    tf_style.size = tf::Size {
        width: convert_dimension(style.width),
        height: convert_dimension(style.height),
    };
    tf_style.min_size = tf::Size {
        width: convert_dimension(style.min_width),
        height: convert_dimension(style.min_height),
    };
    tf_style.max_size = tf::Size {
        width: convert_dimension(style.max_width),
        height: convert_dimension(style.max_height),
    };
    tf_style.aspect_ratio = style.aspect_ratio;

    // 4. Flex Factors
    if let Some(grow) = style.flex_grow {
        tf_style.flex_grow = grow;
    }
    if let Some(shrink) = style.flex_shrink {
        tf_style.flex_shrink = shrink;
    }
    tf_style.flex_basis = convert_dimension(style.flex_basis);

    // 5. Gap
    let gap_val = convert_length(style.gap);
    tf_style.gap = tf::Size {
        width: style.column_gap.map(|cg| convert_length(Some(cg))).unwrap_or(gap_val),
        height: style.row_gap.map(|rg| convert_length(Some(rg))).unwrap_or(gap_val),
    };

    // 6. Padding
    let p_all = convert_length(style.padding);
    tf_style.padding = tf::Rect {
        top: style.padding_top.map(|p| convert_length(Some(p))).unwrap_or(p_all),
        right: style.padding_right.map(|p| convert_length(Some(p))).unwrap_or(p_all),
        bottom: style.padding_bottom.map(|p| convert_length(Some(p))).unwrap_or(p_all),
        left: style.padding_left.map(|p| convert_length(Some(p))).unwrap_or(p_all),
    };

    // 7. Margin
    let m_all = convert_margin(style.margin);
    tf_style.margin = tf::Rect {
        top: style.margin_top.map(|m| convert_margin(Some(m))).unwrap_or(m_all),
        right: style.margin_right.map(|m| convert_margin(Some(m))).unwrap_or(m_all),
        bottom: style.margin_bottom.map(|m| convert_margin(Some(m))).unwrap_or(m_all),
        left: style.margin_left.map(|m| convert_margin(Some(m))).unwrap_or(m_all),
    };

    // 8. Positioning
    tf_style.position = match style.position {
        Some(j2v_style::Position::Absolute) => tf::Position::Absolute,
        _ => tf::Position::Relative,
    };

    tf_style.inset = tf::Rect {
        top: convert_inset(style.top),
        right: convert_inset(style.right),
        bottom: convert_inset(style.bottom),
        left: convert_inset(style.left),
    };

    // 9. Grid Templates & Item Placements
    if let Some(ref cols) = style.grid_template_columns {
        tf_style.grid_template_columns = parse_grid_template(cols);
    }
    if let Some(ref rows) = style.grid_template_rows {
        tf_style.grid_template_rows = parse_grid_template(rows);
    }
    if let Some(ref gc) = style.grid_column {
        tf_style.grid_column = parse_grid_placement(gc);
    }
    if let Some(ref gr) = style.grid_row {
        tf_style.grid_row = parse_grid_placement(gr);
    }

    tf_style
}

fn parse_grid_template(s: &str) -> Vec<tf::TrackSizingFunction> {
    let trimmed = s.trim();
    if trimmed.starts_with("repeat(") && trimmed.ends_with(')') {
        let inner = &trimmed[7..trimmed.len() - 1];
        let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() == 2 {
            if let Ok(count) = parts[0].parse::<usize>() {
                let track = parse_single_track(parts[1]);
                return vec![track; count];
            }
        }
    }

    trimmed.split_whitespace().map(parse_single_track).collect()
}

fn parse_single_track(token: &str) -> tf::TrackSizingFunction {
    let t = token.trim();
    if t.eq_ignore_ascii_case("auto") {
        tf::auto()
    } else if t.ends_with("fr") {
        let val = t.trim_end_matches("fr").parse::<f32>().unwrap_or(1.0);
        tf::fr(val)
    } else if t.ends_with('%') {
        let pct = t.trim_end_matches('%').parse::<f32>().unwrap_or(0.0) / 100.0;
        tf::percent(pct)
    } else if t.ends_with("px") {
        let px = t.trim_end_matches("px").parse::<f32>().unwrap_or(0.0);
        tf::length(px)
    } else if let Ok(num) = t.parse::<f32>() {
        tf::length(num)
    } else {
        tf::fr(1.0f32)
    }
}

fn parse_grid_placement(s: &str) -> tf::Line<tf::GridPlacement> {
    let s = s.trim();
    if s.starts_with("span ") {
        let count = s[5..].trim().parse::<u16>().unwrap_or(1);
        tf::Line {
            start: tf::span(count),
            end: tf::GridPlacement::Auto,
        }
    } else if s.contains('/') {
        let parts: Vec<&str> = s.split('/').map(|p| p.trim()).collect();
        let start = parse_single_placement(parts[0]);
        let end = parse_single_placement(parts.get(1).unwrap_or(&"auto"));
        tf::Line { start, end }
    } else {
        let p = parse_single_placement(s);
        tf::Line {
            start: p,
            end: tf::GridPlacement::Auto,
        }
    }
}

fn parse_single_placement(token: &str) -> tf::GridPlacement {
    let t = token.trim();
    if t.eq_ignore_ascii_case("auto") {
        tf::GridPlacement::Auto
    } else if t.starts_with("span ") {
        let count = t[5..].trim().parse::<u16>().unwrap_or(1);
        tf::span(count)
    } else if let Ok(num) = t.parse::<i16>() {
        tf::line(num)
    } else {
        tf::GridPlacement::Auto
    }
}

fn convert_dimension(dim: Option<LengthPercentageAuto>) -> tf::Dimension {
    match dim {
        Some(LengthPercentageAuto::Points(pts)) => tf::Dimension::Length(pts),
        Some(LengthPercentageAuto::Percent(pct)) => tf::Dimension::Percent(pct),
        Some(LengthPercentageAuto::Auto) | None => tf::Dimension::Auto,
    }
}

fn convert_length(len: Option<j2v_types::values::LengthPercentage>) -> tf::LengthPercentage {
    match len {
        Some(j2v_types::values::LengthPercentage::Points(pts)) => tf::LengthPercentage::Length(pts),
        Some(j2v_types::values::LengthPercentage::Percent(pct)) => tf::LengthPercentage::Percent(pct),
        None => tf::LengthPercentage::Length(0.0),
    }
}

fn convert_margin(len: Option<LengthPercentageAuto>) -> tf::LengthPercentageAuto {
    match len {
        Some(LengthPercentageAuto::Points(pts)) => tf::LengthPercentageAuto::Length(pts),
        Some(LengthPercentageAuto::Percent(pct)) => tf::LengthPercentageAuto::Percent(pct),
        Some(LengthPercentageAuto::Auto) => tf::LengthPercentageAuto::Auto,
        None => tf::LengthPercentageAuto::Length(0.0),
    }
}

fn convert_inset(len: Option<LengthPercentageAuto>) -> tf::LengthPercentageAuto {
    match len {
        Some(LengthPercentageAuto::Points(pts)) => tf::LengthPercentageAuto::Length(pts),
        Some(LengthPercentageAuto::Percent(pct)) => tf::LengthPercentageAuto::Percent(pct),
        Some(LengthPercentageAuto::Auto) | None => tf::LengthPercentageAuto::Auto,
    }
}
