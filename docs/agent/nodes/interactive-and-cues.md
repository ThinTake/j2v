# Interactive & Cues (`camera`, `cursor`, `callout`, `compare`, `presenter`)

```json
{"tag": "camera", "attrs": {"zoom": 1.08, "panX": "-20px"}, "children": [{"tag": "div", "id": "app-stage"}]}
{
  "tag": "cursor",
  "attrs": {
    "size": 36,
    "waypoints": [
      { "time": "0s", "target": "#deploy-btn", "anchor": "center" },
      { "time": "1.5s", "action": "click", "clickDuration": "0.4s" }
    ]
  }
}
{
  "tag": "callout",
  "attrs": {
    "target": "#inflection-card",
    "anchor": "top-right",
    "offset": [24, -16],
    "title": "Sub-Pixel Geometry",
    "text": "0.48ms p99 inflection point",
    "color": "#990F3D",
    "fontSize": 20
  }
}
{
  "tag": "compare",
  "style": {"width": "100%", "height": "540px", "borderRadius": "16px", "overflow": "hidden"},
  "attrs": {"position": 0.2, "direction": "horizontal", "beforeLabel": "RAW FOOTAGE", "afterLabel": "COLOR GRADED", "dividerColor": "#FF4F00", "dividerWidth": 4},
  "animations": [
    {
      "triggerBy": "voice@word:graded",
      "duration": "1.2s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {"attrs.position": {"from": 0.15, "to": 0.85}}
    }
  ],
  "children": [
    {"tag": "img", "attrs": {"src": "assets/shot-raw.jpg"}, "style": {"width": "100%", "height": "100%", "objectFit": "cover"}},
    {"tag": "img", "attrs": {"src": "assets/shot-graded.jpg"}, "style": {"width": "100%", "height": "100%", "objectFit": "cover"}}
  ]
}
{
  "tag": "presenter",
  "start": "0s",
  "duration": "until:vo@end + 0.5s",
  "attrs": {
    "tool": "pencil", "color": "#F97316", "size": 36, "humanize": 0.6, "seed": 42,
    "actions": [
      { "at": "vo@word:latency", "do": "point", "target": "#kpi-latency" },
      { "at": "vo@word:spikes", "do": "circle", "target": "#kpi-latency", "padding": 8 },
      { "at": "vo@word:handler", "do": "trace", "target": "#api-code:line(4)", "ink": "underline" },
      { "at": "vo@word:chart", "do": "connect", "from": "#kpi-latency", "to": "#p99-chart" },
      { "at": "vo@word:thanks", "do": "rest" }
    ]
  }
}
```

## Critical Rules & Engine Gotchas

1. **`callout` TARGETING & RESPONSIVE ANCHORING**:
   - Prefer element targeting: `"target": "#card_id"` (or `"target": "card_id"`), `"anchor": "top-right"` (or `"top-left"`, `"bottom"`, `"center"`), and `"offset": [dx, dy]`. The engine resolves the target node's computed layout rect from Taffy/Skia automatically, eliminating fragile manual pixel coordinates!
   - When using explicit coordinates, percentages (e.g. `"x": "75%"`, `"y": "40%"`) and scene pixels are both supported.
   - When `labelX` and `labelY` are omitted, the bubble is placed at `(x, y - 110)` (or flips below if `y < 170`). Verify with `j2v frame` that the bubble does not touch any title or card border!
2. **`compare` STRICTLY FOR VISUAL MEDIA (`img` / `svg` / Canvas) + SEAM RULE**:
   - `compare` takes **exactly 2 children** (`[before, after]`). Both children must set `"width": "100%", "height": "100%", "boxSizing": "border-box"` with full-bleed `img`, `svg`, or visual canvas artwork.
   - **Do NOT put text cards, bullet lists, or feature comparisons inside `compare`.** The wipe divider physically slices through words, clipping text in half and making content unreadable. For feature or competitor comparisons, use side-by-side comparative cards (flex row) or a `<table>` (see `agent/blueprints` Blueprint 6).
   - The engine holds an 8px `gutter` channel each side of the divider (override via `attrs.gutter`, `0` = hard edge) so visual graphics are not cut mid-stroke at rest frames.
3. **`cursor` ELEMENT TARGETING & WAYPOINTS**:
   - Static cursors can bind directly to element IDs, but clicks must be waypoints: `attrs: { "waypoints": [{ "time": "0s", "target": "#button-id", "anchor": "center" }, { "time": "1.5s", "action": "click", "clickDuration": "0.4s" }] }`.
   - In dynamic waypoints, use `target: "#button-id"` or `target: { "id": "button-id", "anchor": "center" }` with `"hold": "0.6s"` before `"action": "click"`. Percentage coordinates (`"x": "60%"`) are also supported.
4. **PURPOSEFUL `camera` TRAVEL**:
   - Use `camera` for slow Ken Burns push-ins on `img` photos (`zoom: 1.0 → 1.08`) or word-synced focus shifts between stage regions.
5. **`presenter` 2–4 GESTURES PER SCENE (NO GESTURE SOUP)**:
   - Keep **2–4 gestures per scene** (`point` → 1 ink verb → `connect` → `rest`). Never stack 6+ circles/boxes — one idea, one gesture, synced to `vo@word:`.
   - Per-action `"tool"` swaps the pen at that action's `at` (quick scale-pop); travel keeps the old pen. Pair `"ink": "highlight"` with `"tool": "highlighter"`, `"tool": "none"` for ghost ink.
   - **Leave gaps so ink finishes**: space anchors **~4–5 words apart** (draw 0.65–1.0s + ~0.3s travel at ~2.5 wps). Cramped anchors clamp the travel window and the pointer jumps. `point` holds free; put `rest` on the last word with `"duration": "until:vo@end + 0.5s"` tail.
   - Target sub-elements directly: `"#api-code:line(4)"`, `"#api-code:lines(4..6)"`, `"#copy:text(\"0.48ms\")"`, `"#tbl:cell(2,1)"`, `"#diagram:#db_node"`, `"#arch:api"`, `"#arch:api->db"`. Both `"#id:line(4)"` and `"id:line(4)"` work; lines/rows/cells are 1-based.
   - Verify placement in one frame: `j2v frame project.json -t "scene@60%" --inspect-overlay -o .j2v/presenter-inspect.png` shows each action as a dashed `#F97316` rect + `"N: verb"` badge.
6. **FULL VERB TOUR EXAMPLE**:
   - `examples/presenter-explainer-demo.json` demos all 10 verbs (`point`, `tap`, `trace`, `circle`, `box`, `underline`, `bracket`, `cross`, `connect`, `rest`), `laser` / ghost (`tool: none`) / `highlighter` tools, per-action `tool` switches with auto-hiding chips, per-action `color` / `keepInk` / `fadeAfter`, and every `#id:subtarget` form (`:line`, `:lines`, `:text`, `:row`, `:cell`, `:#svg_id`) across 3 scenes. Copy its patterns for new work.
