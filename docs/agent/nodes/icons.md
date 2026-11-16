# Icons (`icon`) — Cheatsheet

For single glyphs and logos, **prefer `<icon>` over hand-written `<svg>`**.
Search first, then paste. Never invent `path` data.

## Workflow

1. `search_icons({query:'terminal'})` → pick `set`/`name`/`variant`.
2. `get_icon({set, name})` → confirm SVG + copy the `node` snippet.
3. `preview_icons({query})` when choosing between candidates — look at the PNG.

## Minimal

```json
{ "tag": "icon", "attrs": { "set": "lucide", "name": "terminal" } }
{ "tag": "icon", "attrs": { "set": "lucide", "name": "terminal", "size": 32, "color": "${accent}" } }
{ "tag": "icon", "attrs": { "set": "simple", "name": "github", "color": "brand", "size": 28 } }
{ "tag": "icon", "attrs": { "set": "material", "name": "play-arrow", "variant": "rounded", "size": 40 } }
```

## Sets

| `set` | Variants | Style | Notes |
|---|---|---|---|
| `lucide` (default) | `outline` | stroke | General UI glyphs. |
| `tabler` | `outline`, `filled` | both | `outline` default. |
| `simple` | `brand` | fill | Logos. Default color is CSS `color`; use `"brand"` for official hex. |
| `material` | `outlined`, `rounded`, `sharp` | fill | Names are `snake_case` (`play_arrow`). |

Aliases: `md` → `material`, `si`/`brands` → `simple`, `tabler-icons` → `tabler`.
`name` accepts `set:name`, `_`/space/`camelCase` (`ArrowLeft` → `arrow-left`).

## Attrs

| attr | default | notes |
|---|---|---|
| `set` | `lucide` | |
| `name` | **required** | |
| `variant` | set default | |
| `size` | `24` | square; `style.width`/`height` win |
| `color` | CSS `color` → `#FFFFFF` | `${vars}` work; `"brand"` = official hex (simple) |
| `strokeWidth` | `2` | stroke sets only; ignored for fill |
| `draw` / `step` / `progress` | — | same SVG reveal params as `<svg>` |

`id`, timing, `animationIn/Out`, `animations`, `onFrame`, `={{ }}` all work.
`content` is ignored (warning); `children` is an error.

## Recipes

**Icon + label row:**
```json
{ "tag": "flex", "style": { "flexDirection": "row", "alignItems": "center", "gap": "12px" }, "children": [
  { "tag": "icon", "attrs": { "set": "lucide", "name": "zap", "size": 28, "color": "${accent}" } },
  { "tag": "p", "content": "Instant renders" }
]}
```

**Draw-in entrance:**
```json
{ "tag": "icon", "attrs": { "set": "lucide", "name": "rocket", "size": 64, "color": "${accent}", "draw": 0 } }
```
Animate `draw` 0→1 via `animations` or `onFrame` (`#{attrs:#{draw: progress}}`).

**Leaderboard bullets:** `<icon set="lucide" name="trophy">` / `medal` / `star` at 20–24px in table cells — icons measure natively in `<table>`.

**Logo wall:** `<icon set="simple" name="github" color="brand">` per logo (brand hexes are dark — put them on light chips).

**Material variants:** `outlined` (default) → `rounded` → `sharp`; all three ship.

## Do / Don't

- DO run `search_icons` before guessing a name.
- DO use `${accent}` for `color` — it follows the palette.
- DO use `color: "brand"` only for Simple Icons logos.
- DON'T paste raw `<svg>` path data for glyphs.
- DON'T use literal `#hex` when the color should follow the theme.
- DON'T animate `color` per-frame on large grids (each color re-parses; use discrete steps).

## Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Blank icon | Unknown `name` — validator errors with 3 suggestions; run `search_icons`. |
| Set conflict error | `attrs.set` disagrees with `set:` prefix in `name` — pick one. |
| `strokeWidth` warning | Set is fill-only (`simple`/`material`/`filled`) — remove it. |
| Dark logo invisible | Simple defaulted to CSS color; use `color: "brand"` on light chips. |
| Non-square box | Only one of `style.width`/`height` set — set both or neither. |
