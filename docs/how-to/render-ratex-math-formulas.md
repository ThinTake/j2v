# How-To: Render and Animate LaTeX Equations with RaTeX

This guide shows how to render native mathematical notation in J2V and morph an equation when its contents change. J2V uses RaTeX for LaTeX layout and draws the resulting DisplayList directly with Skia. No browser, JavaScript runtime, or TeX installation is required.

## 1. Build the math extension

The core `j2v` binary does not link against RaTeX. Build the optional plugin and keep it next to the executable or in `extensions/`:

```powershell
$env:CARGO_TARGET_DIR = "C:\rust\target"
$env:CARGO_HOME = "C:\rust\cargo_home"
cargo build -p j2v-cli
cargo build -p j2v-math
```

Windows produces `j2v_math.dll`; Linux produces `libj2v_math.so`; macOS produces `libj2v_math.dylib`. Set `J2V_RATEX_PLUGIN` to override plugin discovery.

## 2. Render a static equation

Use a `math` node with LaTeX in `content`, `attrs.math`, `attrs.formula`, or `attrs.code`:

```json
{
  "tag": "math",
  "content": "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}",
  "style": {
    "color": "#7dd3fc",
    "fontSize": "48px",
    "width": "720px",
    "height": "220px",
    "objectFit": "contain"
  }
}
```

Surrounding `$...$` or `$$...$$` delimiters are optional. Common commands include `\frac`, `\sqrt`, `\sum`, `\int`, `\alpha`, `\begin{pmatrix}...\end{pmatrix}`, and `\begin{aligned}...\end{aligned}`.

The legacy `typst` tag is accepted as an alias for `math`, but it now uses RaTeX/LaTeX syntax.

## 3. Morph between equation states

Provide an ordered `attrs.mathStates` array and animate the fractional, zero-based `attrs.mathState` selector:

```json
{
  "tag": "math",
  "attrs": {
    "mathStates": [
      "\\frac{(a+b)^2}{2}",
      "\\frac{a^2+2ab+b^2}{2}"
    ],
    "mathState": 0,
    "mathTransition": { "type": "morph" }
  },
  "animations": [
    {
      "trigger": "0.8s",
      "duration": "1.4s",
      "easing": "easeInOut",
      "properties": {
        "attrs.mathState": { "from": 0, "to": 1 }
      }
    }
  ],
  "style": {
    "color": "#7dd3fc",
    "fontSize": "64px",
    "width": "1400px",
    "height": "300px"
  }
}
```

`mathState` values between integers select adjacent equations. For example, `0.5` renders the midpoint between states 0 and 1. Timing and easing belong to the property animation; `mathTransition` controls only the visual treatment.

### Transition modes

| Mode | Behavior |
|---|---|
| `morph` | Matches same-size glyphs and moves them, crossfades changed-size glyphs, interpolates fraction bars and rectangles, and interpolates compatible paths. This is the default. |
| `crossfade` | Fades the outgoing equation out and the incoming equation in. |
| `slide` | Adds a directional fade-slide. Optional `direction` is `left`, `right`, `up`, or `down`; optional `distance` defaults to 24 pixels. |
| `none` | Snaps to the nearest integer state. |

Object form:

```json
"mathTransition": {
  "type": "slide",
  "direction": "left",
  "distance": 48
}
```

String shorthand is also accepted:

```json
"mathTransition": "crossfade"
```

## 4. Drive state changes from frame expressions

`mathState` can also be a frame-time Rhai expression. J2V bakes the value before rendering, so Skia workers never execute scripts:

```json
{
  "tag": "math",
  "attrs": {
    "mathStates": ["x=1", "x=2", "x=3"],
    "mathState": "={{ progress * 2.0 }}",
    "mathTransition": "morph"
  }
}
```

Or update it from `onFrame`:

```json
{
  "tag": "math",
  "attrs": {
    "mathStates": ["x=1", "x=2"],
    "mathState": 0
  },
  "onFrame": "#{ attrs: #{ mathState: if progress > 0.5 { 1 } else { 0 } } }"
}
```

## 5. Verify the result

Validate and extract frames without encoding a full video:

```powershell
j2v validate examples/ratex-math-demo.json --json
j2v frame examples/ratex-math-demo.json -t "scene-morphing@50%" -o .j2v/ratex-midpoint.png
j2v strip examples/ratex-math-demo.json -n 8 -c 4 -o .j2v/ratex-filmstrip.png
```

All discrete equations and adjacent morph plans are compiled before parallel rendering. Static equations replay cached Skia pictures; only transition frames interpolate DisplayList items.

## Troubleshooting

- **Fallback card:** confirm that `j2v_math.dll` / `libj2v_math.so` is next to `j2v` or set `J2V_RATEX_PLUGIN`.
- **Old ABI error:** rebuild `j2v-math`. The RaTeX DisplayList ABI is version 2; the previous Typst SVG ABI is not compatible.
- **Unexpected syntax errors:** use LaTeX commands such as `\frac{a}{b}`, not Typst forms such as `frac(a, b)`.
- **Clipping:** increase the node's `width`/`height` or adjust `style.objectFit`. State layout uses the maximum envelope of all equations.
