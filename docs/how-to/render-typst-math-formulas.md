# How-To: Render Vector Mathematical Proofs & Formulas with Typst

This guide explains how to render scientific formulas, proofs, and equations in J2V using the Typst math extension (`<math>` / `<typst>`) with bundled New Computer Modern vector typography.

---

## 1. Engine Architecture & Dynamic Extension

J2V renders math notation via Typst:
- **Zero LaTeX / Browser Dependency**: Renders vector paths directly into Google Skia surfaces.
- **Bundled Fonts**: Ships with New Computer Modern Math fonts built in.
- **Dynamic Extension (`j2v-math`)**: Compiled as `j2v_math.dll` (Windows), `libj2v_math.so` (Linux), or `libj2v_math.dylib` (macOS).
- **Graceful Fallback**: If the dynamic extension is omitted, J2V renders a clean typography preview card without aborting the render.

---

## 2. Minimal Usage

Use either `<math>` or `<typst>` (interchangeable aliases). Author formulas using standard Typst math syntax:

```json
{
  "tag": "math",
  "content": "$ e^(i pi) + 1 = 0 $",
  "style": {
    "color": "#38bdf8",
    "fontSize": 48
  }
}
```

> [!NOTE]
> Surrounding dollar signs (`$ ... $`) are optional. If omitted, the engine automatically wraps the string into Typst math mode.

---

## 3. Scaling Modes (`attrs.fit`)

The `attrs.fit` attribute controls how the vector formula scales within its layout box:

```json
{
  "tag": "math",
  "content": "$ integral_0^infinity e^(-x^2) dif x = sqrt(pi) / 2 $",
  "attrs": {
    "fit": "contain"
  },
  "style": {
    "width": "600px",
    "height": "160px"
  }
}
```

### Supported Values:
- **`"contain"` (Default)**: Scales the formula uniformly to fit entirely inside the container box without cropping or distortion.
- **`"cover"`**: Scales the formula uniformly to completely fill the box, clipping overflow.
- **`"fill"`**: Stretches the formula non-uniformly to match exact width and height.
- **`"none"`**: Renders at natural 1:1 scale anchored at the top-left.

### Intrinsic Sizing in Flexbox:
When `width` and `height` are omitted (or set to `"auto"`), `<math>` calculates its exact intrinsic bounding box, making it easy to place formulas inline or inside Flexbox cards:

```json
{
  "tag": "div",
  "style": { "display": "flex", "gap": "20px", "alignItems": "center" },
  "children": [
    { "tag": "text", "content": "Pythagorean Theorem:" },
    { "tag": "math", "content": "$ a^2 + b^2 = c^2 $" }
  ]
}
```

---

## 4. Typst Math Syntax Quick Reference

| Notation | Typst Syntax | Rendered Concept |
| :--- | :--- | :--- |
| **Fractions** | `(x + 1) / (y - 1)` | $\frac{x+1}{y-1}$ |
| **Superscript & Subscript** | `x^2 + y_k` | $x^2 + y_k$ |
| **Greek Letters** | `alpha, beta, theta, pi, omega` | $\alpha, \beta, \theta, \pi, \omega$ |
| **Integrals** | `integral_0^oo f(x) dif x` | $\int_0^\infty f(x) \, dx$ |
| **Summations** | `sum_(k=1)^n 1/k^2` | $\sum_{k=1}^n \frac{1}{k^2}$ |
| **Limits** | `lim_(x -> 0) sin(x)/x = 1` | $\lim_{x \to 0} \frac{\sin(x)}{x} = 1$ |
| **Square Roots** | `sqrt(x^2 + y^2)` | $\sqrt{x^2+y^2}$ |
| **Matrices** | `mat(1, 2; 3, 4)` | $\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}$ |
| **Vectors** | `vec(x, y, z)` | Column vector |
| **Accents** | `arrow(v), hat(x), dot(y), tilde(z)` | $\vec{v}, \hat{x}, \dot{y}, \tilde{z}$ |

---

## 5. Complete Recipe: Educational Math Explainer Card

Save as `typst-demo.json`:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Typst Math Demo",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0b0f19"
  },
  "scenes": [
    {
      "id": "scene-math",
      "duration": "5s",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "div",
          "id": "proof-card",
          "animationIn": { "preset": "fadeInUp", "duration": "0.8s" },
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "alignItems": "center",
            "justifyContent": "center",
            "width": "1000px",
            "height": "600px",
            "left": "460px",
            "top": "240px",
            "backgroundColor": "#1e293b",
            "borderRadius": "24px",
            "border": "1px solid #334155",
            "boxShadow": "0 25px 50px -12px rgba(0, 0, 0, 0.7)",
            "gap": "32px",
            "padding": "40px"
          },
          "children": [
            {
              "tag": "text",
              "content": "GAUSSIAN NORMAL DISTRIBUTION",
              "style": {
                "fontSize": "24px",
                "fontWeight": 700,
                "color": "#94a3b8",
                "letterSpacing": 2
              }
            },
            {
              "tag": "math",
              "content": "$ f(x; mu, sigma^2) = 1 / (sigma sqrt(2 pi)) e^(- 1/2 ((x - mu) / sigma)^2) $",
              "attrs": { "fit": "contain" },
              "style": {
                "width": "850px",
                "height": "140px",
                "color": "#38bdf8",
                "fontSize": 36
              }
            },
            {
              "tag": "math",
              "content": "$ integral_(-oo)^oo 1 / (sigma sqrt(2 pi)) e^(- 1/2 ((x - mu) / sigma)^2) dif x = 1 $",
              "attrs": { "fit": "contain" },
              "style": {
                "width": "750px",
                "height": "110px",
                "color": "#10b981",
                "fontSize": 30
              }
            }
          ]
        }
      ]
    }
  ]
}
```

---

## 6. Preview & Verification

Extract keyframe at 2.0s:
```bash
j2v frame typst-demo.json --time 2.0s -o math-preview.png
```

Render video:
```bash
j2v render typst-demo.json -o math-demo.mp4
```

---

## 7. Related References

- [**Dynamic Plugins Reference**](../reference/dynamic-plugins.md): C ABI compilation, search paths, and fallback card specification.
- [**Math & 3D Nodes Reference**](../reference/nodes/math-and-3d.md): Full attribute and styling options for `<math>` and `<typst>`.
