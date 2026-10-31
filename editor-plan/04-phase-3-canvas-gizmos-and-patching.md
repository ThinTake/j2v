# Phase 3: Interactive Canvas Gizmos, Spatial Manipulation, and RFC 6902 Patching

Phase 3 transforms J2V from an inspector into an **interactive visual creation tool**. Users can click on elements directly in the canvas viewport, resize them using interactive bounding box handles, reposition them with magnetic alignment guides, and undo/redo every action with atomic reliability.

---

## 1. Objectives & Scope

1. **Canvas Hit-Testing**: Clicking anywhere on the canvas identifies and selects the frontmost visual node in the paint order.
2. **Interactive Transform Gizmo**:
   - 8 resize handles (4 corners + 4 midpoints).
   - Rotation handle extending from the top edge with shift-to-snap ($0^\circ, 45^\circ, 90^\circ$).
   - Direct translation dragging.
3. **Smart Alignment Guides & Snapping**:
   - Dynamic magnetic guidelines when alignment occurs with canvas centers, safe zones, or sibling node edges/centers.
4. **Declarative CSS Translation**:
   - Converting pixel drag deltas into clean CSS layout properties (`width`, `height`, `margin`, `padding`, `transform: translate(...) rotate(...)`).
5. **RFC 6902 Patch Pipeline & Undo/Redo**:
   - Every gesture commits an RFC 6902 JSON patch.
   - Inverse patches generated automatically for instantaneous `Ctrl+Z` / `Ctrl+Y`.

---

## 2. User Interface Wireframe

```
                      (Rotation Handle)
                            ◯
                            │
               NW ┌─────────N─────────┐ NE
                  │                   │
                  │   Selected Box    │
                  W   "hero-card"     E   ◀── (Interactive Resize Handles)
                  │   540 × 320 px    │
               SW └─────────S─────────┘ SE
                            ▲
                            │
             (Cyan Magnetic Center Guide Line)
```

---

## 3. Spatial Hit-Testing & Coordinate Math

### 3.1 Screen-to-Canvas Transformation
The Flutter viewport supports arbitrary zoom and pan. Clicks must be mapped back to project coordinates:

```dart
Offset screenToCanvas(Offset screenPoint, Offset viewportOffset, double zoomScale) {
  return Offset(
    (screenPoint.dx - viewportOffset.dx) / zoomScale,
    (screenPoint.dy - viewportOffset.dy) / zoomScale,
  );
}
```

### 3.2 Hit-Testing in Rust (`j2v-editor-core`)
```rust
impl EditorSession {
    /// Hit-tests point (cx, cy) against active scene nodes in reverse paint order.
    pub fn hit_test(&self, point: (f32, f32)) -> Option<String> {
        let bounds = self.get_visible_node_bounds(self.current_time);
        
        // Reverse iterate to find frontmost node
        for node in bounds.iter().rev() {
            let rect = kurbo::Rect::new(
                node.x as f64,
                node.y as f64,
                (node.x + node.width) as f64,
                (node.y + node.height) as f64,
            );
            if rect.contains(kurbo::Point::new(point.0 as f64, point.1 as f64)) {
                return Some(node.node_id.clone());
            }
        }
        None
    }
}
```

---

## 4. Transform Gizmo & Drag State Machine

The gizmo handles 4 interactive interaction states:

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> HoverHandle: Mouse over Handle
    Idle --> DragTranslate: Mouse down inside Box
    HoverHandle --> DragResize: Mouse down on Handle (N/S/E/W/Corners)
    HoverHandle --> DragRotate: Mouse down on Rotation Pivot
    DragTranslate --> CommitPatch: Mouse Release
    DragResize --> CommitPatch: Mouse Release
    DragRotate --> CommitPatch: Mouse Release
    CommitPatch --> Idle: Push Undo Step & Repaint
```

### Gizmo Handles Definition:
- **Corner Handles (`NW`, `NE`, `SE`, `SW`)**: Proportional or freeform 2D resizing.
- **Edge Handles (`N`, `S`, `E`, `W`)**: 1D width or height adjustments.
- **Rotation Pivot**: Modifies `transform: rotate(...) deg`.

---

## 5. CSS Translation & RFC 6902 Patch Generation

When a user drags a gizmo handle, the change must be translated into declarative J2V CSS rules:

### 5.1 Width & Height Updates:
```rust
pub fn compute_resize_patch(
    node_path: &str,
    new_width: f32,
    new_height: f32,
) -> json_patch::Patch {
    serde_json::from_value(serde_json::json!([
        { "op": "replace", "path": format!("{}/style/width", node_path), "value": format!("{:.1}px", new_width) },
        { "op": "replace", "path": format!("{}/style/height", node_path), "value": format!("{:.1}px", new_height) },
    ])).unwrap()
}
```

### 5.2 Translation & Margin Updates:
- If node is positioned with Flexbox: compute delta and adjust `style.margin-left` / `style.margin-top` or apply `style.transform: translate(dx, dy)`.
- If node is absolute/positioned: update `style.left` / `style.top`.

---

## 6. Smart Magnetic Alignment Snapping

To ensure professional visual alignment without manual pixel-pushing, the gizmo engine snaps within an **8px tolerance threshold**:

1. **Canvas Centers**:
   - Vertical center: $X = \text{Width} / 2$
   - Horizontal center: $Y = \text{Height} / 2$
2. **Safe Area Margins**:
   - Action-Safe (90% boundary: $0.05 \times W, 0.05 \times H$)
   - Title-Safe (80% boundary: $0.10 \times W, 0.10 \times H$)
   - 9:16 Social Reel overlay safe guide (top/bottom UI clearance zones)
3. **Sibling Alignment**:
   - Aligning left, center, or right edges with adjacent nodes in the scene.

When snapping activates, Flutter renders a vibrant cyan or magenta alignment rule line across the canvas and applies haptic snap feedback.

---

## 7. Atomic Undo / Redo Pipeline

```rust
pub struct UndoRedoHistory {
    undo_stack: Vec<HistoryItem>,
    redo_stack: Vec<HistoryItem>,
    max_history: usize, // default: 100
}

pub struct HistoryItem {
    pub description: String, // e.g. "Resize hero-card"
    pub forward_patch: json_patch::Patch,
    pub inverse_patch: json_patch::Patch,
}

impl EditorSession {
    pub fn apply_patch(&mut self, patch: json_patch::Patch, description: &str) -> Result<(), EditorError> {
        let inverse = self.generate_inverse_patch(&patch)?;
        
        // Mutate AST directly via json-patch
        json_patch::patch(&mut self.project_value, &patch)?;
        
        // Push to undo stack
        self.history.undo_stack.push(HistoryItem {
            description: description.to_string(),
            forward_patch: patch,
            inverse_patch: inverse,
        });
        self.history.redo_stack.clear();

        // Invalidate memoized layout for the active scene
        self.layout_cache.clear_scene(&self.active_scene_id);
        Ok(())
    }

    pub fn undo(&mut self) -> Result<(), EditorError> {
        if let Some(item) = self.history.undo_stack.pop() {
            json_patch::patch(&mut self.project_value, &item.inverse_patch)?;
            self.history.redo_stack.push(item);
            self.layout_cache.clear_scene(&self.active_scene_id);
        }
        Ok(())
    }
}
```

---

## 8. Verification & Acceptance Criteria

1. **Gizmo Precision**:
   - Dragging a corner handle updates dimensions cleanly without drifting or jitter.
2. **Patch Validation**:
   - All emitted patches pass `j2v-types` validation with zero schema violations.
3. **Undo/Redo Integrity**:
   - Performing 20 consecutive resize/move operations, undoing all 20, and redoing all 20 yields the exact initial and final ASTs bit-for-bit.
