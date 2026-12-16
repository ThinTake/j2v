use j2v_types::style as j2v_style;
use j2v_types::values::{LengthPercentageAuto, MixedLengthCalc};
use taffy::prelude as tf;
use taffy::style::Overflow as TaffyOverflow;
use taffy::geometry::Point as TaffyPoint;

/// Arena of mixed-unit `calc()` expressions referenced by Taffy `CalcHandle`s
/// baked into converted styles. Taffy 0.16 `CompactLength::calc` asserts the
/// handle is non-zero with its low 3 bits clear (tag space), so indices are
/// encoded as `CalcHandle::from_bits((idx + 1) << 3)` and decoded with the
/// official `CalcHandle::to_bits` — no `unsafe`, no raw pointer tagging.
///
/// Keep this strictly local to one layout computation: handles are only
/// meaningful against the arena that minted them.
#[derive(Debug, Default)]
pub struct CalcArena {
    entries: Vec<MixedLengthCalc>,
}

impl CalcArena {
    pub fn push(&mut self, expr: MixedLengthCalc) -> taffy::CalcHandle {
        let idx = self.entries.len();
        self.entries.push(expr);
        taffy::CalcHandle::from_bits(((idx as u64) + 1) << 3)
    }

    pub fn resolve(&self, handle: taffy::CalcHandle, basis: f32) -> f32 {
        let bits = handle.to_bits();
        if bits == 0 || bits & 0b111 != 0 {
            return 0.0;
        }
        let idx = ((bits >> 3).saturating_sub(1)) as usize;
        self.entries
            .get(idx)
            .map(|expr| expr.evaluate(basis))
            .unwrap_or(0.0)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Layout context of the parent container used during style conversion
/// to prevent cyclic flex inflation on indefinite parents.
#[derive(Debug, Clone, Copy, Default)]
pub struct ParentLayoutContext {
    pub is_flex_column: bool,
    pub has_definite_height: bool,
}

pub fn convert_style(style: &j2v_style::Style) -> tf::Style {
    convert_style_with_context(style, None)
}

pub fn convert_style_with_context(
    style: &j2v_style::Style,
    parent_ctx: Option<ParentLayoutContext>,
) -> tf::Style {
    // Throwaway arena: calc handles in the returned style would resolve
    // against nothing. Real layout paths must use `convert_style_with_calc`
    // with a caller-owned arena that outlives the layout computation.
    let mut arena = CalcArena::default();
    convert_style_with_calc(style, parent_ctx, &mut arena)
}

pub fn convert_style_with_calc(
    style: &j2v_style::Style,
    parent_ctx: Option<ParentLayoutContext>,
    calc_arena: &mut CalcArena,
) -> tf::Style {
    let mut tf_style = tf::Style::default();

    // 1. Display & Flex Direction
    // Backwards-compat guard (Phase 9A): explicit `block`/`flow-root` only
    // becomes a real Taffy block container when no flex-authored properties
    // are present; otherwise it stays a legacy flex column so existing J2V
    // scenes (`alignItems: center`, `gap: 16`, …) never break. Unspecified
    // `display` likewise stays flex for the same reason.
    let block_guard_ok = style.flex_direction.is_none()
        && style.justify_content.is_none()
        && style.align_items.is_none()
        && style.gap.is_none()
        && style.row_gap.is_none()
        && style.column_gap.is_none();
    tf_style.display = match style.display {
        Some(j2v_style::Display::Flex) | Some(j2v_style::Display::InlineFlex) => tf::Display::Flex,
        Some(j2v_style::Display::Grid) | Some(j2v_style::Display::InlineGrid) => tf::Display::Grid,
        Some(j2v_style::Display::None) => tf::Display::None,
        Some(j2v_style::Display::Block)
        | Some(j2v_style::Display::FlowRoot)
        | Some(j2v_style::Display::ListItem)
        | Some(j2v_style::Display::Table)
        | Some(j2v_style::Display::TableRowGroup)
        | Some(j2v_style::Display::TableHeaderGroup)
        | Some(j2v_style::Display::TableFooterGroup)
        | Some(j2v_style::Display::TableRow)
        | Some(j2v_style::Display::TableColumnGroup)
        | Some(j2v_style::Display::TableColumn)
        | Some(j2v_style::Display::TableCell)
        | Some(j2v_style::Display::TableCaption)
        | Some(j2v_style::Display::Ruby) => {
            if block_guard_ok {
                tf::Display::Block
            } else {
                tf::Display::Flex
            }
        }
        // `contents` nodes are spliced away in `layout_bridge` and never
        // create a Taffy box; `inline`/`inline-block` formatting lands in
        // Phase 9B. Fall back to the legacy flex box here so plain
        // `convert_style` callers keep the pre-9A behavior.
        Some(j2v_style::Display::Contents)
        | Some(j2v_style::Display::Inline)
        | Some(j2v_style::Display::InlineBlock)
        | Some(j2v_style::Display::InlineTable)
        | Some(j2v_style::Display::RunIn)
        | Some(j2v_style::Display::RubyBase)
        | Some(j2v_style::Display::RubyText) => tf::Display::Flex,
        None => tf::Display::Flex,
    };

    tf_style.flex_direction = match style.flex_direction {
        Some(j2v_style::FlexDirection::Row) => tf::FlexDirection::Row,
        Some(j2v_style::FlexDirection::Column) => tf::FlexDirection::Column,
        Some(j2v_style::FlexDirection::RowReverse) => tf::FlexDirection::RowReverse,
        Some(j2v_style::FlexDirection::ColumnReverse) => tf::FlexDirection::ColumnReverse,
        None => {
            if matches!(style.display, Some(j2v_style::Display::Flex) | Some(j2v_style::Display::InlineFlex)) {
                tf::FlexDirection::Row
            } else {
                // In CSS document flow and block elements, children stack vertically by default
                tf::FlexDirection::Column
            }
        }
    };

    tf_style.flex_wrap = match style.flex_wrap {
        Some(j2v_style::FlexWrap::Wrap) => tf::FlexWrap::Wrap,
        Some(j2v_style::FlexWrap::WrapReverse) => tf::FlexWrap::WrapReverse,
        Some(j2v_style::FlexWrap::Nowrap) | None => tf::FlexWrap::NoWrap,
    };


    // 2. Alignment & Distribution
    // Taffy 0.16 alignment fields are concrete values (keyword structs),
    // not `Option`s; unset maps to their `NORMAL` default.
    tf_style.justify_content = style
        .justify_content
        .map(|j| match j {
            j2v_style::JustifyContent::FlexStart => tf::JustifyContent::FLEX_START,
            j2v_style::JustifyContent::FlexEnd => tf::JustifyContent::FLEX_END,
            j2v_style::JustifyContent::Center => tf::JustifyContent::CENTER,
            j2v_style::JustifyContent::SpaceBetween => tf::JustifyContent::SPACE_BETWEEN,
            j2v_style::JustifyContent::SpaceAround => tf::JustifyContent::SPACE_AROUND,
            j2v_style::JustifyContent::SpaceEvenly => tf::JustifyContent::SPACE_EVENLY,
        })
        .unwrap_or(tf::JustifyContent::NORMAL);

    tf_style.align_items = style
        .align_items
        .map(|a| match a {
            j2v_style::AlignItems::FlexStart => tf::AlignItems::FLEX_START,
            j2v_style::AlignItems::FlexEnd => tf::AlignItems::FLEX_END,
            j2v_style::AlignItems::Center => tf::AlignItems::CENTER,
            j2v_style::AlignItems::Baseline => tf::AlignItems::BASELINE,
            j2v_style::AlignItems::Stretch => tf::AlignItems::STRETCH,
        })
        .unwrap_or(tf::AlignItems::NORMAL);

    tf_style.align_self = style.align_self.and_then(|a| match a {
        j2v_style::AlignSelf::Auto => None,
        j2v_style::AlignSelf::FlexStart => Some(tf::AlignSelf::FLEX_START),
        j2v_style::AlignSelf::FlexEnd => Some(tf::AlignSelf::FLEX_END),
        j2v_style::AlignSelf::Center => Some(tf::AlignSelf::CENTER),
        j2v_style::AlignSelf::Baseline => Some(tf::AlignSelf::BASELINE),
        j2v_style::AlignSelf::Stretch => Some(tf::AlignSelf::STRETCH),
    });

    tf_style.justify_items = style
        .justify_items
        .map(|a| match a {
            j2v_style::AlignItems::FlexStart => tf::AlignItems::FLEX_START,
            j2v_style::AlignItems::FlexEnd => tf::AlignItems::FLEX_END,
            j2v_style::AlignItems::Center => tf::AlignItems::CENTER,
            j2v_style::AlignItems::Baseline => tf::AlignItems::BASELINE,
            j2v_style::AlignItems::Stretch => tf::AlignItems::STRETCH,
        })
        .unwrap_or(tf::AlignItems::NORMAL);

    tf_style.justify_self = style.justify_self.and_then(|a| match a {
        j2v_style::AlignSelf::Auto => None,
        j2v_style::AlignSelf::FlexStart => Some(tf::AlignSelf::FLEX_START),
        j2v_style::AlignSelf::FlexEnd => Some(tf::AlignSelf::FLEX_END),
        j2v_style::AlignSelf::Center => Some(tf::AlignSelf::CENTER),
        j2v_style::AlignSelf::Baseline => Some(tf::AlignSelf::BASELINE),
        j2v_style::AlignSelf::Stretch => Some(tf::AlignSelf::STRETCH),
    });

    tf_style.align_content = style
        .align_content
        .map(|a| match a {
            j2v_style::AlignContent::FlexStart => tf::AlignContent::FLEX_START,
            j2v_style::AlignContent::FlexEnd => tf::AlignContent::FLEX_END,
            j2v_style::AlignContent::Center => tf::AlignContent::CENTER,
            j2v_style::AlignContent::SpaceBetween => tf::AlignContent::SPACE_BETWEEN,
            j2v_style::AlignContent::SpaceAround => tf::AlignContent::SPACE_AROUND,
            j2v_style::AlignContent::SpaceEvenly => tf::AlignContent::SPACE_EVENLY,
            j2v_style::AlignContent::Stretch => tf::AlignContent::STRETCH,
        })
        .unwrap_or(tf::AlignContent::NORMAL);

    // 3. Dimensions
    tf_style.size = tf::Size {
        width: convert_dimension(style.width.clone(), calc_arena),
        height: convert_dimension(style.height.clone(), calc_arena),
    };
    tf_style.min_size = tf::Size {
        width: convert_dimension_auto(style.min_width.clone(), calc_arena),
        height: convert_dimension_auto(style.min_height.clone(), calc_arena),
    };
    tf_style.max_size = tf::Size {
        width: convert_dimension_auto(style.max_width.clone(), calc_arena),
        height: convert_dimension_auto(style.max_height.clone(), calc_arena),
    };

    // 3b. Flex column percentage height resolution:
    // When a child declares percentage height inside a flex column whose parent basis
    // is unconstrained or percentage-based (indefinite height), resolve/clamp the height
    // to Auto rather than passing an indefinite percentage dimension to Taffy, which
    // triggers cyclic flex inflation in Taffy's measure pass.
    if let Some(ctx) = parent_ctx {
        if ctx.is_flex_column && !ctx.has_definite_height {
            if tf_style.size.height.into_raw().tag() == tf::CompactLength::PERCENT_TAG {
                tf_style.size.height = tf::Dimension::auto();
            }
            if tf_style.min_size.height.into_raw().tag() == tf::CompactLength::PERCENT_TAG {
                tf_style.min_size.height = tf::LengthPercentageAuto::auto();
            }
        }
    }
    tf_style.aspect_ratio = style.aspect_ratio.and_then(|r| r.ratio_value());
    tf_style.box_sizing = match style.box_sizing {
        Some(j2v_style::BoxSizing::BorderBox) => tf::BoxSizing::BorderBox,
        Some(j2v_style::BoxSizing::ContentBox) | None => tf::BoxSizing::ContentBox,
    };

    let ox = style.overflow_x.or(style.overflow).unwrap_or(j2v_style::Overflow::Visible);
    let oy = style.overflow_y.or(style.overflow).unwrap_or(j2v_style::Overflow::Visible);
    tf_style.overflow = TaffyPoint {
        x: convert_overflow(ox),
        y: convert_overflow(oy),
    };

    // 4. Flex Factors
    if let Some(ref flex_val) = style.flex {
        let (grow, shrink, basis) = parse_flex_shorthand(flex_val, calc_arena);
        if let Some(g) = grow {
            tf_style.flex_grow = g;
        }
        if let Some(s) = shrink {
            tf_style.flex_shrink = s;
        }
        if let Some(b) = basis {
            tf_style.flex_basis = b;
        }
    }
    if let Some(grow) = style.flex_grow {
        tf_style.flex_grow = grow;
    }
    if let Some(shrink) = style.flex_shrink {
        tf_style.flex_shrink = shrink;
    }
    if style.flex_basis.is_some() {
        tf_style.flex_basis = convert_dimension(style.flex_basis.clone(), calc_arena);
    }

    // 5. Gap
    let gap_val = convert_length(style.gap.clone().or(style.grid_gap.clone()), calc_arena);
    let col_gap = style.column_gap.clone().or(style.grid_column_gap.clone());
    let row_gap = style.row_gap.clone().or(style.grid_row_gap.clone());
    tf_style.gap = tf::Size {
        width: col_gap.map(|cg| convert_length(Some(cg), calc_arena)).unwrap_or(gap_val),
        height: row_gap.map(|rg| convert_length(Some(rg), calc_arena)).unwrap_or(gap_val),
    };

    // 6. Padding
    let p_all = style.padding.clone().unwrap_or_default();
    tf_style.padding = tf::Rect {
        top: convert_length(style.padding_top.clone().or(Some(p_all.top.clone())), calc_arena),
        right: convert_length(style.padding_right.clone().or(Some(p_all.right.clone())), calc_arena),
        bottom: convert_length(style.padding_bottom.clone().or(Some(p_all.bottom.clone())), calc_arena),
        left: convert_length(style.padding_left.clone().or(Some(p_all.left.clone())), calc_arena),
    };

    // 6b. Border widths. Borders paint *inside* the Taffy box, so they must
    // be reserved here: otherwise the painter steals border pixels from the
    // content box and near-intrinsic text spuriously wraps (e.g. a pill
    // whose text is 235.7px wide wraps in a 234px content box because the
    // 2px of border was never laid out).
    fn border_shorthand_width(s: &str) -> Option<f32> {
        // Mirrors j2v-render `parse_border_shorthand` width extraction: first
        // bare-number or px-suffixed token wins; paren-aware so rgba() colors
        // with spaces don't split into bogus tokens.
        let mut tokens: Vec<String> = Vec::new();
        let mut current = String::new();
        let mut in_paren = 0;
        for ch in s.chars() {
            if ch == '(' {
                in_paren += 1;
                current.push(ch);
            } else if ch == ')' {
                in_paren -= 1;
                current.push(ch);
            } else if ch.is_whitespace() && in_paren == 0 {
                if !current.trim().is_empty() {
                    tokens.push(current.trim().to_string());
                    current.clear();
                }
            } else {
                current.push(ch);
            }
        }
        if !current.trim().is_empty() {
            tokens.push(current.trim().to_string());
        }
        for tok in tokens {
            let lower = tok.to_lowercase();
            if let Some(px) = lower.strip_suffix("px") {
                if let Ok(w) = px.trim().parse::<f32>() {
                    return Some(w.max(0.0));
                }
            } else if let Ok(w) = lower.parse::<f32>() {
                return Some(w.max(0.0));
            }
        }
        None
    }
    let uniform_border = style
        .border_width
        .as_ref()
        .map(|w| w.to_px())
        .or_else(|| {
            style
                .border
                .as_deref()
                .and_then(border_shorthand_width)
        })
        .unwrap_or(0.0)
        .max(0.0);
    let mut resolve_border = |longhand: Option<j2v_types::values::LengthPercentage>,
                              side_shorthand: Option<&str>| {
        if let Some(j2v_types::values::LengthPercentage::Calc(calc)) = longhand {
            return tf::LengthPercentage::calc(calc_arena.push(calc));
        }
        tf::LengthPercentage::length(
            longhand
                .map(|w| w.to_px())
                .or_else(|| side_shorthand.and_then(border_shorthand_width))
                .unwrap_or(uniform_border)
                .max(0.0),
        )
    };
    tf_style.border = tf::Rect {
        top: resolve_border(style.border_top_width.clone(), style.border_top.as_deref()),
        right: resolve_border(
            style.border_right_width.clone(),
            style.border_right.as_deref(),
        ),
        bottom: resolve_border(
            style.border_bottom_width.clone(),
            style.border_bottom.as_deref(),
        ),
        left: resolve_border(style.border_left_width.clone(), style.border_left.as_deref()),
    };

    // 7. Margin
    let m_all = convert_margin(style.margin.clone(), calc_arena);
    tf_style.margin = tf::Rect {
        top: style.margin_top.clone().map(|m| convert_margin(Some(m), calc_arena)).unwrap_or(m_all),
        right: style.margin_right.clone().map(|m| convert_margin(Some(m), calc_arena)).unwrap_or(m_all),
        bottom: style.margin_bottom.clone().map(|m| convert_margin(Some(m), calc_arena)).unwrap_or(m_all),
        left: style.margin_left.clone().map(|m| convert_margin(Some(m), calc_arena)).unwrap_or(m_all),
    };

    // 8. Positioning
    let has_coords = style.x.is_some()
        || style.y.is_some()
        || style.left.is_some()
        || style.top.is_some();
    tf_style.position = match style.position {
        Some(j2v_style::Position::Static) => tf::Position::Static,
        Some(j2v_style::Position::Relative) => tf::Position::Relative,
        // `fixed` is hoisted onto the viewport root in `layout_bridge`;
        // as a plain Taffy style it is simply out of flow.
        Some(j2v_style::Position::Absolute) | Some(j2v_style::Position::Fixed) => {
            tf::Position::Absolute
        }
        // Offline frames never scroll: sticky behaves as relative.
        Some(j2v_style::Position::Sticky) => tf::Position::Relative,
        None => {
            if has_coords {
                tf::Position::Absolute
            } else {
                tf::Position::Relative
            }
        }
    };

    let top_val = style.top.clone().or(style.y.clone());
    let left_val = style.left.clone().or(style.x.clone());

    tf_style.inset = tf::Rect {
        top: convert_inset(top_val, calc_arena),
        right: convert_inset(style.right.clone(), calc_arena),
        bottom: convert_inset(style.bottom.clone(), calc_arena),
        left: convert_inset(left_val, calc_arena),
    };

    // 9. Grid Templates & Item Placements
    if let Some(ref cols) = style.grid_template_columns {
        tf_style.grid_template_columns = parse_grid_template(cols, calc_arena);
    }
    if let Some(ref rows) = style.grid_template_rows {
        tf_style.grid_template_rows = parse_grid_template(rows, calc_arena);
    }
    if let Some(ref gac) = style.grid_auto_columns {
        tf_style.grid_auto_columns = parse_auto_tracks(gac, calc_arena);
    }
    if let Some(ref gar) = style.grid_auto_rows {
        tf_style.grid_auto_rows = parse_auto_tracks(gar, calc_arena);
    }
    if let Some(flow) = style.grid_auto_flow {
        tf_style.grid_auto_flow = match flow {
            j2v_style::GridAutoFlow::Row => tf::GridAutoFlow::Row,
            j2v_style::GridAutoFlow::Column => tf::GridAutoFlow::Column,
            j2v_style::GridAutoFlow::RowDense => tf::GridAutoFlow::RowDense,
            j2v_style::GridAutoFlow::ColumnDense => tf::GridAutoFlow::ColumnDense,
        };
    }

    let mut gc_line = style.grid_column.as_deref().map(parse_grid_placement).unwrap_or(tf::Line {
        start: tf::GridPlacement::Auto,
        end: tf::GridPlacement::Auto,
    });
    if let Some(ref start) = style.grid_column_start {
        gc_line.start = parse_single_placement_val(start);
    }
    if let Some(ref end) = style.grid_column_end {
        gc_line.end = parse_single_placement_val(end);
    }
    if style.grid_column.is_some() || style.grid_column_start.is_some() || style.grid_column_end.is_some() {
        tf_style.grid_column = gc_line;
    }

    let mut gr_line = style.grid_row.as_deref().map(parse_grid_placement).unwrap_or(tf::Line {
        start: tf::GridPlacement::Auto,
        end: tf::GridPlacement::Auto,
    });
    if let Some(ref start) = style.grid_row_start {
        gr_line.start = parse_single_placement_val(start);
    }
    if let Some(ref end) = style.grid_row_end {
        gr_line.end = parse_single_placement_val(end);
    }
    if style.grid_row.is_some() || style.grid_row_start.is_some() || style.grid_row_end.is_some() {
        tf_style.grid_row = gr_line;
    }

    // Phase 8: multi-column containers map to a Taffy grid with N equal
    // tracks (or auto-fill minmax tracks from `column-width`), so children
    // flow across balanced columns; `column-span: all` children span every
    // track. shortcut: row-major auto-flow balances by row (tallest item per
    // row), not true CSS fragmentation; upgrade if uneven magazine text
    // needs column-major balancing.
    {
        let count_px: Option<usize> = style.column_count.as_deref().and_then(|c| {
            c.trim().parse::<usize>().ok().filter(|n| *n >= 1)
        });
        let width_px: Option<f32> = match style.column_width {
            Some(j2v_types::values::LengthPercentageAuto::Points(p)) if p > 0.0 => Some(p),
            _ => None,
        };
        let width_active = matches!(
            style.column_width,
            Some(j2v_types::values::LengthPercentageAuto::Points(_))
                | Some(j2v_types::values::LengthPercentageAuto::Calc(_))
                | Some(j2v_types::values::LengthPercentageAuto::Relative(_))
        );
        let multicol_active = count_px.is_some()
            || style.column_count.as_deref().is_some_and(|c| !c.trim().eq_ignore_ascii_case("auto"))
            || width_active;
        let blockish = !matches!(
            style.display,
            Some(j2v_style::Display::Flex)
                | Some(j2v_style::Display::InlineFlex)
                | Some(j2v_style::Display::Grid)
                | Some(j2v_style::Display::InlineGrid)
                | Some(j2v_style::Display::None)
        );
        if multicol_active && blockish && style.grid_template_columns.is_none() {
            let gap_px = match style.column_gap.clone().or(style.grid_column_gap.clone()) {
                Some(j2v_types::values::LengthPercentage::Points(p)) => p.max(0.0),
                _ => 0.0,
            };
            let available = match style.width {
                Some(j2v_types::values::LengthPercentageAuto::Points(w)) if w > 0.0 => Some(w),
                _ => None,
            };
            let (n, _) = crate::engine::multicol_geometry(
                available,
                count_px,
                width_px,
                gap_px,
            );
            tf_style.display = tf::Display::Grid;
            tf_style.grid_template_columns = match n {
                Some(n) if n >= 1 => (0..n)
                    .map(|_| tf::GridTemplateComponent::Single(tf::fr(1.0f32)))
                    .collect(),
                _ => match width_px {
                    Some(w) => parse_grid_template(
                        &format!("repeat(auto-fill, minmax({w}px, 1fr))"),
                        calc_arena,
                    ),
                    None => vec![tf::GridTemplateComponent::Single(tf::fr(1.0f32))],
                },
            };
        }
        if style.column_span == Some(j2v_style::ColumnSpan::All)
            && style.grid_column.is_none()
            && style.grid_column_start.is_none()
            && style.grid_column_end.is_none()
        {
            tf_style.grid_column = tf::Line {
                start: tf::line(1),
                end: tf::line(-1),
            };
        }
    }

    tf_style
}

fn convert_overflow(o: j2v_style::Overflow) -> TaffyOverflow {
    match o {
        j2v_style::Overflow::Visible => TaffyOverflow::Visible,
        j2v_style::Overflow::Clip => TaffyOverflow::Clip,
        j2v_style::Overflow::Hidden => TaffyOverflow::Hidden,
        j2v_style::Overflow::Scroll | j2v_style::Overflow::Auto => TaffyOverflow::Scroll,
    }
}

fn calc_handle_for_token(token: &str, arena: &mut CalcArena) -> Option<taffy::CalcHandle> {
    let t = token.trim();
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("calc(")
        || lower.starts_with("min(")
        || lower.starts_with("max(")
        || lower.starts_with("clamp(")
    {
        // Grid template strings reach layout with relative units already
        // normalized to px by the computed-style pass, so a neutral context
        // is exact for the `%`/`px` forms that can appear here.
        let ctx = j2v_types::computed::StyleContext::new(0.0, 0.0, 16.0);
        j2v_types::css_math::eval_mixed_length_calc(t, &ctx, 16.0).map(|c| arena.push(c))
    } else {
        None
    }
}

fn track_from_calc(handle: taffy::CalcHandle) -> tf::TrackSizingFunction {
    tf::minmax(
        taffy::style::MinTrackSizingFunction::calc(handle),
        taffy::style::MaxTrackSizingFunction::calc(handle),
    )
}

fn parse_non_repeated_track(token: &str, arena: &mut CalcArena) -> tf::TrackSizingFunction {
    let t = token.trim();
    if let Some(handle) = calc_handle_for_token(t, arena) {
        return track_from_calc(handle);
    }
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

fn parse_auto_tracks(s: &str, arena: &mut CalcArena) -> Vec<tf::TrackSizingFunction> {
    split_track_tokens(s).iter().map(|t| parse_non_repeated_token(t, arena)).collect()
}

fn parse_single_placement_val(val: &j2v_style::GridPlacementValue) -> tf::GridPlacement {
    match val {
        j2v_style::GridPlacementValue::Index(i) => tf::line(*i),
        j2v_style::GridPlacementValue::Custom(s) => parse_single_placement(s),
    }
}

fn parse_grid_template(s: &str, arena: &mut CalcArena) -> Vec<tf::GridTemplateComponent<String>> {
    let trimmed = s.trim();
    // `repeat(<count | auto-fit | auto-fill>, <track-list>)`. The track list
    // itself may contain `minmax()` (commas inside parens), so split only at
    // paren depth 0.
    if trimmed.len() > 8
        && trimmed[..7].eq_ignore_ascii_case("repeat(")
        && trimmed.ends_with(')')
    {
        let inner = &trimmed[7..trimmed.len() - 1];
        if let Some((rep_str, tracks_str)) = split_first_top_level_comma(inner) {
            let rep_str = rep_str.trim();
            let tracks_str = tracks_str.trim();
            // `repeat(N, ...)` — integer count; each track in the list repeats.
            if let Ok(count) = rep_str.parse::<usize>() {
                let tracks = parse_non_repeated_list(tracks_str, arena);
                let count = count.clamp(1, 64);
                let mut out = Vec::with_capacity(tracks.len() * count);
                for _ in 0..count {
                    out.extend(tracks.iter().map(|t| tf::GridTemplateComponent::Single(*t)));
                }
                return out;
            }
            // `repeat(auto-fit | auto-fill, ...)` — resolved by Taffy against
            // the definite container size at layout time. Fixed-column
            // `repeat(N, 1fr)` stays the recommended video pattern (see docs).
            if rep_str.eq_ignore_ascii_case("auto-fit")
                || rep_str.eq_ignore_ascii_case("auto-fill")
            {
                let tracks = parse_non_repeated_list(tracks_str, arena);
                if tracks.is_empty() {
                    return vec![tf::GridTemplateComponent::Single(tf::fr(1.0f32))];
                }
                let count = if rep_str.eq_ignore_ascii_case("auto-fit") {
                    tf::RepetitionCount::AutoFit
                } else {
                    tf::RepetitionCount::AutoFill
                };
                return vec![tf::GridTemplateComponent::Repeat(taffy::style::GridTemplateRepetition {
                    count,
                    tracks,
                    line_names: Vec::new(),
                })];
            }
        }
    }

    split_track_tokens(trimmed)
        .iter()
        .map(|t| tf::GridTemplateComponent::Single(parse_track_token(t, arena)))
        .collect()
}

/// Split a track list into tokens on whitespace/commas, keeping parenthesized
/// functions (`minmax(280px, 1fr)`) intact.
fn split_track_tokens(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for c in s.chars() {
        match c {
            '(' => {
                depth += 1;
                current.push(c);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            ',' | ' ' | '\t' | '\n' | '\r' if depth == 0 => {
                let t = current.trim().to_string();
                if !t.is_empty() {
                    tokens.push(t);
                }
                current = String::new();
            }
            _ => current.push(c),
        }
    }
    let t = current.trim().to_string();
    if !t.is_empty() {
        tokens.push(t);
    }
    tokens
}

/// Split at the first comma nested at paren depth 0 (for `repeat()` heads and
/// `minmax()` args). Returns `None` when there is no such comma.
fn split_first_top_level_comma(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => return Some((s[..i].trim(), s[i + 1..].trim())),
            _ => {}
        }
    }
    None
}

/// Parse a whitespace/comma-separated list of non-repeated tracks (for
/// `repeat()` bodies). Unknown tokens fall back to `fr(1.0)` via
/// [`parse_non_repeated_track`], exactly like the single-track path.
fn parse_non_repeated_list(s: &str, arena: &mut CalcArena) -> Vec<tf::TrackSizingFunction> {
    split_track_tokens(s).iter().map(|t| parse_non_repeated_token(t, arena)).collect()
}

fn parse_non_repeated_token(token: &str, arena: &mut CalcArena) -> tf::TrackSizingFunction {
    if let Some(mm) = parse_minmax_track(token, arena) {
        return mm;
    }
    parse_non_repeated_track(token, arena)
}

/// Parse one track which may be `minmax()`; anything else delegates to the
/// existing single-track parser (whose unknown-token path yields `fr(1.0)`).
fn parse_track_token(token: &str, arena: &mut CalcArena) -> tf::TrackSizingFunction {
    if let Some(mm) = parse_minmax_track(token, arena) {
        return mm;
    }
    parse_single_track(token, arena)
}

/// Parse `minmax(<min>, <max>)` where each side is `px` / `%` / `fr` / `auto`
/// (plus `min-content` / `max-content`). `fr` is CSS-invalid as a *minimum*,
/// so it is rejected there; any malformed form returns `None` and the caller
/// falls back to `fr(1.0)` — no panics, no layout abort.
fn parse_minmax_track(token: &str, arena: &mut CalcArena) -> Option<tf::TrackSizingFunction> {
    let t = token.trim();
    if t.len() > 8 && t[..7].eq_ignore_ascii_case("minmax(") && t.ends_with(')') {
        let inner = &t[7..t.len() - 1];
        if let Some((min_str, max_str)) = split_first_top_level_comma(inner) {
            let min_str = min_str.trim();
            let max_str = max_str.trim();
            if !min_str.is_empty() && !max_str.is_empty() {
                if let (Some(min), Some(max)) =
                    (parse_min_track(min_str, arena), parse_max_track(max_str, arena))
                {
                    return Some(tf::minmax(min, max));
                }
            }
        }
    }
    None
}

fn parse_min_track(token: &str, arena: &mut CalcArena) -> Option<tf::MinTrackSizingFunction> {
    use taffy::style::MinTrackSizingFunction as Min;
    let t = token.trim();
    if let Some(handle) = calc_handle_for_token(t, arena) {
        return Some(Min::calc(handle));
    }
    if t.eq_ignore_ascii_case("auto") {
        Some(Min::auto())
    } else if t.eq_ignore_ascii_case("min-content") {
        Some(Min::min_content())
    } else if t.eq_ignore_ascii_case("max-content") {
        Some(Min::max_content())
    } else if t.ends_with('%') {
        t.trim_end_matches('%')
            .parse::<f32>()
            .ok()
            .map(|p| Min::percent(p / 100.0))
    } else if t.ends_with("px") {
        t.trim_end_matches("px").parse::<f32>().ok().map(Min::length)
    } else if let Ok(num) = t.parse::<f32>() {
        Some(Min::length(num))
    } else {
        None
    }
}

fn parse_max_track(token: &str, arena: &mut CalcArena) -> Option<tf::MaxTrackSizingFunction> {
    use taffy::style::MaxTrackSizingFunction as Max;
    let t = token.trim();
    if let Some(handle) = calc_handle_for_token(t, arena) {
        return Some(Max::calc(handle));
    }
    if t.eq_ignore_ascii_case("auto") {
        Some(Max::auto())
    } else if t.eq_ignore_ascii_case("min-content") {
        Some(Max::min_content())
    } else if t.eq_ignore_ascii_case("max-content") {
        Some(Max::max_content())
    } else if t.ends_with("fr") {
        t.trim_end_matches("fr").parse::<f32>().ok().map(Max::fr)
    } else if t.ends_with('%') {
        t.trim_end_matches('%')
            .parse::<f32>()
            .ok()
            .map(|p| Max::percent(p / 100.0))
    } else if t.ends_with("px") {
        t.trim_end_matches("px").parse::<f32>().ok().map(Max::length)
    } else if let Ok(num) = t.parse::<f32>() {
        Some(Max::length(num))
    } else {
        None
    }
}

fn parse_single_track(token: &str, arena: &mut CalcArena) -> tf::TrackSizingFunction {
    let t = token.trim();
    if let Some(handle) = calc_handle_for_token(t, arena) {
        return track_from_calc(handle);
    }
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

fn debug_unresolved_relative(rel: j2v_types::values::RelativeLength) {
    debug_assert!(false, "unresolved relative length reached layout: {}", rel);
}

fn convert_dimension(dim: Option<LengthPercentageAuto>, arena: &mut CalcArena) -> tf::Dimension {
    match dim {
        Some(LengthPercentageAuto::Points(pts)) => tf::Dimension::length(pts),
        Some(LengthPercentageAuto::Percent(pct)) => tf::Dimension::percent(pct),
        Some(LengthPercentageAuto::Auto) | None => tf::Dimension::auto(),
        Some(LengthPercentageAuto::Calc(calc)) => tf::Dimension::calc(arena.push(calc)),
        Some(LengthPercentageAuto::Relative(rel)) => {
            debug_unresolved_relative(rel);
            tf::Dimension::length(0.0)
        }
    }
}

/// `min_size`/`max_size` are `LengthPercentageAuto` in Taffy 0.16 (not
/// `Dimension`); `None` means `auto` there.
fn convert_dimension_auto(
    dim: Option<LengthPercentageAuto>,
    arena: &mut CalcArena,
) -> tf::LengthPercentageAuto {
    match dim {
        Some(LengthPercentageAuto::Points(pts)) => tf::LengthPercentageAuto::length(pts),
        Some(LengthPercentageAuto::Percent(pct)) => tf::LengthPercentageAuto::percent(pct),
        Some(LengthPercentageAuto::Auto) | None => tf::LengthPercentageAuto::auto(),
        Some(LengthPercentageAuto::Calc(calc)) => tf::LengthPercentageAuto::calc(arena.push(calc)),
        Some(LengthPercentageAuto::Relative(rel)) => {
            debug_unresolved_relative(rel);
            tf::LengthPercentageAuto::length(0.0)
        }
    }
}

fn convert_length(
    len: Option<j2v_types::values::LengthPercentage>,
    arena: &mut CalcArena,
) -> tf::LengthPercentage {
    match len {
        Some(j2v_types::values::LengthPercentage::Points(pts)) => tf::LengthPercentage::length(pts),
        Some(j2v_types::values::LengthPercentage::Percent(pct)) => tf::LengthPercentage::percent(pct),
        Some(j2v_types::values::LengthPercentage::Calc(calc)) => {
            tf::LengthPercentage::calc(arena.push(calc))
        }
        Some(j2v_types::values::LengthPercentage::Relative(rel)) => {
            debug_unresolved_relative(rel);
            tf::LengthPercentage::length(0.0)
        }
        None => tf::LengthPercentage::length(0.0),
    }
}

/// True when the author styled the box explicitly (height, any border
/// longhand/shorthand, or any background paint) — the `<hr>` UA rule must
/// not touch it (HTML Phase 1).
pub fn hr_style_has_explicit_box(style: &j2v_style::Style) -> bool {
    style.height.is_some()
        || style.background_color.is_some()
        || style.background.is_some()
        || style.background_image.is_some()
        || style.border.is_some()
        || style.border_width.is_some()
        || style.border_style.is_some()
        || style.border_color.is_some()
        || style.border_top.is_some()
        || style.border_right.is_some()
        || style.border_bottom.is_some()
        || style.border_left.is_some()
        || style.border_top_width.is_some()
        || style.border_right_width.is_some()
        || style.border_bottom_width.is_some()
        || style.border_left_width.is_some()
        || style.border_top_style.is_some()
        || style.border_right_style.is_some()
        || style.border_bottom_style.is_some()
        || style.border_left_style.is_some()
        || style.border_top_color.is_some()
        || style.border_right_color.is_some()
        || style.border_bottom_color.is_some()
        || style.border_left_color.is_some()
        || style.border_image.is_some()
        || style.border_image_source.is_some()
}

/// HTML Phase 1 `<hr>` UA layout defaults, applied to the converted Taffy
/// style only when the author left the box unstyled: `width: 100%` (when
/// unset), `height: 1px`, block margins `8px`. Explicit author
/// height/border/background wins 100%.
pub fn apply_hr_ua_defaults(tf_style: &mut tf::Style, style: &j2v_style::Style) {
    if hr_style_has_explicit_box(style) {
        return;
    }
    if style.width.is_none() {
        tf_style.size.width = tf::Dimension::percent(1.0);
    }
    tf_style.size.height = tf::Dimension::length(1.0);
    if style.margin_top.is_none() && style.margin.is_none() {
        tf_style.margin.top = tf::LengthPercentageAuto::length(8.0);
    }
    if style.margin_bottom.is_none() && style.margin.is_none() {
        tf_style.margin.bottom = tf::LengthPercentageAuto::length(8.0);
    }
}

fn convert_margin(
    len: Option<LengthPercentageAuto>,
    arena: &mut CalcArena,
) -> tf::LengthPercentageAuto {
    match len {
        Some(LengthPercentageAuto::Points(pts)) => tf::LengthPercentageAuto::length(pts),
        Some(LengthPercentageAuto::Percent(pct)) => tf::LengthPercentageAuto::percent(pct),
        Some(LengthPercentageAuto::Auto) => tf::LengthPercentageAuto::auto(),
        Some(LengthPercentageAuto::Calc(calc)) => tf::LengthPercentageAuto::calc(arena.push(calc)),
        Some(LengthPercentageAuto::Relative(rel)) => {
            debug_unresolved_relative(rel);
            tf::LengthPercentageAuto::length(0.0)
        }
        None => tf::LengthPercentageAuto::length(0.0),
    }
}

fn convert_inset(
    len: Option<LengthPercentageAuto>,
    arena: &mut CalcArena,
) -> tf::LengthPercentageAuto {
    match len {
        Some(LengthPercentageAuto::Points(pts)) => tf::LengthPercentageAuto::length(pts),
        Some(LengthPercentageAuto::Percent(pct)) => tf::LengthPercentageAuto::percent(pct),
        Some(LengthPercentageAuto::Auto) | None => tf::LengthPercentageAuto::auto(),
        Some(LengthPercentageAuto::Calc(calc)) => tf::LengthPercentageAuto::calc(arena.push(calc)),
        Some(LengthPercentageAuto::Relative(rel)) => {
            debug_unresolved_relative(rel);
            tf::LengthPercentageAuto::auto()
        }
    }
}

fn parse_dimension_str(token: &str, arena: &mut CalcArena) -> Option<tf::Dimension> {
    let token = token.trim();
    if let Some(handle) = calc_handle_for_token(token, arena) {
        return Some(tf::Dimension::calc(handle));
    }
    if token.eq_ignore_ascii_case("auto") {
        Some(tf::Dimension::auto())
    } else if let Some(stripped) = token.strip_suffix('%') {
        stripped.trim().parse::<f32>().ok().map(|p| tf::Dimension::percent(p / 100.0))
    } else if let Some(stripped) = token.strip_suffix("px") {
        stripped.trim().parse::<f32>().ok().map(tf::Dimension::length)
    } else if let Ok(pts) = token.parse::<f32>() {
        Some(tf::Dimension::length(pts))
    } else {
        None
    }
}

fn parse_flex_shorthand(
    val: &serde_json::Value,
    arena: &mut CalcArena,
) -> (Option<f32>, Option<f32>, Option<tf::Dimension>) {
    match val {
        serde_json::Value::Number(num) => {
            let n = num.as_f64().unwrap_or(0.0) as f32;
            (Some(n), Some(1.0), Some(tf::Dimension::length(0.0)))
        }
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.eq_ignore_ascii_case("auto") {
                (Some(1.0), Some(1.0), Some(tf::Dimension::auto()))
            } else if trimmed.eq_ignore_ascii_case("initial") {
                (Some(0.0), Some(1.0), Some(tf::Dimension::auto()))
            } else if trimmed.eq_ignore_ascii_case("none") {
                (Some(0.0), Some(0.0), Some(tf::Dimension::auto()))
            } else {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                match parts.len() {
                    1 => {
                        if let Ok(grow) = parts[0].parse::<f32>() {
                            (Some(grow), Some(1.0), Some(tf::Dimension::length(0.0)))
                        } else if let Some(basis) = parse_dimension_str(parts[0], arena) {
                            (Some(1.0), Some(1.0), Some(basis))
                        } else {
                            (None, None, None)
                        }
                    }
                    2 => {
                        let grow = parts[0].parse::<f32>().ok();
                        if let Ok(shrink) = parts[1].parse::<f32>() {
                            (grow, Some(shrink), Some(tf::Dimension::length(0.0)))
                        } else if let Some(basis) = parse_dimension_str(parts[1], arena) {
                            (grow, Some(1.0), Some(basis))
                        } else {
                            (grow, None, None)
                        }
                    }
                    3 => {
                        let grow = parts[0].parse::<f32>().ok();
                        let shrink = parts[1].parse::<f32>().ok();
                        let basis = parse_dimension_str(parts[2], arena);
                        (grow, shrink, basis)
                    }
                    _ => (None, None, None),
                }
            }
        }
        _ => (None, None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::style as j2v_style;
    use j2v_types::values::LengthPercentageAuto;

    fn tpl(s: &str) -> Vec<tf::GridTemplateComponent<String>> {
        let mut arena = CalcArena::default();
        parse_grid_template(s, &mut arena)
    }

    #[test]
    fn test_repeat_count_still_expands() {
        let tracks = tpl("repeat(3, 1fr)");
        assert_eq!(tracks.len(), 3);
        for t in &tracks {
            assert_eq!(*t, tf::GridTemplateComponent::Single(tf::fr(1.0f32)));
        }
    }

    #[test]
    fn test_minmax_sides_parse() {
        let tracks = tpl("minmax(100px, 1fr) 1fr 1fr");
        assert_eq!(tracks.len(), 3);
        match &tracks[0] {
            tf::GridTemplateComponent::Single(mm) => {
                assert_eq!(mm.min, tf::MinTrackSizingFunction::length(100.0));
                assert_eq!(mm.max, tf::MaxTrackSizingFunction::fr(1.0));
            }
            other => panic!("expected Single minmax, got {other:?}"),
        }
        // Plain tracks after a minmax still parse.
        assert_eq!(tracks[1], tf::GridTemplateComponent::Single(tf::fr(1.0f32)));
    }

    #[test]
    fn test_repeat_auto_fit_minmax() {
        let tracks = tpl("repeat(auto-fit, minmax(280px, 1fr))");
        assert_eq!(tracks.len(), 1);
        match &tracks[0] {
            tf::GridTemplateComponent::Repeat(rep) => {
                assert_eq!(rep.count, tf::RepetitionCount::AutoFit);
                assert_eq!(rep.tracks.len(), 1);
            }
            other => panic!("expected Repeat(auto-fit), got {other:?}"),
        }
    }

    #[test]
    fn test_repeat_auto_fill_case_insensitive() {
        let tracks = tpl("repeat(AUTO-FILL, minmax(10%, auto))");
        match &tracks[0] {
            tf::GridTemplateComponent::Repeat(rep) => {
                assert_eq!(rep.count, tf::RepetitionCount::AutoFill);
                assert_eq!(rep.tracks.len(), 1);
            }
            other => panic!("expected Repeat(auto-fill), got {other:?}"),
        }
    }

    #[test]
    fn test_malformed_minmax_falls_back_to_fr() {
        // Missing comma, empty arg, unknown unit, and `fr` as a minimum
        // (CSS-invalid) all degrade to `fr(1.0)` — never a panic or abort.
        for bad in [
            "minmax(280px)",
            "minmax(, 1fr)",
            "minmax(280px, )",
            "minmax(1fr, 2fr)",
            "minmax(bogus, 1fr)",
            "minmax(280px, bogus)",
        ] {
            let tracks = tpl(bad);
            assert_eq!(tracks.len(), 1, "{bad}");
            assert_eq!(
                tracks[0],
                tf::GridTemplateComponent::Single(tf::fr(1.0f32)),
                "{bad}"
            );
        }
    }

    #[test]
    fn test_auto_fit_layout_resolves_sane_rects() {
        // Empirical gate for Taffy's auto-fit on a fixed-size video canvas:
        // 1200 px container, min 280 px tracks, 3 children. Must not panic
        // and every child must land inside the container with positive size.
        let mut tree: tf::TaffyTree<()> = tf::TaffyTree::new();
        let kids: Vec<_> = (0..3)
            .map(|_| tree.new_leaf(tf::Style::default()).unwrap())
            .collect();
        let root_style = tf::Style {
            display: tf::Display::Grid,
            size: tf::Size {
                width: tf::Dimension::length(1200.0),
                height: tf::Dimension::auto(),
            },
            grid_template_columns: tpl("repeat(auto-fit, minmax(280px, 1fr))"),
            ..Default::default()
        };
        let root = tree.new_with_children(root_style, &kids).unwrap();
        tree.compute_layout(
            root,
            tf::Size {
                width: tf::AvailableSpace::Definite(1200.0),
                height: tf::AvailableSpace::MaxContent,
            },
        )
        .unwrap();
        for k in &kids {
            let l = tree.layout(*k).unwrap();
            assert!(l.size.width > 0.0, "{}", l.size.width);
            assert!(l.location.x >= 0.0);
            assert!(l.location.x + l.size.width <= 1200.5, "{l:?}");
        }
    }

    #[test]
    fn test_minmax_layout_splits_evenly() {
        // `minmax(100px, 1fr) 1fr 1fr` in a 900 px container: each track ~300.
        let mut tree: tf::TaffyTree<()> = tf::TaffyTree::new();
        let kids: Vec<_> = (0..3)
            .map(|_| tree.new_leaf(tf::Style::default()).unwrap())
            .collect();
        let root_style = tf::Style {
            display: tf::Display::Grid,
            size: tf::Size {
                width: tf::Dimension::length(900.0),
                height: tf::Dimension::auto(),
            },
            grid_template_columns: tpl("minmax(100px, 1fr) 1fr 1fr"),
            ..Default::default()
        };
        let root = tree.new_with_children(root_style, &kids).unwrap();
        tree.compute_layout(
            root,
            tf::Size {
                width: tf::AvailableSpace::Definite(900.0),
                height: tf::AvailableSpace::MaxContent,
            },
        )
        .unwrap();
        let total: f32 = kids.iter().map(|k| tree.layout(*k).unwrap().size.width).sum();
        assert!((total - 900.0).abs() < 1.0, "{total}");
    }

    #[test]
    fn test_display_block_maps_to_taffy_block_without_flex_props() {
        // 9A guard: bare `display: block` (no flex-authored props) is a real
        // Taffy block container; any flex prop keeps the legacy flex column.
        let bare = j2v_style::Style {
            display: Some(j2v_style::Display::Block),
            ..Default::default()
        };
        assert_eq!(convert_style(&bare).display, tf::Display::Block);

        let flow_root = j2v_style::Style {
            display: Some(j2v_style::Display::FlowRoot),
            ..Default::default()
        };
        assert_eq!(convert_style(&flow_root).display, tf::Display::Block);

        for guarded in [
            j2v_style::Style {
                display: Some(j2v_style::Display::Block),
                flex_direction: Some(j2v_style::FlexDirection::Row),
                ..Default::default()
            },
            j2v_style::Style {
                display: Some(j2v_style::Display::Block),
                justify_content: Some(j2v_style::JustifyContent::Center),
                ..Default::default()
            },
            j2v_style::Style {
                display: Some(j2v_style::Display::Block),
                align_items: Some(j2v_style::AlignItems::Center),
                ..Default::default()
            },
            j2v_style::Style {
                display: Some(j2v_style::Display::Block),
                gap: Some(j2v_types::values::LengthPercentage::Points(16.0)),
                ..Default::default()
            },
            j2v_style::Style {
                display: Some(j2v_style::Display::Block),
                row_gap: Some(j2v_types::values::LengthPercentage::Points(16.0)),
                ..Default::default()
            },
            j2v_style::Style {
                display: Some(j2v_style::Display::FlowRoot),
                column_gap: Some(j2v_types::values::LengthPercentage::Points(16.0)),
                ..Default::default()
            },
        ] {
            let tf_style = convert_style(&guarded);
            assert_eq!(tf_style.display, tf::Display::Flex, "{guarded:?}");
        }
    }

    #[test]
    fn test_default_display_omitted_defaults_to_column() {
        let style = j2v_style::Style::default();
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.display, tf::Display::Flex);
        assert_eq!(tf_style.flex_direction, tf::FlexDirection::Column);
    }

    #[test]
    fn test_explicit_display_flex_defaults_to_row() {
        let style = j2v_style::Style {
            display: Some(j2v_style::Display::Flex),
            ..Default::default()
        };
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.display, tf::Display::Flex);
        assert_eq!(tf_style.flex_direction, tf::FlexDirection::Row);
    }

    #[test]
    fn test_flex_shorthand_numeric() {
        let style = j2v_style::Style {
            flex: Some(serde_json::json!(1)),
            ..Default::default()
        };
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.flex_grow, 1.0);
        assert_eq!(tf_style.flex_shrink, 1.0);
        assert_eq!(tf_style.flex_basis, tf::Dimension::length(0.0));
    }

    #[test]
    fn test_flex_shorthand_string_three_values() {
        let style = j2v_style::Style {
            flex: Some(serde_json::json!("2 1 100px")),
            ..Default::default()
        };
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.flex_grow, 2.0);
        assert_eq!(tf_style.flex_shrink, 1.0);
        assert_eq!(tf_style.flex_basis, tf::Dimension::length(100.0));
    }

    #[test]
    fn test_flex_shorthand_keywords() {
        let auto_style = j2v_style::Style {
            flex: Some(serde_json::json!("auto")),
            ..Default::default()
        };
        let tf_auto = convert_style(&auto_style);
        assert_eq!(tf_auto.flex_grow, 1.0);
        assert_eq!(tf_auto.flex_shrink, 1.0);
        assert_eq!(tf_auto.flex_basis, tf::Dimension::auto());

        let none_style = j2v_style::Style {
            flex: Some(serde_json::json!("none")),
            ..Default::default()
        };
        let tf_none = convert_style(&none_style);
        assert_eq!(tf_none.flex_grow, 0.0);
        assert_eq!(tf_none.flex_shrink, 0.0);
        assert_eq!(tf_none.flex_basis, tf::Dimension::auto());
    }

    #[test]
    fn test_border_shorthand_reaches_taffy() {
        // `border: "1px solid #38bdf8"` must reserve 1px per side in layout,
        // otherwise the painter steals border pixels from the content box and
        // near-intrinsic text spuriously wraps.
        let style = j2v_style::Style {
            border: Some("1px solid #38bdf8".to_string()),
            ..Default::default()
        };
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.border.top, tf::LengthPercentage::length(1.0));
        assert_eq!(tf_style.border.right, tf::LengthPercentage::length(1.0));
        assert_eq!(tf_style.border.bottom, tf::LengthPercentage::length(1.0));
        assert_eq!(tf_style.border.left, tf::LengthPercentage::length(1.0));
    }

    #[test]
    fn test_border_longhands_override_shorthand() {
        use j2v_types::values::LengthPercentage;
        let style = j2v_style::Style {
            border: Some("4px solid red".to_string()),
            border_top_width: Some(LengthPercentage::Points(8.0)),
            border_left: Some("2px dashed blue".to_string()),
            ..Default::default()
        };
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.border.top, tf::LengthPercentage::length(8.0));
        assert_eq!(tf_style.border.right, tf::LengthPercentage::length(4.0));
        assert_eq!(tf_style.border.bottom, tf::LengthPercentage::length(4.0));
        assert_eq!(tf_style.border.left, tf::LengthPercentage::length(2.0));
    }

    #[test]
    fn test_no_border_means_zero_insets() {
        let tf_style = convert_style(&j2v_style::Style::default());
        assert_eq!(tf_style.border.top, tf::LengthPercentage::length(0.0));
        assert_eq!(tf_style.border.left, tf::LengthPercentage::length(0.0));
    }

    #[test]
    fn test_xy_positioning_fallback() {
        let style = j2v_style::Style {
            x: Some(LengthPercentageAuto::Points(120.0)),
            y: Some(LengthPercentageAuto::Points(80.0)),
            ..Default::default()
        };
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.position, tf::Position::Absolute);
        assert_eq!(tf_style.inset.left, tf::LengthPercentageAuto::length(120.0));
        assert_eq!(tf_style.inset.top, tf::LengthPercentageAuto::length(80.0));
    }

    #[test]
    fn test_left_top_positioning_fallback() {
        let style = j2v_style::Style {
            left: Some(LengthPercentageAuto::Points(240.0)),
            top: Some(LengthPercentageAuto::Points(160.0)),
            ..Default::default()
        };
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.position, tf::Position::Absolute);
        assert_eq!(tf_style.inset.left, tf::LengthPercentageAuto::length(240.0));
        assert_eq!(tf_style.inset.top, tf::LengthPercentageAuto::length(160.0));
    }

    #[test]
    fn test_box_sizing_conversion() {
        let default_style = j2v_style::Style::default();
        let tf_default = convert_style(&default_style);
        assert_eq!(tf_default.box_sizing, tf::BoxSizing::ContentBox);

        let border_box_style = j2v_style::Style {
            box_sizing: Some(j2v_style::BoxSizing::BorderBox),
            ..Default::default()
        };
        let tf_border_box = convert_style(&border_box_style);
        assert_eq!(tf_border_box.box_sizing, tf::BoxSizing::BorderBox);
    }

    #[test]
    fn test_grid_and_overflow_styles() {
        let style = j2v_style::Style {
            overflow_x: Some(j2v_style::Overflow::Hidden),
            overflow_y: Some(j2v_style::Overflow::Scroll),
            justify_items: Some(j2v_style::AlignItems::Center),
            justify_self: Some(j2v_style::AlignSelf::FlexEnd),
            grid_gap: Some(j2v_types::values::LengthPercentage::Points(20.0)),
            grid_row_gap: Some(j2v_types::values::LengthPercentage::Points(30.0)),
            grid_column_gap: Some(j2v_types::values::LengthPercentage::Points(15.0)),
            grid_auto_flow: Some(j2v_style::GridAutoFlow::RowDense),
            grid_auto_columns: Some("100px 1fr".to_string()),
            grid_auto_rows: Some("50px".to_string()),
            grid_column_start: Some(j2v_style::GridPlacementValue::Index(1)),
            grid_column_end: Some(j2v_style::GridPlacementValue::Custom("span 2".to_string())),
            grid_row_start: Some(j2v_style::GridPlacementValue::Index(3)),
            grid_row_end: Some(j2v_style::GridPlacementValue::Index(4)),
            ..Default::default()
        };
        let tf_style = convert_style(&style);

        assert_eq!(tf_style.overflow.x, TaffyOverflow::Hidden);
        assert_eq!(tf_style.overflow.y, TaffyOverflow::Scroll);
        assert_eq!(tf_style.justify_items, tf::AlignItems::CENTER);
        assert_eq!(tf_style.justify_self, Some(tf::AlignSelf::FLEX_END));
        assert_eq!(tf_style.gap.width, tf::LengthPercentage::length(15.0));
        assert_eq!(tf_style.gap.height, tf::LengthPercentage::length(30.0));
        assert_eq!(tf_style.grid_auto_flow, tf::GridAutoFlow::RowDense);
        assert_eq!(tf_style.grid_auto_columns.len(), 2);
        assert_eq!(tf_style.grid_auto_rows.len(), 1);
        assert_eq!(tf_style.grid_column.start, tf::line(1));
        assert_eq!(tf_style.grid_column.end, tf::span(2));
        assert_eq!(tf_style.grid_row.start, tf::line(3));
        assert_eq!(tf_style.grid_row.end, tf::line(4));
    }

    #[test]
    fn test_percentage_height_clamped_to_auto_on_indefinite_flex_column() {
        let child_style = j2v_style::Style {
            height: Some(LengthPercentageAuto::Percent(1.0)),
            min_height: Some(LengthPercentageAuto::Percent(0.5)),
            ..Default::default()
        };

        // Parent is a flex column with indefinite height (e.g. flex: 1 1 0%)
        let parent_ctx = ParentLayoutContext {
            is_flex_column: true,
            has_definite_height: false,
        };

        let tf_style = convert_style_with_context(&child_style, Some(parent_ctx));
        assert_eq!(tf_style.size.height, tf::Dimension::auto());
        assert_eq!(tf_style.min_size.height, tf::LengthPercentageAuto::auto());
    }

    #[test]
    fn test_percentage_height_preserved_on_definite_parent() {
        let child_style = j2v_style::Style {
            height: Some(LengthPercentageAuto::Percent(1.0)),
            ..Default::default()
        };

        // Parent has a definite height (e.g. 1080px canvas or 500px card)
        let parent_ctx = ParentLayoutContext {
            is_flex_column: true,
            has_definite_height: true,
        };

        let tf_style = convert_style_with_context(&child_style, Some(parent_ctx));
        assert_eq!(tf_style.size.height, tf::Dimension::percent(1.0));
    }

    #[test]
    fn test_percentage_height_preserved_on_flex_row() {
        let child_style = j2v_style::Style {
            height: Some(LengthPercentageAuto::Percent(1.0)),
            ..Default::default()
        };

        // Parent is a flex row (cross axis is vertical)
        let parent_ctx = ParentLayoutContext {
            is_flex_column: false,
            has_definite_height: false,
        };

        let tf_style = convert_style_with_context(&child_style, Some(parent_ctx));
        assert_eq!(tf_style.size.height, tf::Dimension::percent(1.0));
    }

    #[test]
    fn test_calc_arena_push_resolve_round_trip() {
        let mut arena = CalcArena::default();
        let h1 = arena.push(MixedLengthCalc::new(1.0, -48.0));
        let h2 = arena.push(MixedLengthCalc::clamped(0.5, -20.0, Some(200.0), Some(400.0)));
        assert_ne!(h1, h2);
        assert_eq!(arena.resolve(h1, 1000.0), 952.0);
        assert_eq!(arena.resolve(h2, 300.0), 200.0);
        assert_eq!(arena.resolve(h2, 600.0), 280.0);
        assert_eq!(arena.resolve(h2, 1000.0), 400.0);
        // Unknown handles resolve to 0, never panic.
        assert_eq!(arena.resolve(taffy::CalcHandle::from_bits(8 << 3), 1000.0), 0.0);
        assert_eq!(arena.resolve(taffy::CalcHandle::from_bits(1 << 3), 1000.0), 952.0);
    }

    #[test]
    fn test_calc_lengths_convert_to_taffy_calc() {
        use j2v_types::values::LengthPercentage;
        let style = j2v_style::Style {
            width: Some(LengthPercentageAuto::Calc(MixedLengthCalc::new(1.0, -48.0))),
            left: Some(LengthPercentageAuto::Calc(MixedLengthCalc::new(0.5, -100.0))),
            padding_left: Some(LengthPercentage::Calc(MixedLengthCalc::new(0.1, 8.0))),
            ..Default::default()
        };
        let mut arena = CalcArena::default();
        let tf_style = convert_style_with_calc(&style, None, &mut arena);
        assert_eq!(arena.len(), 3);
        assert!(matches!(
            tf_style.size.width.expand(),
            taffy::ExpandedDimension::Calc(_)
        ));
        assert_eq!(arena.resolve(tf_style.size.width.calc_value(), 1000.0), 952.0);
        let left_handle = match tf_style.inset.left.expand() {
            taffy::ExpandedLengthPercentageAuto::Calc(h) => h,
            other => panic!("expected Calc inset, got {other:?}"),
        };
        assert_eq!(arena.resolve(left_handle, 800.0), 300.0);
        let pad_handle = match tf_style.padding.left.expand() {
            taffy::ExpandedLengthPercentage::Calc(h) => h,
            other => panic!("expected Calc padding, got {other:?}"),
        };
        assert_eq!(arena.resolve(pad_handle, 1000.0), 108.0);
    }

    #[test]
    fn test_nested_general_calc_resolves_through_arena() {
        use j2v_types::values::CalcExpr;
        let expr = CalcExpr::Min(vec![
            CalcExpr::Add(Box::new(CalcExpr::Pct(0.5)), Box::new(CalcExpr::Px(10.0))),
            CalcExpr::Sub(Box::new(CalcExpr::Pct(1.0)), Box::new(CalcExpr::Px(40.0))),
        ]);
        let style = j2v_style::Style {
            width: Some(LengthPercentageAuto::Calc(MixedLengthCalc::from_expr(expr))),
            height: Some(LengthPercentageAuto::Points(50.0)),
            ..Default::default()
        };
        let mut arena = CalcArena::default();
        let tf_style = convert_style_with_calc(&style, None, &mut arena);
        let handle = tf_style.size.width.calc_value();
        assert_eq!(arena.resolve(handle, 1000.0), 510.0);
        assert_eq!(arena.resolve(handle, 100.0), 60.0);
        assert_eq!(arena.resolve(handle, 2000.0), 1010.0);
    }

    #[test]
    fn test_multicol_maps_to_grid_tracks_and_spanner() {
        // column-count: 3; column-gap: 24px on a block container becomes a
        // 3-track grid; a column-span: all child spans every track.
        let style = j2v_style::Style {
            display: Some(j2v_style::Display::Block),
            column_count: Some("3".to_string()),
            column_gap: Some(j2v_types::values::LengthPercentage::Points(24.0)),
            ..Default::default()
        };
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.display, tf::Display::Grid);
        assert_eq!(tf_style.grid_template_columns.len(), 3);
        assert_eq!(tf_style.gap.width, tf::LengthPercentage::length(24.0));

        let child = j2v_style::Style {
            column_span: Some(j2v_style::ColumnSpan::All),
            ..Default::default()
        };
        let tf_child = convert_style(&child);
        assert_eq!(tf_child.grid_column.start, tf::line(1));
        assert_eq!(tf_child.grid_column.end, tf::line(-1));

        // Geometry: count wins over width when both fit; width caps count.
        let (n, w) = crate::engine::multicol_geometry(Some(960.0), Some(3), Some(300.0), 24.0);
        assert_eq!(n, Some(3));
        assert_eq!(w, Some(304.0));
        let (n, _) = crate::engine::multicol_geometry(Some(960.0), Some(5), Some(300.0), 24.0);
        assert_eq!(n, Some(3));
        let (n, _) = crate::engine::multicol_geometry(Some(960.0), None, Some(300.0), 24.0);
        assert_eq!(n, Some(3));
        let (n, w) = crate::engine::multicol_geometry(None, None, Some(300.0), 24.0);
        assert_eq!(n, None);
        assert_eq!(w, Some(300.0));
    }

    #[test]
    fn test_multicol_width_only_indefinite_maps_to_autofill() {
        let style = j2v_style::Style {
            display: Some(j2v_style::Display::Block),
            column_width: Some(LengthPercentageAuto::Points(300.0)),
            ..Default::default()
        };
        let tf_style = convert_style(&style);
        assert_eq!(tf_style.display, tf::Display::Grid);
        assert_eq!(tf_style.grid_template_columns.len(), 1);
        assert!(matches!(
            tf_style.grid_template_columns[0],
            tf::GridTemplateComponent::Repeat(_)
        ));
    }

    #[test]
    fn test_hr_ua_defaults_and_author_override() {
        // Bare <hr>: 100% wide, 1px tall, 8px block margins.
        let bare = j2v_style::Style::default();
        let mut tf_style = convert_style(&bare);
        apply_hr_ua_defaults(&mut tf_style, &bare);
        assert_eq!(tf_style.size.width, tf::Dimension::percent(1.0));
        assert_eq!(tf_style.size.height, tf::Dimension::length(1.0));
        assert_eq!(tf_style.margin.top, tf::LengthPercentageAuto::length(8.0));
        assert_eq!(tf_style.margin.bottom, tf::LengthPercentageAuto::length(8.0));

        // Explicit height wins: no UA size/margin rewrite.
        let authored = j2v_style::Style {
            height: Some(LengthPercentageAuto::Points(4.0)),
            ..Default::default()
        };
        assert!(hr_style_has_explicit_box(&authored));
        let mut tf_style = convert_style(&authored);
        apply_hr_ua_defaults(&mut tf_style, &authored);
        assert_eq!(tf_style.size.height, tf::Dimension::length(4.0));
        assert_eq!(tf_style.margin.top, tf::LengthPercentageAuto::length(0.0));

        // Explicit backgroundColor also opts out.
        let bg = j2v_style::Style {
            background_color: Some(j2v_types::values::Color::new(1.0, 0.0, 0.0, 1.0)),
            ..Default::default()
        };
        assert!(hr_style_has_explicit_box(&bg));
    }
}

