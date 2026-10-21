use kurbo::{Point, Rect, Size, Vec2};
use taffy::prelude as tf;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedLayoutNode {
    pub node_id: String,
    pub bounds: Rect,
    pub children: Vec<ComputedLayoutNode>,
}

pub fn flatten_layout<T>(
    tree: &tf::TaffyTree<T>,
    node_id: tf::NodeId,
    parent_offset: Vec2,
    id_map: &HashMap<tf::NodeId, String>,
) -> ComputedLayoutNode {
    let layout = tree.layout(node_id).unwrap();
    let abs_origin = parent_offset + Vec2::new(layout.location.x as f64, layout.location.y as f64);
    let bounds = Rect::from_origin_size(
        Point::new(abs_origin.x, abs_origin.y),
        Size::new(layout.size.width as f64, layout.size.height as f64),
    );

    let child_ids = tree.children(node_id).unwrap_or_default();
    let mut computed_children = Vec::with_capacity(child_ids.len());

    for child_id in child_ids {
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
    use taffy::prelude as tf;

    #[test]
    fn test_basic_taffy_layout() {
        let mut tree: tf::TaffyTree<()> = tf::TaffyTree::new();
        let child = tree.new_leaf(tf::Style {
            size: tf::Size {
                width: tf::Dimension::Length(100.0),
                height: tf::Dimension::Length(50.0),
            },
            ..Default::default()
        }).unwrap();

        let root = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::Length(800.0),
                    height: tf::Dimension::Length(600.0),
                },
                display: tf::Display::Flex,
                justify_content: Some(tf::JustifyContent::Center),
                align_items: Some(tf::AlignItems::Center),
                ..Default::default()
            },
            &[child],
        ).unwrap();

        tree.compute_layout(root, tf::Size {
            width: tf::AvailableSpace::Definite(800.0),
            height: tf::AvailableSpace::Definite(600.0),
        }).unwrap();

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
        let mut tree: tf::TaffyTree<String> = tf::TaffyTree::new();
        let child = tree.new_leaf_with_context(
            tf::Style::default(),
            "measure me".to_string(),
        ).unwrap();

        let root = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::Length(800.0),
                    height: tf::Dimension::Length(600.0),
                },
                align_items: Some(tf::AlignItems::FlexStart),
                ..Default::default()
            },
            &[child],
        ).unwrap();


        tree.compute_layout_with_measure(
            root,
            tf::Size {
                width: tf::AvailableSpace::Definite(800.0),
                height: tf::AvailableSpace::Definite(600.0),
            },
            |_known_dimensions, _available_space, _node_id, context, _style| {
                if let Some(text) = context {
                    tf::Size {
                        width: text.len() as f32 * 10.0,
                        height: 24.0,
                    }
                } else {
                    tf::Size::ZERO
                }
            },
        ).unwrap();

        let mut id_map = HashMap::new();
        id_map.insert(root, "root".to_string());
        id_map.insert(child, "child".to_string());

        let flattened = flatten_layout(&tree, root, Vec2::new(0.0, 0.0), &id_map);
        let child_layout = &flattened.children[0];
        assert_eq!(child_layout.bounds.width(), 100.0);
        assert_eq!(child_layout.bounds.height(), 24.0);
    }

    #[test]
    fn test_flexbox_mechanics() {
        let mut tree: tf::TaffyTree<()> = tf::TaffyTree::new();

        // 1. Test flex_grow
        let c1 = tree.new_leaf(tf::Style {
            flex_grow: 1.0,
            ..Default::default()
        }).unwrap();
        let c2 = tree.new_leaf(tf::Style {
            flex_grow: 2.0,
            ..Default::default()
        }).unwrap();
        let c3 = tree.new_leaf(tf::Style {
            flex_grow: 3.0,
            ..Default::default()
        }).unwrap();

        let root_grow = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::Length(600.0),
                    height: tf::Dimension::Length(100.0),
                },
                display: tf::Display::Flex,
                flex_direction: tf::FlexDirection::Row,
                ..Default::default()
            },
            &[c1, c2, c3],
        ).unwrap();

        tree.compute_layout(root_grow, tf::Size {
            width: tf::AvailableSpace::Definite(600.0),
            height: tf::AvailableSpace::Definite(100.0),
        }).unwrap();

        let l1 = tree.layout(c1).unwrap();
        let l2 = tree.layout(c2).unwrap();
        let l3 = tree.layout(c3).unwrap();
        assert_eq!(l1.size.width, 100.0);
        assert_eq!(l2.size.width, 200.0);
        assert_eq!(l3.size.width, 300.0);

        // 2. Test justify_content: SpaceBetween
        let j1 = tree.new_leaf(tf::Style {
            size: tf::Size { width: tf::Dimension::Length(50.0), height: tf::Dimension::Length(50.0) },
            ..Default::default()
        }).unwrap();
        let j2 = tree.new_leaf(tf::Style {
            size: tf::Size { width: tf::Dimension::Length(50.0), height: tf::Dimension::Length(50.0) },
            ..Default::default()
        }).unwrap();
        let j3 = tree.new_leaf(tf::Style {
            size: tf::Size { width: tf::Dimension::Length(50.0), height: tf::Dimension::Length(50.0) },
            ..Default::default()
        }).unwrap();

        let root_justify = tree.new_with_children(
            tf::Style {
                size: tf::Size {
                    width: tf::Dimension::Length(500.0),
                    height: tf::Dimension::Length(100.0),
                },
                display: tf::Display::Flex,
                flex_direction: tf::FlexDirection::Row,
                justify_content: Some(tf::JustifyContent::SpaceBetween),
                ..Default::default()
            },
            &[j1, j2, j3],
        ).unwrap();

        tree.compute_layout(root_justify, tf::Size {
            width: tf::AvailableSpace::Definite(500.0),
            height: tf::AvailableSpace::Definite(100.0),
        }).unwrap();

        let lj1 = tree.layout(j1).unwrap();
        let lj2 = tree.layout(j2).unwrap();
        let lj3 = tree.layout(j3).unwrap();
        assert_eq!(lj1.location.x, 0.0);
        assert_eq!(lj2.location.x, 225.0);
        assert_eq!(lj3.location.x, 450.0);

        // 3. Test align_items: Center & align_self override
        let a1 = tree.new_leaf(tf::Style {
            size: tf::Size { width: tf::Dimension::Length(50.0), height: tf::Dimension::Length(30.0) },
            ..Default::default()
        }).unwrap();
        let a2_override = tree.new_leaf(tf::Style {
            size: tf::Size { width: tf::Dimension::Length(50.0), height: tf::Dimension::Length(30.0) },
            align_self: Some(tf::AlignSelf::FlexEnd),
            ..Default::default()
        }).unwrap();

        let root_align_center = tree.new_with_children(
            tf::Style {
                size: tf::Size { width: tf::Dimension::Length(200.0), height: tf::Dimension::Length(100.0) },
                display: tf::Display::Flex,
                align_items: Some(tf::AlignItems::Center),
                ..Default::default()
            },
            &[a1, a2_override],
        ).unwrap();
        tree.compute_layout(root_align_center, tf::Size {
            width: tf::AvailableSpace::Definite(200.0),
            height: tf::AvailableSpace::Definite(100.0),
        }).unwrap();
        let la1 = tree.layout(a1).unwrap();
        let la2 = tree.layout(a2_override).unwrap();
        assert_eq!(la1.location.y, 35.0);
        assert_eq!(la2.location.y, 70.0);

        // 4. Test convert_style margins: default must be Length(0.0), not Auto
        let j2v_s = j2v_types::style::Style::default();
        let tf_conv = crate::convert_style(&j2v_s);
        assert_eq!(tf_conv.margin.left, tf::LengthPercentageAuto::Length(0.0));
        assert_eq!(tf_conv.margin.right, tf::LengthPercentageAuto::Length(0.0));
        assert_eq!(tf_conv.margin.top, tf::LengthPercentageAuto::Length(0.0));
        assert_eq!(tf_conv.margin.bottom, tf::LengthPercentageAuto::Length(0.0));

        // 5. Test margin directional behavior with FlexStart / FlexEnd
        let m_right_box = tree.new_leaf(tf::Style {
            size: tf::Size { width: tf::Dimension::Length(200.0), height: tf::Dimension::Length(100.0) },
            margin: tf::Rect {
                left: tf::LengthPercentageAuto::Length(0.0),
                right: tf::LengthPercentageAuto::Length(50.0),
                top: tf::LengthPercentageAuto::Length(0.0),
                bottom: tf::LengthPercentageAuto::Length(0.0),
            },
            ..Default::default()
        }).unwrap();
        let root_m_right = tree.new_with_children(
            tf::Style {
                size: tf::Size { width: tf::Dimension::Length(500.0), height: tf::Dimension::Length(200.0) },
                display: tf::Display::Flex,
                justify_content: Some(tf::JustifyContent::FlexEnd),
                ..Default::default()
            },
            &[m_right_box],
        ).unwrap();
        tree.compute_layout(root_m_right, tf::Size {
            width: tf::AvailableSpace::Definite(500.0),
            height: tf::AvailableSpace::Definite(200.0),
        }).unwrap();
        let l_mr = tree.layout(m_right_box).unwrap();
        assert_eq!(l_mr.location.x, 250.0);

        // 6. Test marginBottom with column FlexEnd
        let m_bottom_box = tree.new_leaf(tf::Style {
            size: tf::Size { width: tf::Dimension::Length(200.0), height: tf::Dimension::Length(60.0) },
            margin: tf::Rect {
                left: tf::LengthPercentageAuto::Length(0.0),
                right: tf::LengthPercentageAuto::Length(0.0),
                top: tf::LengthPercentageAuto::Length(0.0),
                bottom: tf::LengthPercentageAuto::Length(40.0),
            },
            ..Default::default()
        }).unwrap();
        let root_m_bottom = tree.new_with_children(
            tf::Style {
                size: tf::Size { width: tf::Dimension::Length(500.0), height: tf::Dimension::Length(200.0) },
                display: tf::Display::Flex,
                flex_direction: tf::FlexDirection::Column,
                justify_content: Some(tf::JustifyContent::FlexEnd),
                ..Default::default()
            },
            &[m_bottom_box],
        ).unwrap();
        tree.compute_layout(root_m_bottom, tf::Size {
            width: tf::AvailableSpace::Definite(500.0),
            height: tf::AvailableSpace::Definite(200.0),
        }).unwrap();
        let l_mb = tree.layout(m_bottom_box).unwrap();
        assert_eq!(l_mb.location.y, 100.0);
    }
}


