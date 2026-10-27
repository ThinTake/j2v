# Containers

Tags: `div, flex, row, grid, hr, ul/ol/li`. Never mix `content` + `children`. For repeated cards, prefer a shared `styles` class over copying style blocks.

```json
{"tag": "div", "style": {"display": "flex", "flexDirection": "column", "gap": "20px", "padding": "32px"},
 "children": [{"tag": "h2", "content": "Title"}, {"tag": "p", "content": "Body"}]}
{"tag": "grid", "style": {"display": "grid", "gridTemplateColumns": "repeat(3, 1fr)", "gap": "20px"},
 "children": [{"tag": "div", "children": [{"tag": "p", "content": "A"}]}]}
{"tag": "hr", "style": {"width": "100%", "borderTop": "1px solid #334155"}}
{"tag": "ul", "children": [{"tag": "li", "content": "First item"}]}
```

Use `div` flex columns for HUDs/overlays, `grid` for 2-up comparisons. `hr` for editorial dividers.
