use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub description: String,
    pub forward_patch: json_patch::Patch,
    pub inverse_patch: json_patch::Patch,
}

#[derive(Debug, Clone)]
pub struct UndoRedoHistory {
    pub undo_stack: Vec<HistoryItem>,
    pub redo_stack: Vec<HistoryItem>,
    pub max_history: usize,
}

impl Default for UndoRedoHistory {
    fn default() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: 100,
        }
    }
}

impl UndoRedoHistory {
    pub fn new(max_history: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: max_history.max(1),
        }
    }

    pub fn push(&mut self, item: HistoryItem) {
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(item);
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_description(&self) -> Option<&str> {
        self.undo_stack.last().map(|i| i.description.as_str())
    }

    pub fn redo_description(&self) -> Option<&str> {
        self.redo_stack.last().map(|i| i.description.as_str())
    }
}

/// Recursively searches for the JSON pointer of a node by matching `id` or calculated key.
pub fn find_node_json_pointer(project_val: &Value, target_id: &str) -> Option<String> {
    if let Some(scenes) = project_val.get("scenes").and_then(|v| v.as_array()) {
        for (s_idx, scene) in scenes.iter().enumerate() {
            // Check if target is the scene itself
            if let Some(id) = scene.get("id").and_then(|v| v.as_str()) {
                if id == target_id {
                    return Some(format!("/scenes/{}", s_idx));
                }
            }
            if let Some(nodes) = scene.get("nodes").and_then(|v| v.as_array()) {
                let base_path = format!("/scenes/{}/nodes", s_idx);
                if let Some(path) = search_node_in_array(nodes, target_id, &base_path) {
                    return Some(path);
                }
            }
        }
    }
    None
}

fn search_node_in_array(nodes: &[Value], target_id: &str, current_path: &str) -> Option<String> {
    for (n_idx, node) in nodes.iter().enumerate() {
        let node_path = format!("{}/{}", current_path, n_idx);
        if let Some(id) = node.get("id").and_then(|v| v.as_str()) {
            if id == target_id {
                return Some(node_path);
            }
        }
        if let Some(tag) = node.get("tag").or_else(|| node.get("type")).and_then(|v| v.as_str()) {
            let fallback_key = format!("{}_{}", tag, n_idx);
            if fallback_key == target_id {
                return Some(node_path.clone());
            }
        }
        if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
            let child_path = format!("{}/children", node_path);
            if let Some(found) = search_node_in_array(children, target_id, &child_path) {
                return Some(found);
            }
        }
    }
    None
}

/// Pre-processes an RFC 6902 patch to ensure parent objects exist.
/// E.g. if patching `/scenes/0/nodes/1/style/width` and `/scenes/0/nodes/1/style` does not exist,
/// we prepend an `add` operation for `{}` at `/scenes/0/nodes/1/style`.
pub fn ensure_parent_paths_exist(
    doc: &mut Value,
    patch: &json_patch::Patch,
) -> json_patch::Patch {
    let mut extra_ops = Vec::new();
    let mut effective_ops = Vec::new();

    for op in patch.0.iter() {
        let (path, is_replace) = match op {
            json_patch::PatchOperation::Add(add) => (add.path.as_str(), false),
            json_patch::PatchOperation::Replace(rep) => (rep.path.as_str(), true),
            json_patch::PatchOperation::Remove(rem) => {
                if doc.pointer(rem.path.as_str()).is_none() {
                    continue; // Path already does not exist; safely no-op
                }
                effective_ops.push(op.clone());
                continue;
            }
            _ => {
                effective_ops.push(op.clone());
                continue;
            }
        };

        // If path targets ".../style/<prop>", check if ".../style" exists
        if let Some(pos) = path.find("/style/") {
            let style_path = &path[..pos + 6]; // includes "/style"
            if doc.pointer(style_path).is_none() {
                if let Ok(add_op) = serde_json::from_value::<json_patch::PatchOperation>(
                    serde_json::json!({
                        "op": "add",
                        "path": style_path,
                        "value": {}
                    }),
                ) {
                    if !extra_ops.contains(&add_op) {
                        extra_ops.push(add_op);
                    }
                }
            }
        }

        // If path targets ".../attrs/<prop>", check if ".../attrs" exists
        if let Some(pos) = path.find("/attrs/") {
            let attrs_path = &path[..pos + 6]; // includes "/attrs"
            if doc.pointer(attrs_path).is_none() {
                if let Ok(add_op) = serde_json::from_value::<json_patch::PatchOperation>(
                    serde_json::json!({
                        "op": "add",
                        "path": attrs_path,
                        "value": {}
                    }),
                ) {
                    if !extra_ops.contains(&add_op) {
                        extra_ops.push(add_op);
                    }
                }
            }
        }

        // If it's a replace on a field that does not exist yet on the object, convert to add
        if is_replace && doc.pointer(path).is_none() {
            if let json_patch::PatchOperation::Replace(rep) = op {
                let add_op = json_patch::PatchOperation::Add(json_patch::AddOperation {
                    path: rep.path.clone(),
                    value: rep.value.clone(),
                });
                effective_ops.push(add_op);
                continue;
            }
        }

        effective_ops.push(op.clone());
    }

    let mut all_ops = extra_ops;
    all_ops.extend(effective_ops);
    json_patch::Patch(all_ops)
}
