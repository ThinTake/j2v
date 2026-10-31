# Phase 2: Scene & Layer Outliner, Read-Only Timeline, and Property Inspector

Phase 2 elevates the application from a video player into a comprehensive inspection workbench. Users can explore project structure, layer hierarchies, computed CSS box models, audio waveforms, and spatial layouts.

---

## 1. Objectives & Scope

1. **Multi-Panel Docking Shell**: Professional split-pane layout using `multi_split_view` with collapsible sidebars and bottom drawer.
2. **Scene & Layer Outliner (Left Drawer)**: Tree view displaying project scenes, nested container nodes, tags, IDs, visibility toggles, and lock states.
3. **Canvas Selection & Hover Outlines**: Visual overlays over the video viewport drawing exact bounding boxes around active nodes using `SceneLayoutCache::abs_node_bounds`.
4. **Property & Style Inspector (Right Drawer)**: Real-time inspection of computed CSS styles, flexbox properties, box model dimensions, typography, and node attributes.
5. **Read-Only Multi-Track Timeline (Bottom Drawer)**: Zoomable time ruler, scene segments, visual layer bars, audio waveforms, and speech narration word markers.

---

## 2. User Interface Wireframe

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│ [Open Project] [Save] | [Fit ▼] [100%] [Safe Zones: 16:9]   | [Layout: Default] │
├───────────────┬──────────────────────────────────────────────┬───────────────────┤
│ OUTLINER      │ VIEWPORT CANVAS                              │ INSPECTOR         │
│ 🔍 Filter...   │                                              │ 📦 Box: "hero-txt"│
│               │             ┌──────────────────────────┐     │ Tag: <text>       │
│ ▼ Scene 1     │             │ ┌──────────────────────┐ │     │ ───────────────── │
│   ├─ 🎵 Audio │             │ │ Welcome to J2V!      │ │     │ COMPUTED BOX      │
│   ├─ 📦 Card  │             │ └──────────────────────┘ │     │ [Margin: 20px   ] │
│   │  ├─ 🔤 Title│           │   (540 × 82 at 120, 80)  │     │ [Padding: 16px  ] │
│   │  └─ 📊 Chart│           └──────────────────────────┘     │ [Size: 540 × 82 ] │
│   └─ 💬 Speech│                                              │ ───────────────── │
│ ▼ Scene 2     │                                              │ TYPOGRAPHY        │
│   └─ ...      │                                              │ Font: Google Sans │
│               │                                              │ Size: 48px (700)  │
│               │                                              │ Color: #FFFFFF    │
├───────────────┴──────────────────────────────────────────────┴───────────────────┤
│ TIMELINE: 00:01.45 (Frame 45 / 300) [Zoom: 10s ▼]                                │
│ 0s        1s         2s         3s         4s         5s         6s         7s   │
│ ┼──────────┼──────────┼──────────┼──────────┼──────────┼──────────┼──────────┼   │
│ [Scene 1: Intro (0.0s - 4.5s)                     ] [Scene 2: Features (4.5s - )]│
│ ░░ 🎵 Narration Audio Waveform ░░░░░░░░░░░░░░░░░░░░                              │
│    [Welcome] [to] [J2V] [declarative] [video]                                    │
│ [Card Container                                   ]                              │
│    [Title: Welcome to J2V]                                                       │
│    [Chart: Performance Metrics                    ]                              │
└──────────────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Rust Backend APIs (`j2v-editor-core`)

### 3.1 Spatial Hit-Testing & Bounding Box Queries
`j2v-render` computes layout bounding boxes in `SceneLayoutCache`. We expose these directly to Flutter:

```rust
#[derive(Debug, Clone, serde::Serialize)]
pub struct NodeBoundsInfo {
    pub node_id: String,
    pub tag: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub is_container: bool,
    pub depth: usize,
}

impl EditorSession {
    /// Returns absolute layout bounds for all visible nodes at `time`.
    pub fn get_visible_node_bounds(&self, time: f64) -> Vec<NodeBoundsInfo> {
        let frame_state = self.resolved.get_frame_state(time);
        let mut result = Vec::new();

        if let Some(scene_idx) = frame_state.primary_scene {
            let scene = &self.resolved.scenes[scene_idx];
            let local_time = time - scene.start_time;
            let layout = self.layout_cache.get_or_compute(
                &scene.id,
                &scene.nodes.iter().collect::<Vec<_>>(),
                self.resolved.width as f32,
                self.resolved.height as f32,
                &self.font_registry,
            );

            for (node_id, rect) in &layout.abs_node_bounds {
                result.push(NodeBoundsInfo {
                    node_id: node_id.clone(),
                    tag: self.lookup_node_tag(node_id),
                    x: rect.x0 as f32,
                    y: rect.y0 as f32,
                    width: rect.width() as f32,
                    height: rect.height() as f32,
                    is_container: self.is_container_node(node_id),
                    depth: self.lookup_node_depth(node_id),
                });
            }
        }
        result
    }
}
```

### 3.2 Computed Style Inspection
```rust
#[derive(Debug, Clone, serde::Serialize)]
pub struct ComputedNodeDetails {
    pub node_id: String,
    pub tag: String,
    pub active_interval: (f64, f64),
    pub style: j2v_types::Style,
    pub attrs: HashMap<String, serde_json::Value>,
    pub computed_width: f32,
    pub computed_height: f32,
    pub margin: (f32, f32, f32, f32), // top, right, bottom, left
    pub padding: (f32, f32, f32, f32),
}
```

---

## 4. Flutter Front-End Implementation

### 4.1 Canvas Overlay Painter (`SelectionOverlayPainter`)
Flutter paints vector selection outlines and dimension badges directly on top of the native video texture:

```dart
class SelectionOverlayPainter extends CustomPainter {
  final NodeBoundsInfo? selectedBounds;
  final NodeBoundsInfo? hoveredBounds;
  final double scale;
  final Offset offset;

  SelectionOverlayPainter({
    this.selectedBounds,
    this.hoveredBounds,
    required this.scale,
    required this.offset,
  });

  @override
  void paint(Canvas canvas, Size size) {
    // 1. Paint hovered outline (dashed cyan)
    if (hoveredBounds != null) {
      final rect = _toScreenRect(hoveredBounds!);
      canvas.drawRect(
        rect,
        Paint()
          ..color = const Color(0xFF00E5FF)
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.5,
      );
    }

    // 2. Paint selected outline (solid blue) with dimension badge
    if (selectedBounds != null) {
      final rect = _toScreenRect(selectedBounds!);
      canvas.drawRect(
        rect,
        Paint()
          ..color = const Color(0xFF2979FF)
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.0,
      );
      _drawDimensionBadge(canvas, rect, selectedBounds!);
    }
  }

  Rect _toScreenRect(NodeBoundsInfo bounds) {
    return Rect.fromLTWH(
      offset.dx + bounds.x * scale,
      offset.dy + bounds.y * scale,
      bounds.width * scale,
      bounds.height * scale,
    );
  }
}
```

### 4.2 Waveform Extraction & Display
1. `j2v-audio` caches synthesized or imported audio as 48kHz WAV PCM files.
2. The Rust backend extracts downsampled RMS envelope peaks (`Vec<f32>` with 100 samples per second).
3. The Flutter timeline track draws these peaks via a fast path painter, showing exact audio amplitude aligned to the time ruler.

---

## 5. Verification & Acceptance Criteria

1. **Hierarchy Accuracy**:
   - Outliner accurately displays all scenes, nodes, and nested containers in correct tree order.
2. **Bounding Box Precision**:
   - Selecting any node highlights the exact text or shape boundary on the canvas.
3. **Real-Time Property Sync**:
   - Moving the playhead dynamically updates the computed styles and active state in the inspector.
