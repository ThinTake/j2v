use kurbo::{Point, Rect, Size, Vec2};
use std::collections::HashMap;
use taffy::prelude as tf;

use crate::converter::CalcArena;

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedLayoutNode {
    pub node_id: String,
    pub bounds: Rect,
    pub children: Vec<ComputedLayoutNode>,
}

/// Measure callback for leaf nodes in [`CalcTaffyTree`]. Mirrors the shape of
/// Taffy 0.7's measure function: known dimensions first, then available
/// space, node id, mutable node context, and the node's style.
pub type CalcMeasureFn<T> = dyn FnMut(
        tf::Size<Option<f32>>,
        tf::Size<tf::AvailableSpace>,
        tf::NodeId,
        Option<&mut T>,
        &tf::Style,
    ) -> tf::Size<f32>;

struct CalcNode<T> {
    style: tf::Style,
    context: Option<T>,
    children: Vec<tf::NodeId>,
    cache: taffy::Cache,
    unrounded_layout: tf::Layout,
    final_layout: tf::Layout,
    hoisted_children: Vec<tf::NodeId>,
    detailed_layout_info: taffy::DetailedLayoutInfo,
}

impl<T> CalcNode<T> {
    fn new(style: tf::Style, context: Option<T>, children: Vec<tf::NodeId>) -> Self {
        Self {
            style,
            context,
            children,
            cache: taffy::Cache::new(),
            unrounded_layout: tf::Layout::with_order(0),
            final_layout: tf::Layout::with_order(0),
            hoisted_children: Vec::new(),
            detailed_layout_info: taffy::DetailedLayoutInfo::None,
        }
    }
}

fn node_index(id: tf::NodeId) -> usize {
    usize::from(id)
}

/// A Taffy tree that resolves `calc()` values against a [`CalcArena`].
///
/// Built-in `TaffyTree::compute_layout_with_measure` in Taffy 0.16 hard-codes
/// calc resolution to `0.0` (its internal view has no arena), so mixed-unit
/// layout needs a custom tree implementing Taffy's low-level traits — the
/// same approach as Taffy's own `custom_tree_vec` example. Dispatch inside
/// `compute_child_layout` mirrors `TaffyView`: cached layout, then
/// flex/grid/block/leaf by `display`, then the out-of-flow pass on full
/// layout runs.
///
/// `!Send`/`!Sync` by construction (styles hold `CalcHandle`s); keep it
/// strictly local to one layout computation and drop it with the arena.
/// The tree owns its [`CalcArena`] so styles can be converted (minting
/// handles) while the tree is being built.
pub struct CalcTaffyTree<T, F> {
    nodes: Vec<CalcNode<T>>,
    calc: CalcArena,
    measure: F,
    use_rounding: bool,
    dummy_style: tf::Style,
    dummy_detailed: taffy::DetailedLayoutInfo,
}

impl<T, F> CalcTaffyTree<T, F> {
    pub fn new(measure: F) -> Self {
        Self {
            nodes: Vec::new(),
            calc: CalcArena::default(),
            measure,
            use_rounding: true,
            dummy_style: tf::Style::default(),
            dummy_detailed: taffy::DetailedLayoutInfo::None,
        }
    }

    pub fn calc_arena(&self) -> &CalcArena {
        &self.calc
    }

    pub fn calc_arena_mut(&mut self) -> &mut CalcArena {
        &mut self.calc
    }

    pub fn push_calc(&mut self, expr: j2v_types::values::MixedLengthCalc) -> taffy::CalcHandle {
        self.calc.push(expr)
    }

    pub fn enable_rounding(&mut self) {
        self.use_rounding = true;
    }

    pub fn disable_rounding(&mut self) {
        self.use_rounding = false;
    }

    pub fn new_leaf(&mut self, style: tf::Style) -> tf::NodeId {
        self.new_leaf_with_context(style, None)
    }

    pub fn new_leaf_with_context(&mut self, style: tf::Style, context: Option<T>) -> tf::NodeId {
        let id = tf::NodeId::from(self.nodes.len());
        self.nodes.push(CalcNode::new(style, context, Vec::new()));
        id
    }

    pub fn new_with_children(
        &mut self,
        style: tf::Style,
        context: Option<T>,
        children: &[tf::NodeId],
    ) -> tf::NodeId {
        let id = tf::NodeId::from(self.nodes.len());
        self.nodes.push(CalcNode::new(style, context, children.to_vec()));
        id
    }

    pub fn style(&self, node_id: tf::NodeId) -> Option<&tf::Style> {
        self.nodes.get(node_index(node_id)).map(|n| &n.style)
    }

    fn style_ref(&self, node_id: tf::NodeId) -> &tf::Style {
        self.nodes
            .get(node_index(node_id))
            .map(|n| &n.style)
            .unwrap_or(&self.dummy_style)
    }

    pub fn layout(&self, node_id: tf::NodeId) -> Option<&tf::Layout> {
        self.nodes.get(node_index(node_id)).map(|n| {
            if self.use_rounding {
                &n.final_layout
            } else {
                &n.unrounded_layout
            }
        })
    }

    pub fn children(&self, node_id: tf::NodeId) -> &[tf::NodeId] {
        self.nodes
            .get(node_index(node_id))
            .map(|n| n.children.as_slice())
            .unwrap_or(&[])
    }

}

impl<T, F> CalcTaffyTree<T, F>
where
    F: FnMut(
        tf::Size<Option<f32>>,
        tf::Size<tf::AvailableSpace>,
        tf::NodeId,
        Option<&mut T>,
        &tf::Style,
    ) -> tf::Size<f32>,
{
    pub fn compute_layout(&mut self, root: tf::NodeId, available_space: tf::Size<tf::AvailableSpace>) {
        taffy::compute_root_layout(self, root, available_space);
        if self.use_rounding {
            taffy::round_layout(self, root);
        }
    }
}

impl<T, F> CalcTaffyTree<T, F>
where
    F: FnMut(
        tf::Size<Option<f32>>,
        tf::Size<tf::AvailableSpace>,
        tf::NodeId,
        Option<&mut T>,
        &tf::Style,
    ) -> tf::Size<f32>,
{
    fn compute_child_layout_inner(
        &mut self,
        node_id: tf::NodeId,
        inputs: taffy::LayoutInput,
        #[allow(clippy::used_underscore_binding)] block_ctx: Option<&mut taffy::BlockContext<'_>>,
    ) -> taffy::LayoutOutput {
        let _ = &block_ctx;
        if inputs.run_mode == taffy::RunMode::PerformHiddenLayout {
            if let Some(node) = self.nodes.get_mut(node_index(node_id)) {
                node.final_layout = tf::Layout::with_order(0);
            }
            return taffy::compute_hidden_layout(self, node_id);
        }
        taffy::compute_cached_layout(self, node_id, inputs, |tree, node_id, inputs| {
            let display = tree.style_ref(node_id).display;
            let has_children = !tree.children(node_id).is_empty();
            let mut output = match (display, has_children) {
                (tf::Display::None, _) => taffy::compute_hidden_layout(tree, node_id),
                (tf::Display::Block, true) => {
                    taffy::compute_block_layout(tree, node_id, inputs, block_ctx)
                }
                (tf::Display::FlowRoot, true) => {
                    taffy::compute_block_layout(tree, node_id, inputs, None)
                }
                (tf::Display::Flex, true) => taffy::compute_flexbox_layout(tree, node_id, inputs),
                (tf::Display::Grid, true) => taffy::compute_grid_layout(tree, node_id, inputs),
                _ => {
                    let style = tree.style_ref(node_id).clone();
                    taffy::compute_leaf_layout(inputs, &style, |handle, basis| tree.calc.resolve(handle, basis), |known, available| {
                        let context = tree
                            .nodes
                            .get_mut(node_index(node_id))
                            .and_then(|n| n.context.as_mut());
                        (tree.measure)(known, available, node_id, context, &style)
                    })
                }
            };
            if inputs.run_mode == taffy::RunMode::PerformLayout {
                taffy::compute_oof_layout(tree, node_id, &mut output);
            }
            output
        })
    }
}

impl<'a, T, F> taffy::TraversePartialTree for CalcTaffyTree<T, F> {
    type ChildIter<'b>
        = std::iter::Copied<std::slice::Iter<'b, tf::NodeId>>
    where
        Self: 'b;

    fn child_ids(&self, parent_node_id: tf::NodeId) -> Self::ChildIter<'_> {
        self.children(parent_node_id).iter().copied()
    }

    fn child_count(&self, parent_node_id: tf::NodeId) -> usize {
        self.children(parent_node_id).len()
    }

    fn get_child_id(&self, parent_node_id: tf::NodeId, child_index: usize) -> tf::NodeId {
        self.children(parent_node_id)
            .get(child_index)
            .copied()
            .unwrap_or_else(|| tf::NodeId::from(usize::MAX))
    }
}

impl<'a, T, F> taffy::TraverseTree for CalcTaffyTree<T, F> {}

impl<'a, T, F> taffy::LayoutPartialTree for CalcTaffyTree<T, F>
where
    F: FnMut(
        tf::Size<Option<f32>>,
        tf::Size<tf::AvailableSpace>,
        tf::NodeId,
        Option<&mut T>,
        &tf::Style,
    ) -> tf::Size<f32>,
{
    type CoreContainerStyle<'b>
        = &'b tf::Style
    where
        Self: 'b;
    type CustomIdent = String;

    fn get_core_container_style(&self, node_id: tf::NodeId) -> Self::CoreContainerStyle<'_> {
        self.style_ref(node_id)
    }

    fn resolve_calc_value(&self, val: taffy::CalcHandle, basis: f32) -> f32 {
        self.calc.resolve(val, basis)
    }

    fn set_unrounded_layout(&mut self, node_id: tf::NodeId, layout: &tf::Layout) {
        if let Some(node) = self.nodes.get_mut(node_index(node_id)) {
            node.unrounded_layout = *layout;
        }
    }

    fn compute_child_layout(
        &mut self,
        node_id: tf::NodeId,
        inputs: taffy::LayoutInput,
    ) -> taffy::LayoutOutput {
        self.compute_child_layout_inner(node_id, inputs, None)
    }
}

impl<'a, T, F> taffy::LayoutContainingBlock for CalcTaffyTree<T, F>
where
    F: FnMut(
        tf::Size<Option<f32>>,
        tf::Size<tf::AvailableSpace>,
        tf::NodeId,
        Option<&mut T>,
        &tf::Style,
    ) -> tf::Size<f32>,
{
    type OofItemStyle<'b>
        = &'b tf::Style
    where
        Self: 'b;

    fn get_oof_item_style(&self, node_id: tf::NodeId) -> Self::OofItemStyle<'_> {
        self.style_ref(node_id)
    }

    fn clear_hoisted_children(&mut self, node_id: tf::NodeId) {
        if let Some(node) = self.nodes.get_mut(node_index(node_id)) {
            node.hoisted_children.clear();
        }
    }

    fn add_hoisted_children(&mut self, node_id: tf::NodeId, hoisted: &[tf::NodeId]) {
        if let Some(node) = self.nodes.get_mut(node_index(node_id)) {
            node.hoisted_children.extend_from_slice(hoisted);
        }
    }

    fn get_detailed_layout_info(
        &self,
        node_id: tf::NodeId,
    ) -> &taffy::DetailedLayoutInfo<Self::CustomIdent> {
        self.nodes
            .get(node_index(node_id))
            .map(|n| &n.detailed_layout_info)
            .unwrap_or(&self.dummy_detailed)
    }
}

impl<'a, T, F> taffy::CacheTree for CalcTaffyTree<T, F> {
    fn cache_get(&self, node_id: tf::NodeId, input: &taffy::LayoutInput) -> Option<taffy::LayoutOutput> {
        self.nodes.get(node_index(node_id)).and_then(|n| n.cache.get(input))
    }

    fn cache_store(&mut self, node_id: tf::NodeId, input: &taffy::LayoutInput, output: taffy::LayoutOutput) {
        if let Some(node) = self.nodes.get_mut(node_index(node_id)) {
            node.cache.store(input, output);
        }
    }

    fn cache_clear(&mut self, node_id: tf::NodeId) {
        if let Some(node) = self.nodes.get_mut(node_index(node_id)) {
            node.cache.clear();
        }
    }
}

impl<'a, T, F> taffy::LayoutFlexboxContainer for CalcTaffyTree<T, F>
where
    F: FnMut(
        tf::Size<Option<f32>>,
        tf::Size<tf::AvailableSpace>,
        tf::NodeId,
        Option<&mut T>,
        &tf::Style,
    ) -> tf::Size<f32>,
{
    type FlexboxContainerStyle<'b>
        = &'b tf::Style
    where
        Self: 'b;
    type FlexboxItemStyle<'b>
        = &'b tf::Style
    where
        Self: 'b;

    fn get_flexbox_container_style(&self, node_id: tf::NodeId) -> Self::FlexboxContainerStyle<'_> {
        self.style_ref(node_id)
    }

    fn get_flexbox_child_style(&self, child_node_id: tf::NodeId) -> Self::FlexboxItemStyle<'_> {
        self.style_ref(child_node_id)
    }
}

impl<'a, T, F> taffy::LayoutGridContainer for CalcTaffyTree<T, F>
where
    F: FnMut(
        tf::Size<Option<f32>>,
        tf::Size<tf::AvailableSpace>,
        tf::NodeId,
        Option<&mut T>,
        &tf::Style,
    ) -> tf::Size<f32>,
{
    type GridContainerStyle<'b>
        = &'b tf::Style
    where
        Self: 'b;
    type GridItemStyle<'b>
        = &'b tf::Style
    where
        Self: 'b;

    fn get_grid_container_style(&self, node_id: tf::NodeId) -> Self::GridContainerStyle<'_> {
        self.style_ref(node_id)
    }

    fn get_grid_child_style(&self, child_node_id: tf::NodeId) -> Self::GridItemStyle<'_> {
        self.style_ref(child_node_id)
    }

    fn set_detailed_grid_info(
        &mut self,
        node_id: tf::NodeId,
        detailed_grid_info: taffy::DetailedGridInfo<Self::CustomIdent>,
    ) {
        if let Some(node) = self.nodes.get_mut(node_index(node_id)) {
            node.detailed_layout_info =
                taffy::DetailedLayoutInfo::Grid(Box::new(detailed_grid_info));
        }
    }
}

impl<'a, T, F> taffy::LayoutBlockContainer for CalcTaffyTree<T, F>
where
    F: FnMut(
        tf::Size<Option<f32>>,
        tf::Size<tf::AvailableSpace>,
        tf::NodeId,
        Option<&mut T>,
        &tf::Style,
    ) -> tf::Size<f32>,
{
    type BlockContainerStyle<'b>
        = &'b tf::Style
    where
        Self: 'b;
    type BlockItemStyle<'b>
        = &'b tf::Style
    where
        Self: 'b;

    fn get_block_container_style(&self, node_id: tf::NodeId) -> Self::BlockContainerStyle<'_> {
        self.style_ref(node_id)
    }

    fn get_block_child_style(&self, child_node_id: tf::NodeId) -> Self::BlockItemStyle<'_> {
        self.style_ref(child_node_id)
    }

    fn compute_block_child_layout(
        &mut self,
        node_id: tf::NodeId,
        inputs: taffy::LayoutInput,
        block_ctx: Option<&mut taffy::BlockContext<'_>>,
    ) -> taffy::LayoutOutput {
        self.compute_child_layout_inner(node_id, inputs, block_ctx)
    }
}

impl<'a, T, F> taffy::RoundTree for CalcTaffyTree<T, F> {
    fn get_unrounded_layout(&self, node_id: tf::NodeId) -> tf::Layout {
        self.nodes
            .get(node_index(node_id))
            .map(|n| n.unrounded_layout)
            .unwrap_or_else(|| tf::Layout::with_order(0))
    }

    fn set_final_layout(&mut self, node_id: tf::NodeId, layout: &tf::Layout) {
        if let Some(node) = self.nodes.get_mut(node_index(node_id)) {
            node.final_layout = *layout;
        }
    }

    fn is_out_of_flow(&self, node_id: tf::NodeId) -> bool {
        match self.style(node_id) {
            Some(style) => style.position.is_out_of_flow() && style.display != tf::Display::None,
            None => false,
        }
    }

    fn hoisted_child_count(&self, node_id: tf::NodeId) -> usize {
        self.nodes.get(node_index(node_id)).map(|n| n.hoisted_children.len()).unwrap_or(0)
    }

    fn get_hoisted_child_id(&self, node_id: tf::NodeId, index: usize) -> tf::NodeId {
        self.nodes
            .get(node_index(node_id))
            .and_then(|n| n.hoisted_children.get(index))
            .copied()
            .unwrap_or_else(|| tf::NodeId::from(usize::MAX))
    }
}

/// Effective multi-column geometry: column count `N` and column width
/// `W = (available - (N-1)*gap) / N`. `count` is the authored
/// `column-count`, `width` the authored `column-width` in px, `available`
/// the container content width when definite. Returns `(None, width)` when
/// neither count nor a definite available width can pin `N` (callers fall
/// back to `repeat(auto-fill, minmax(width, 1fr))` tracks).
pub fn multicol_geometry(
    available: Option<f32>,
    count: Option<usize>,
    width: Option<f32>,
    gap: f32,
) -> (Option<usize>, Option<f32>) {
    let gap = if gap.is_finite() && gap > 0.0 { gap } else { 0.0 };
    let from_width = |avail: f32, w: f32| -> usize {
        if w + gap <= 0.0 {
            1
        } else {
            (((avail + gap) / (w + gap)).floor() as usize).max(1)
        }
    };
    let n = match (count, width, available) {
        (Some(c), Some(w), Some(a)) => Some(c.min(from_width(a, w)).max(1)),
        (Some(c), _, _) => Some(c.max(1)),
        (None, Some(w), Some(a)) => Some(from_width(a, w)),
        _ => None,
    };
    let w = match (available, n, width) {
        (Some(a), Some(n), _) if n > 0 => {
            Some(((a - (n as f32 - 1.0) * gap) / n as f32).max(0.0))
        }
        _ => width,
    };
    (n, w)
}

pub fn flatten_layout<T, F>(
    tree: &CalcTaffyTree<T, F>,
    node_id: tf::NodeId,
    parent_offset: Vec2,
    id_map: &HashMap<tf::NodeId, String>,
) -> ComputedLayoutNode {
    let layout = tree
        .layout(node_id)
        .copied()
        .unwrap_or_else(|| tf::Layout::with_order(0));
    let abs_origin = parent_offset + Vec2::new(layout.location.x as f64, layout.location.y as f64);
    let bounds = Rect::from_origin_size(
        Point::new(abs_origin.x, abs_origin.y),
        Size::new(layout.size.width as f64, layout.size.height as f64),
    );

    let child_ids = tree.children(node_id);
    let mut computed_children = Vec::with_capacity(child_ids.len());

    for child_id in child_ids {
        let child_id = *child_id;
        computed_children.push(flatten_layout(tree, child_id, abs_origin, id_map));
    }

    ComputedLayoutNode {
        node_id: id_map.get(&node_id).cloned().unwrap_or_default(),
        bounds,
        children: computed_children,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::values::MixedLengthCalc;
    use taffy::prelude as tf;

    fn zero_measure<T>(
        _known: tf::Size<Option<f32>>,
        _available: tf::Size<tf::AvailableSpace>,
        _id: tf::NodeId,
        _ctx: Option<&mut T>,
        _style: &tf::Style,
    ) -> tf::Size<f32> {
        tf::Size::ZERO
    }

    fn sized_leaf<T, F>(tree: &mut CalcTaffyTree<T, F>, w: f32, h: f32) -> tf::NodeId {
        tree.new_leaf_with_context(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(w),
                    height: tf::Dimension::length(h),
                },
                ..Default::default()
            },
            None,
        )
    }

    #[test]
    fn test_basic_taffy_layout() {
        let mut tree = CalcTaffyTree::<(), _>::new(zero_measure);
        let child = tree.new_leaf_with_context(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(100.0),
                    height: tf::Dimension::length(50.0),
                },
                ..Default::default()
            },
            None,
        );

        let root = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(800.0),
                    height: tf::Dimension::length(600.0),
                },
                display: tf::Display::Flex,
                justify_content: tf::JustifyContent::CENTER,
                align_items: tf::AlignItems::CENTER,
                ..Default::default()
            },
            None,
            &[child],
        );

        tree.compute_layout(root, tf::Size {
            width: tf::AvailableSpace::Definite(800.0),
            height: tf::AvailableSpace::Definite(600.0),
        });

        let mut id_map = HashMap::new();
        id_map.insert(root, "root".to_string());
        id_map.insert(child, "child".to_string());

        let flattened = flatten_layout(&tree, root, Vec2::new(0.0, 0.0), &id_map);
        assert_eq!(flattened.node_id, "root");
        assert_eq!(flattened.children.len(), 1);
        let child_layout = &flattened.children[0];
        assert_eq!(child_layout.node_id, "child");
        assert_eq!(child_layout.bounds.x0, 350.0);
        assert_eq!(child_layout.bounds.y0, 275.0);
        assert_eq!(child_layout.bounds.width(), 100.0);
        assert_eq!(child_layout.bounds.height(), 50.0);
    }

    #[test]
    fn test_measure_func() {
        let mut tree = CalcTaffyTree::new(
            |_known: tf::Size<Option<f32>>,
             _available: tf::Size<tf::AvailableSpace>,
             _id: tf::NodeId,
             context: Option<&mut String>,
             _style: &tf::Style| {
                match context {
                    Some(text) => tf::Size {
                        width: text.len() as f32 * 10.0,
                        height: 24.0,
                    },
                    None => tf::Size::ZERO,
                }
            },
        );
        let child = tree.new_leaf_with_context(tf::Style::default(), Some("measure me".to_string()));

        let root = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(800.0),
                    height: tf::Dimension::length(600.0),
                },
                align_items: tf::AlignItems::FLEX_START,
                ..Default::default()
            },
            None,
            &[child],
        );

        tree.compute_layout(root, tf::Size {
            width: tf::AvailableSpace::Definite(800.0),
            height: tf::AvailableSpace::Definite(600.0),
        });

        let mut id_map = HashMap::new();
        id_map.insert(root, "root".to_string());
        id_map.insert(child, "child".to_string());

        let flattened = flatten_layout(&tree, root, Vec2::new(0.0, 0.0), &id_map);
        let child_layout = &flattened.children[0];
        assert_eq!(child_layout.bounds.width(), 100.0);
        assert_eq!(child_layout.bounds.height(), 24.0);
    }

    #[test]
    fn test_calc_width_resolves_against_container() {
        let mut tree = CalcTaffyTree::<(), _>::new(zero_measure);
        let handle = tree.push_calc(MixedLengthCalc::new(1.0, -48.0));
        let child = tree.new_leaf_with_context(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::calc(handle),
                    height: tf::Dimension::length(50.0),
                },
                ..Default::default()
            },
            None,
        );
        let root = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(1000.0),
                    height: tf::Dimension::length(600.0),
                },
                display: tf::Display::Flex,
                ..Default::default()
            },
            None,
            &[child],
        );
        tree.compute_layout(root, tf::Size {
            width: tf::AvailableSpace::Definite(1000.0),
            height: tf::AvailableSpace::Definite(600.0),
        });
        assert_eq!(tree.layout(child).unwrap().size.width, 952.0);
    }

    #[test]
    fn test_calc_clamp_at_three_container_widths() {
        for (basis, expected) in [(300.0f32, 200.0f32), (600.0, 280.0), (1000.0, 400.0)] {
            let mut tree = CalcTaffyTree::<(), _>::new(zero_measure);
            let handle = tree.push_calc(MixedLengthCalc::clamped(
                0.5,
                -20.0,
                Some(200.0),
                Some(400.0),
            ));
            let child = tree.new_leaf_with_context(
                tf::Style {
                    size: tf::Size {
                        width: tf::Dimension::calc(handle),
                        height: tf::Dimension::length(50.0),
                    },
                    ..Default::default()
                },
                None,
            );
            let root = tree.new_with_children(
                tf::Style {
                    size: tf::Size {
                        width: tf::Dimension::length(basis),
                        height: tf::Dimension::length(600.0),
                    },
                    display: tf::Display::Flex,
                    ..Default::default()
                },
                None,
                &[child],
            );
            tree.compute_layout(root, tf::Size {
                width: tf::AvailableSpace::Definite(basis),
                height: tf::AvailableSpace::Definite(600.0),
            });
            assert_eq!(
                tree.layout(child).unwrap().size.width,
                expected,
                "basis {basis}"
            );
        }
    }

    #[test]
    fn test_calc_absolute_left_offsets_in_container() {
        let mut tree = CalcTaffyTree::<(), _>::new(zero_measure);
        let handle = tree.push_calc(MixedLengthCalc::new(0.5, -100.0));
        let child = tree.new_leaf_with_context(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(100.0),
                    height: tf::Dimension::length(50.0),
                },
                position: tf::Position::Absolute,
                inset: tf::Rect {
                    left: tf::LengthPercentageAuto::calc(handle),
                    right: tf::LengthPercentageAuto::auto(),
                    top: tf::LengthPercentageAuto::auto(),
                    bottom: tf::LengthPercentageAuto::auto(),
                },
                ..Default::default()
            },
            None,
        );
        let root = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(800.0),
                    height: tf::Dimension::length(600.0),
                },
                display: tf::Display::Flex,
                position: tf::Position::Relative,
                ..Default::default()
            },
            None,
            &[child],
        );
        tree.compute_layout(root, tf::Size {
            width: tf::AvailableSpace::Definite(800.0),
            height: tf::AvailableSpace::Definite(600.0),
        });
        assert_eq!(tree.layout(child).unwrap().location.x, 300.0);
    }

    #[test]
    fn test_flexbox_mechanics() {
        let mut tree = CalcTaffyTree::<(), _>::new(zero_measure);

        // 1. Test flex_grow
        let c1 = tree.new_leaf_with_context(
            tf::Style {
                flex_grow: 1.0,
                ..Default::default()
            },
            None,
        );
        let c2 = tree.new_leaf_with_context(
            tf::Style {
                flex_grow: 2.0,
                ..Default::default()
            },
            None,
        );
        let c3 = tree.new_leaf_with_context(
            tf::Style {
                flex_grow: 3.0,
                ..Default::default()
            },
            None,
        );

        let root_grow = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(600.0),
                    height: tf::Dimension::length(100.0),
                },
                display: tf::Display::Flex,
                flex_direction: tf::FlexDirection::Row,
                ..Default::default()
            },
            None,
            &[c1, c2, c3],
        );

        tree.compute_layout(root_grow, tf::Size {
            width: tf::AvailableSpace::Definite(600.0),
            height: tf::AvailableSpace::Definite(100.0),
        });

        let l1 = tree.layout(c1).unwrap();
        let l2 = tree.layout(c2).unwrap();
        let l3 = tree.layout(c3).unwrap();
        assert_eq!(l1.size.width, 100.0);
        assert_eq!(l2.size.width, 200.0);
        assert_eq!(l3.size.width, 300.0);

        // 2. Test justify_content: SpaceBetween
        let j1 = sized_leaf(&mut tree, 50.0, 50.0);
        let j2 = sized_leaf(&mut tree, 50.0, 50.0);
        let j3 = sized_leaf(&mut tree, 50.0, 50.0);

        let root_justify = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(500.0),
                    height: tf::Dimension::length(100.0),
                },
                display: tf::Display::Flex,
                flex_direction: tf::FlexDirection::Row,
                justify_content: tf::JustifyContent::SPACE_BETWEEN,
                ..Default::default()
            },
            None,
            &[j1, j2, j3],
        );

        tree.compute_layout(root_justify, tf::Size {
            width: tf::AvailableSpace::Definite(500.0),
            height: tf::AvailableSpace::Definite(100.0),
        });

        let lj1 = tree.layout(j1).unwrap();
        let lj2 = tree.layout(j2).unwrap();
        let lj3 = tree.layout(j3).unwrap();
        assert_eq!(lj1.location.x, 0.0);
        assert_eq!(lj2.location.x, 225.0);
        assert_eq!(lj3.location.x, 450.0);

        // 3. Test align_items: Center & align_self override
        let a1 = sized_leaf(&mut tree, 50.0, 30.0);
        let a2_override = tree.new_leaf_with_context(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(50.0),
                    height: tf::Dimension::length(30.0),
                },
                align_self: Some(tf::AlignSelf::FLEX_END),
                ..Default::default()
            },
            None,
        );

        let root_align_center = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(200.0),
                    height: tf::Dimension::length(100.0),
                },
                display: tf::Display::Flex,
                align_items: tf::AlignItems::CENTER,
                ..Default::default()
            },
            None,
            &[a1, a2_override],
        );
        tree.compute_layout(root_align_center, tf::Size {
            width: tf::AvailableSpace::Definite(200.0),
            height: tf::AvailableSpace::Definite(100.0),
        });
        let la1 = tree.layout(a1).unwrap();
        let la2 = tree.layout(a2_override).unwrap();
        assert_eq!(la1.location.y, 35.0);
        assert_eq!(la2.location.y, 70.0);

        // 4. Test convert_style margins: default must be length(0.0), not Auto
        let j2v_s = j2v_types::style::Style::default();
        let tf_conv = crate::convert_style(&j2v_s);
        assert_eq!(tf_conv.margin.left, tf::LengthPercentageAuto::length(0.0));
        assert_eq!(tf_conv.margin.right, tf::LengthPercentageAuto::length(0.0));
        assert_eq!(tf_conv.margin.top, tf::LengthPercentageAuto::length(0.0));
        assert_eq!(tf_conv.margin.bottom, tf::LengthPercentageAuto::length(0.0));

        // 5. Test margin directional behavior with FlexEnd
        let m_right_box = tree.new_leaf_with_context(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(200.0),
                    height: tf::Dimension::length(100.0),
                },
                margin: tf::Rect {
                    left: tf::LengthPercentageAuto::length(0.0),
                    right: tf::LengthPercentageAuto::length(50.0),
                    top: tf::LengthPercentageAuto::length(0.0),
                    bottom: tf::LengthPercentageAuto::length(0.0),
                },
                ..Default::default()
            },
            None,
        );
        let root_m_right = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(500.0),
                    height: tf::Dimension::length(200.0),
                },
                display: tf::Display::Flex,
                justify_content: tf::JustifyContent::FLEX_END,
                ..Default::default()
            },
            None,
            &[m_right_box],
        );
        tree.compute_layout(root_m_right, tf::Size {
            width: tf::AvailableSpace::Definite(500.0),
            height: tf::AvailableSpace::Definite(200.0),
        });
        let l_mr = tree.layout(m_right_box).unwrap();
        assert_eq!(l_mr.location.x, 250.0);

        // 6. Test marginBottom with column FlexEnd
        let m_bottom_box = tree.new_leaf_with_context(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(200.0),
                    height: tf::Dimension::length(60.0),
                },
                margin: tf::Rect {
                    left: tf::LengthPercentageAuto::length(0.0),
                    right: tf::LengthPercentageAuto::length(0.0),
                    top: tf::LengthPercentageAuto::length(0.0),
                    bottom: tf::LengthPercentageAuto::length(40.0),
                },
                ..Default::default()
            },
            None,
        );
        let root_m_bottom = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::length(500.0),
                    height: tf::Dimension::length(200.0),
                },
                display: tf::Display::Flex,
                flex_direction: tf::FlexDirection::Column,
                justify_content: tf::JustifyContent::FLEX_END,
                ..Default::default()
            },
            None,
            &[m_bottom_box],
        );
        tree.compute_layout(root_m_bottom, tf::Size {
            width: tf::AvailableSpace::Definite(500.0),
            height: tf::AvailableSpace::Definite(200.0),
        });
        let l_mb = tree.layout(m_bottom_box).unwrap();
        assert_eq!(l_mb.location.y, 100.0);
    }
}

