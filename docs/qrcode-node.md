# QR Code Node (`<qrcode>`)

The `<qrcode>` node generates and renders fully customizable, scannable QR codes (ISO/IEC 18004 standard) with pure vector Skia primitives. It supports custom module shapes, independent finder pattern styling, color customization, quiet zones, and central logo overlays with contrast backdrops.

- **Implementation**: [`crates/j2v-render/src/qrcode_node.rs`](../crates/j2v-render/src/qrcode_node.rs)
- **Wiring**: [`crates/j2v-render/src/painter.rs`](../crates/j2v-render/src/painter.rs) (`"qrcode"` arm)
- **Showcase Example**: [`examples/qrcode-node-demo.json`](../examples/qrcode-node-demo.json) (covers 47 unique styling variations)

---

## 1. Minimal Usage

A QR code requires a payload (`attrs.text`, `attrs.value`, or node `content`) and layout dimensions:

```json
{
  "tag": "qrcode",
  "attrs": {
    "text": "https://j2v.dev"
  },
  "style": {
    "width": "300px",
    "height": "300px"
  }
}
```

The payload can also be passed via `content`:

```json
{
  "tag": "qrcode",
  "content": "https://j2v.dev",
  "style": {
    "width": "300px",
    "height": "300px"
  }
}
```

> [!NOTE]
> Like images, QR codes preserve a 1:1 aspect ratio. The symbol is automatically centered and letterboxed within the node's bounding rectangle.

---

## 2. Complete Attribute Reference

| Attribute | Type | Default | Range / Allowed Values | Description |
| :--- | :--- | :--- | :--- | :--- |
| `text` / `value` | string | `""` | Non-empty string | The URL, text, or binary data encoded into the QR matrix. |
| `errorCorrection` | string | `"M"` | `"L"`, `"M"`, `"Q"`, `"H"` | Reed-Solomon error correction level (§3). Automatically elevated to `"H"` when `logo` is set. |
| `margin` | number | `4` | `0` – `16` | Quiet zone margin surrounding the code in module grid units. |
| `dotsType` | string | `"square"` | `"square"`, `"dots"`, `"rounded"`, `"extra-rounded"`, `"classy"`, `"classy-rounded"` | Visual shape of the internal data body modules (§4). |
| `cornersSquareType` | string | `"square"` | `"square"`, `"dots"`, `"rounded"`, `"extra-rounded"` | Visual shape of the 3 outer finder ring patterns (7×7 module corners). |
| `cornersDotType` | string | `"square"` | `"square"`, `"dots"`, `"rounded"`, `"extra-rounded"` | Visual shape of the 3 inner finder dot centers (3×3 module core). |
| `dotsColor` | color string | `"#000000"` | Hex, RGB, or RGBA | Color applied to the body data modules. |
| `cornersColor` | color string | `dotsColor` | Hex, RGB, or RGBA | Color applied to the outer rings and inner dots of the 3 finder patterns. |
| `backgroundColor` | color string | `"#ffffff"` | Hex, RGB, RGBA, or `"transparent"` | Background fill color. If omitted or `"transparent"`, background is transparent. |
| `logo` | string | `null` | File path, URL, or `data:` URI | Center image overlay (§5). Local files resolve relative to project root. Both base64 and percent-encoded data URIs are decoded through the shared `ImageCache` loader. |
| `logoSize` | number | `0.2` | `0.05` – `0.5` | Fractional scale of the logo relative to the total QR symbol width. |
| `logoMargin` | number | `0.02` | `0.0` – `0.2` | Padding between the logo and surrounding QR modules (protects readability). |

---

## 3. Error Correction Levels

QR codes use Reed-Solomon error correction to recover damaged, obstructed, or stylized modules:

| Level | Recovery Capacity | Recommended Use Case |
| :--- | :--- | :--- |
| `"L"` | ~7% of data bytes | High-density data, clean displays, no logo overlay. |
| `"M"` | ~15% of data bytes | **Default**. Standard balance between symbol density and scanning reliability. |
| `"Q"` | ~25% of data bytes | Scenarios with potential glare, motion blur, or minor camera obstruction. |
| `"H"` | ~30% of data bytes | Highest redundancy. **Mandatory for logo overlays**. |

> [!IMPORTANT]
> When `logo` is specified, the engine automatically promotes `"L"` and `"M"` to `"H"` to ensure the code remains 100% readable even with a central logo covering up to 25% of the surface area.

---

## 4. Visual Styles & Shape Variants

### Body Module Shapes (`dotsType`)

- `"square"`: Classic sharp rectangular modules.
- `"dots"`: Circular dots (radius 0.42 module units).
- `"rounded"`: Subtle rounded corners on each module (`rx = 0.3`).
- `"extra-rounded"`: Highly rounded pills (`rx = 0.5`).
- `"classy"`: Compact refined squares with micro-rounded corners.
- `"classy-rounded"`: Stylized circular nodules.

### Finder Pattern Rings (`cornersSquareType`)

- `"square"`: Strict 1:1:3:1:1 standard ISO finder ring.
- `"dots"`: Decorative ring formed by individual circular perimeter dots.
- `"rounded"`: Smoothly rounded outer ring corners.
- `"extra-rounded"`: Organic continuous pill-shaped ring.

### Finder Pattern Center Dots (`cornersDotType`)

- `"square"`: Solid 3×3 module square.
- `"dots"`: Large circular focal point.
- `"rounded"`: Soft-cornered square.
- `"extra-rounded"`: Circular pupil matching `"dots"`.

---

## 5. Practical Examples

### Modern Rounded Dark-Mode Code

```json
{
  "tag": "qrcode",
  "attrs": {
    "text": "https://antigravity.google.com",
    "dotsType": "rounded",
    "cornersSquareType": "rounded",
    "cornersDotType": "rounded",
    "dotsColor": "#38bdf8",
    "cornersColor": "#818cf8",
    "backgroundColor": "transparent",
    "margin": 2
  },
  "style": {
    "width": "320px",
    "height": "320px"
  }
}
```

### High-Tech Dot Matrix

```json
{
  "tag": "qrcode",
  "attrs": {
    "text": "WIFI:S:MyNetwork;T:WPA;P:SecretKey;;",
    "dotsType": "dots",
    "cornersSquareType": "dots",
    "cornersDotType": "dots",
    "dotsColor": "#10b981",
    "cornersColor": "#059669",
    "backgroundColor": "#0b1220",
    "margin": 3
  },
  "style": {
    "width": "300px",
    "height": "300px",
    "borderRadius": "24px",
    "boxShadow": "0 20px 40px rgba(0,0,0,0.5)"
  }
}
```

### Branded Company Logo Overlay

```json
{
  "tag": "qrcode",
  "attrs": {
    "text": "https://github.com/google",
    "errorCorrection": "H",
    "dotsType": "classy",
    "cornersSquareType": "extra-rounded",
    "cornersDotType": "dots",
    "dotsColor": "#0f172a",
    "cornersColor": "#2563eb",
    "backgroundColor": "#ffffff",
    "logo": "assets/logo.png",
    "logoSize": 0.22,
    "logoMargin": 0.03,
    "margin": 4
  },
  "style": {
    "width": "360px",
    "height": "360px",
    "borderRadius": "16px"
  }
}
```

---

## 6. High-Performance Caching

The native engine employs a thread-safe `QrMatrixCache`. Symbols are encoded once and memoized by payload and error correction level. When animated through transitions, zooms, or fades across video frames, the symbol matrix is reused at zero computational cost.
