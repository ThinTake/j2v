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
        top: convert_margin(style.top),
        right: convert_margin(style.right),
        bottom: convert_margin(style.bottom),
        left: convert_margin(style.left),
    };

    tf_style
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
        Some(LengthPercentageAuto::Auto) | None => tf::LengthPercentageAuto::Auto,
    }
}
