# Typst Math Node (`<math>` / `<typst>`)

Scientific, technical, and mathematical notation in the Rust (`j2v`) engine powered by Typst. Renders equations directly into vector paths with Skia using bundled New Computer Modern Math fonts—no browser, no LaTeX installation, and no external font files needed.

- **Tags**: `<math>` or `<typst>` (interchangeable aliases)
- **Example project**: [`examples/typst-math-demo.json`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust/examples/typst-math-demo.json)
- **Rendered demo**: `examples/assets/typst-math-demo.mp4`

---

## 1. Minimal Usage

Equations are authored directly in native Typst math syntax:

```json
{
  "tag": "math",
  "content": "$ e^(i pi) + 1 = 0 $"
}
```

You can also use the `<typst>` tag alias or pass the equation via `attrs.formula`:

```json
{
  "tag": "typst",
  "attrs": {
    "formula": "$ E = m c^2 $"
  }
}
```

> **Note on Delimiters**: You can write formulas with or without surrounding dollar signs (`$ ... $`). If dollar signs are omitted, the engine automatically wraps the content in Typst math mode.

---

## 2. Properties & Attributes Reference

| Property | Type | Default | Description |
|---|---|---|---|
| `tag` | `string` | `"math"` | Either `"math"` or `"typst"`. |
| `content` | `string` | `""` | The math formula in Typst syntax. |
| `attrs.formula` | `string` | `""` | Alternative formula string if `content` is not used. |
| `attrs.fit` | `string` | `"contain"` | How the vector formula scales within its layout box: `"contain"`, `"cover"`, `"fill"`, or `"none"` (§3). |
| `attrs.color` | `string` | `null` | Primary formula color (overrides `style.color`). Any hex (`"#fff"`), `rgb()`, or `rgba()` string (§4). |
| `style.color` | `string` | `"#ffffff"` | Inherited formula color from the CSS cascade. |
| `style.fontSize` | `number` | `24` | Base font size hint in points/pixels. Governs intrinsic sizing and fallback card typography. |
| `style.width` | `number` \| `string` | `auto` | Explicit container width (e.g. `600`, `"80%"`). If omitted or `auto`, the node uses intrinsic width. |
| `style.height` | `number` \| `string` | `auto` | Explicit container height. If omitted or `auto`, the node uses intrinsic height. |
| `style.backgroundColor` | `string` | `null` | Card or container background color (e.g. `"#1e293b"`). |
| `style.borderRadius` | `number` | `0` | Corner radius for the card container with automatic anti-aliased clipping. |
| `style.padding` | `number` \| `string` | `0` | Inner padding around the formula (e.g. `16`, `"12px 24px"`). |
| `style.border` | `string` | `null` | Border stroke around the container (e.g. `"1px solid #334155"`). |
| `style.boxShadow` | `string` | `null` | Drop shadow for the container card. |
| `style.transform` | `string` | `null` | Standard CSS transforms (e.g. `"scale(1.1) rotate(2deg)"`, `"translateY(-10px)"`). |
| `style.opacity` | `number` | `1.0` | Node opacity from `0.0` (transparent) to `1.0` (opaque). |

---

## 3. Sizing & Scaling Modes (`attrs.fit`)

The `attrs.fit` property controls how the rendered vector formula maps into the layout rectangle:

- **`"contain"` (Default)**: Scales the formula uniformly so its entire bounding box fits inside the node dimensions while preserving its exact aspect ratio. Never distorts or crops.
- **`"cover"`**: Scales the formula uniformly to fill the entire box, clipping any overflow if the aspect ratios differ.
- **`"fill"`**: Stretches the formula non-uniformly to match the exact `width` and `height`.
- **`"none"`**: Renders the formula at its unscaled natural size anchored at the top-left corner.

```json
{
  "tag": "math",
  "content": "$ integral_0^infinity e^(-x^2) dif x = sqrt(pi) / 2 $",
  "attrs": { "fit": "contain" },
  "style": { "width": 500, "height": 120 }
}
```

### Intrinsic Sizing
When `width` or `height` are not set (or set to `"auto"`), the node automatically measures the precise bounding box of the equation layout. This makes `<math>` work seamlessly inside Flexbox rows, columns, and auto-sizing cards.

---

## 4. Colors & Styling

Formulas inherit styling cleanly through standard CSS properties:

```json
{
  "tag": "math",
  "content": "$ sum_(k=1)^oo 1 / k^2 = pi^2 / 6 $",
  "style": {
    "color": "#38bdf8",
    "fontSize": 32,
    "backgroundColor": "#0f172a",
    "borderRadius": 12,
    "padding": "16px 24px",
    "border": "1px solid #1e293b"
  }
}
```

- **`style.color` / `attrs.color`**: Changes the fill color of all equation glyphs, symbols, radicals, and fraction bars.
- **`style.backgroundColor` & `borderRadius`**: Creates elegant equation cards. The formula is clipped cleanly within the rounded borders.

---

## 5. Typst Math Syntax Reference

The node accepts standard Typst math notation. Below are the most common constructs:

### Basic Arithmetic & Powers
- Multiplication: `$ a times b $` or `$ a cdot b $`
- Division & Fractions: `$ a / b $` or `$ frac(a + b, c + d) $`
- Superscripts & Subscripts: `$ x^2 + y_1^3 $` or `$ a_(n+1) $`
- Roots: `$ sqrt(x) $` or `$ root(3, 8) $`

### Calculus & Analysis
- Integrals: `$ integral_a^b f(x) dif x $`
- Multi-integrals: `$ iintegral_D f(x, y) dif A $`
- Differentials: use `dif` (e.g. `dif x`, `dif t`)
- Partial derivatives: `$ (partial f) / (partial x) $` or `$ (partial^2 psi) / (partial x^2) $`
- Limits: `$ lim_(x -> 0) (sin x) / x = 1 $`
- Sums & Products: `$ sum_(k=1)^n k $`, `$ product_(i=1)^oo a_i $`

### Greek Letters & Constants
- Lowercase: `$ alpha, beta, gamma, delta, epsilon, zeta, eta, theta, iota, kappa, lambda, mu, nu, xi, pi, rho, sigma, tau, phi, chi, psi, omega $`
- Uppercase: `$ Gamma, Delta, Theta, Lambda, Xi, Pi, Sigma, Upsilon, Phi, Psi, Omega $`
- Constants: `$ pi, ee, planck, oo $` (Infinity)

### Matrices & Vectors
- Matrices:
  ```typst
  mat(1, 2; 3, 4)
  mat(cos theta, -sin theta; sin theta, cos theta)
  ```
- Vectors: `$ vec(x, y, z) $` or `$ arrow(v), hat(u), dot(x), ddot(x) $`
- Delimiters: `$ ( a / b ) $` or `$ [ a / b ] $` automatically scale to content height. You can also enforce scale with `$ lr([ a / b ]) $`.

### Logic & Set Theory
- Sets: `$ RR, CC, ZZ, NN, QQ $`
- Operators: `$ in, notin, subset, supset, union, sect $`
- Quantifiers: `$ forall x in RR, exists y > x $`
- Relations: `$ leq, geq, neq, approx, equiv, propto $`

---

## 6. Complete Authoring Examples

### Example A: Euler's Formula Hero Card

```json
{
  "id": "euler-card",
  "tag": "div",
  "style": {
    "display": "flex",
    "flexDirection": "column",
    "alignItems": "center",
    "justifyContent": "center",
    "width": 640,
    "height": 220,
    "backgroundColor": "#0f172a",
    "borderRadius": 24,
    "border": "1.5px solid #38bdf8",
    "boxShadow": "0 10px 30px rgba(56, 189, 248, 0.15)",
    "padding": 24
  },
  "children": [
    {
      "tag": "span",
      "content": "Euler's Identity",
      "style": {
        "color": "#94a3b8",
        "fontSize": 18,
        "fontWeight": 600,
        "marginBottom": 12,
        "textTransform": "uppercase",
        "letterSpacing": 1.5
      }
    },
    {
      "tag": "math",
      "content": "$ e^(i pi) + 1 = 0 $",
      "style": {
        "color": "#38bdf8",
        "fontSize": 38,
        "width": 520,
        "height": 80
      }
    }
  ]
}
```

### Example B: 2D Rotation Matrix

```json
{
  "id": "matrix-card",
  "tag": "div",
  "style": {
    "width": 580,
    "height": 180,
    "backgroundColor": "#18181b",
    "borderRadius": 16,
    "border": "1px solid #27272a",
    "display": "flex",
    "alignItems": "center",
    "justifyContent": "center",
    "padding": 20
  },
  "children": [
    {
      "tag": "math",
      "content": "$ R(theta) = mat(cos theta, -sin theta; sin theta, cos theta) $",
      "style": {
        "color": "#fbbf24",
        "fontSize": 30,
        "width": "100%",
        "height": "100%"
      }
    }
  ]
}
```

### Example C: Animated Entrance

Math nodes support all entrance presets, timing offsets, and animated CSS transforms:

```json
{
  "tag": "math",
  "content": "$ i planck (partial) / (partial t) Psi = hat(H) Psi $",
  "entrance": {
    "preset": "zoomIn",
    "duration": "0.6s",
    "easing": "easeOutExpo"
  },
  "style": {
    "color": "#a855f7",
    "fontSize": 36,
    "width": 600,
    "height": 100
  }
}
```

---

## 7. Dynamic Extension & Fallback Behavior

The mathematical notation engine is packaged as an optional dynamic extension (`libj2v_math.so` / `j2v_math.dll` / `libj2v_math.dylib`).

- **If the extension is present**: Equations render as sharp, anti-aliased vector typography at any scale.
- **If the extension is not installed**: The video render **will not crash**. Instead, the node renders a styled fallback card containing a `∑` glyph and the formula text.
- **On syntax errors**: If a formula has invalid Typst syntax, the engine logs a warning once and displays the fallback card so the rest of the project renders smoothly.
