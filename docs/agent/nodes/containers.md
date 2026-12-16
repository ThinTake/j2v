# Containers & Layout

Tags: `div`, `flex`, `row`, `grid`, `hr`, `ul`, `ol`, `li`, `menu`.

Semantic HTML containers (UA defaults only when unset; author styles win): sectioning landmarks `body`, `header`, `footer`, `main`, `section`, `article`, `aside`, `nav`, `hgroup`, `search` (block boxes, style like `div`); block text `blockquote`/`figure` (UA 40px inline margins), `figcaption`, `dl`/`dt`/`dd` (`dd` UA 40px start margin); `label` (inline), `form` (block).

Lists synthesize markers (`ul`/`menu` disc, `ol` decimal): `ol` attrs `start`, `reversed` (child-count seed), `type` (`1|a|A|i|I`); `li` attr `value` sets its number. Bare `hr` paints the UA 1px rule in `style.color` (100% × 1px, 8px block margins).

Static UI mockups (video demos, no interaction): `button` (UA chrome; `attrs.disabled` dims), `fieldset`+`legend` (legend straddles the top-border cutout), `meter` (`value`/`min`/`max`/`low`/`high`/`optimum` attrs → green/amber/red bands; `value` animatable), `details`/`summary` (`attrs.open` reveals children, closed shows summary + ▸), `dialog` (closed = hidden; `attrs.open` = white modal box), `input` (`attrs.type` text/password-masked/checkbox/radio/range/color/button/submit/reset/hidden; `value`/`placeholder`/`checked`), `textarea` (`content`/`value`/`placeholder`, `rows`/`cols`), `select` (shows `selected` option, searched inside `optgroup`, + chevron; `option`/`optgroup` are data-only children), `output` (inline; `content` else `attrs.value`).

> **Full-viewport scene blueprints (Blueprints 1–6)** live in `get_doc agent/blueprints` (`j2v docs show agent/blueprints`). Before hand-building device frames or bento grids, check bundled templates (`list_templates` / `get_doc agent/templates`).

## Minimal Examples

```json
{"tag": "div", "id": "stage", "style": {"width": "100%", "height": "100%", "boxSizing": "border-box", "padding": "72px 112px", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"}}
{"tag": "grid", "id": "kpi-grid", "style": {"display": "grid", "gridTemplateColumns": "repeat(3, 1fr)", "gap": "28px", "width": "100%"}}
{"tag": "row", "style": {"alignItems": "center", "gap": "16px"}, "children": [{"tag": "icon", "attrs": {"name": "lucide:check", "size": 24}}, {"tag": "span", "content": "Zero browser overhead"}]}
{"tag": "hr", "style": {"width": "100%", "height": "2px", "backgroundColor": "${border}"}}
```

## Layout Rules & Gotchas

- **Never mix `content` + `children`** on the same node.
- **`boxSizing: "border-box"` is mandatory** whenever combining `width: "100%"` or `height: "100%"` with `padding` or `border` (otherwise the box overflows the 1920×1080 or 1080×1920 canvas).
- **Avoid flex reflow jumps on `@word:` mounts**: for multi-beat scenes where cards mount incrementally, use a `position: "relative"` root container with `position: "absolute"` child slots (`get_doc agent/blueprints` Blueprint 5) instead of `justifyContent: "spaceBetween"` flex columns.
- **Boundary containment**: `validate` / `frame` / `strip` warn if any node bleeds outside `[0, 0, width, height]`. Wrap clipped media in `"overflow": "hidden"` or opt in to intentional decorative bleeds with `"allowOverflow": true`.
- **Flex shorthand**: `flex` containers default to `flexDirection: "row"`; `div` defaults to block/column flow. Set `flexShrink: 0` and `whiteSpace: "nowrap"` on pills/badges inside rows so they never wrap onto 2 lines.
- **No `<compare>` for text**: use a `flexDirection: "row"` pair of cards (`get_doc agent/blueprints` Blueprint 6) or `<table>` for feature comparisons; reserve `<compare>` strictly for images/screenshots.
