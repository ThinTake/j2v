# Math & 3D

**Mandatory rule for `<math>`:** Use `{"tag": "math", ...}` for **every** equation, exponent, fraction, inequality, recurrence, summation, integral, or asymptotic expression (e.g., `(\log n)^{\log n} < \frac{n}{\log n}`, `O(n \log n)`, `T(n) = 2T(n/2) + n`). **Never** render mathematical formulas inside `h1`–`h6`, `p`, or `span` — `j2v validate` flags plain-text math in typography nodes.

## Minimal Examples

```json
{"tag": "math", "id": "eq", "content": "(\\log n)^{\\log n} < \\frac{n}{\\log n}", "style": {"color": "#FAF6EE", "fontSize": 46, "width": "720px", "height": "160px"}}
{"tag": "math", "id": "deriv", "attrs": {"mathStates": ["E = mc^2", "E^2 = (pc)^2 + (mc^2)^2"], "mathState": 0, "mathTransition": "morph"}, "animations": [{"triggerBy": "vo@word:momentum", "duration": "0.9s", "properties": {"mathState": {"from": 0, "to": 1}}}], "style": {"color": "#F59E0B", "fontSize": 40, "width": "820px", "height": "180px"}}
{"tag": "3d", "id": "cube", "attrs": {"primitive": "cube", "color": "#38bdf8", "rotation": [0, "time * 60", 0]}, "style": {"width": "600px", "height": "400px"}}
{"tag": "3d", "id": "model", "attrs": {"src": "assets/robot.glb", "camera": {"position": [0, 2, 5], "lookAt": [0, 1, 0], "fov": 45}}, "style": {"width": "640px", "height": "480px"}}
```

## Key Attributes & Gotchas

- **`math`** (legacy alias `typst`):
  - Put LaTeX in `content` (or `attrs.formula` / `attrs.math` / `attrs.code`). Escape backslashes in JSON (`\\frac`, `\\log`, `\\pi`, `\\sum`, `\\le`, `\\Theta`, `\\Omega`).
  - **Morphing equations**: supply ordered `attrs.mathStates: [...]`, animate fractional `attrs.mathState` (`0 → 1 → 2`) in `animations[]`, and set `attrs.mathTransition`: `"morph"` | `"crossfade"` | `"slide"` | `"none"`.
  - Always give `math` explicit `width` and `height` (and `style.objectFit`: `contain|cover|fill|none`) so tall fractions/exponents/integrals never clip.
  - Pair geometry (`svg` plot, `chart`, or `3d`) with `math` — avoid bare equations on empty backgrounds.
- **`3d`**:
  - Source: `attrs.primitive` (`cube|sphere|cylinder|cone`), `attrs.src` (`.glb`/`.gltf`), or `attrs.objects[]` for multi-object scenes.
  - Camera & lighting: `camera: {position, lookAt, fov}`, `lights`, `background` (omit or `"transparent"` to composite over the scene).
  - Motion: `rotation` accepts degrees or expressions like `"time * 60"`; `playbackRate` scales glTF animation speed.
  - Always set explicit `width`/`height` in `style` — `3d` has no intrinsic size without them.

> **Runtime note:** `math` (`j2v_math` / RaTeX with embedded KaTeX fonts) and `3d` (`j2v_3d`) auto-load beside the `j2v` binary (`extensions/` or `plugins/`) or via `J2V_RATEX_PLUGIN` / `J2V_3D_PLUGIN`. Even if a plugin is absent in a stripped build, the engine renders a styled fallback without crashing — never fall back to `h2`/`p` out of caution.
