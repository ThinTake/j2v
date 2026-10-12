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
}


