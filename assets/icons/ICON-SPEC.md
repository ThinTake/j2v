# J2V Icon Specification

Official specification and usage guide for the **J2V (JSON to Video Engine)** square icon family.

---

## 1. Asset Inventory & When to Use Which

| File | Container | Braces | i-Dot / Play | When to Use |
| :--- | :--- | :--- | :--- | :--- |
| **`j2v-icon.svg`** | `#2563EB` tile | `#FFFFFF` | `#F97316` / `#FFFFFF` | **Default icon.** App icons, favicons (`favicon.svg`), social avatars, light & dark UI surfaces, documentation headers, and packaging. |
| **`j2v-icon-inverted.svg`** | `#FFFFFF` tile | `#2563EB` | `#F97316` / `#FFFFFF` | **On primary blue surfaces.** Use whenever the icon sits on a `#2563EB` background and needs a distinct square tile silhouette. |
| **`j2v-icon-mark.svg`** | Transparent | `#2563EB` | `#F97316` / `#FFFFFF` | **Light surfaces (no tile).** Inline navbars, watermarks, slide corners, and print/white backgrounds where a floating mark fits better than a boxed icon. |
| **`j2v-icon-mark-light.svg`** | Transparent | `#FFFFFF` | `#F97316` / `#FFFFFF` | **Dark or primary blue surfaces (no tile).** Dark-mode headers, `#2563EB` hero banners, video overlays, and dark splash screens. |

### Quick Decision Guide
* **Need a boxed app icon or favicon?** → `j2v-icon.svg`
* **Boxed icon sitting on `#2563EB`?** → `j2v-icon-inverted.svg`
* **Floating mark on white / light gray?** → `j2v-icon-mark.svg`
* **Floating mark on dark / `#2563EB`?** → `j2v-icon-mark-light.svg`

---

## 2. Color Tokens

| Role | Name | Hex | Usage |
| :--- | :--- | :--- | :--- |
| **Primary** | Brand Blue | `#2563EB` | Default tile fill; braces on inverted & light-surface marks |
| **Secondary** | Indian Saffron | `#F97316` | Nested ThinTake Signature i-Dot (constant across all variants) |
| **Neutral** | Pure White | `#FFFFFF` | Play cutout (all variants); inverted tile fill; braces on blue/dark surfaces |

---

## 3. Geometry & Construction

All four files share an identical `512 × 512` coordinate system so variants can be swapped in-place without layout shift.

| Element | Specification |
| :--- | :--- |
| **Canvas / ViewBox** | `512 × 512` (`viewBox="0 0 512 512"`, 1:1 aspect ratio) |
| **Outer Tile** *(tiled variants)* | `512 × 512`, `rx="112" ry="112"` (21.875% corner radius) |
| **ThinTake Signature i-Dot** | `228 × 228` centered at `(142, 142)`, 1:1 squircle with **`Rx = 40%`, `Ry = 40%`** (`rx="91.2" ry="91.2"`) |
| **JSON Curly Braces `{ }`** | `stroke-width="38"`, `stroke-linecap="round"`, `stroke-linejoin="round"` |
| **Play Cutout** | Rounded triangle, optically centered inside the i-Dot (`x: 221..325`, `y: 194..318`) |
| **Minimum Render Size** | `16 × 16 px` (favicon) / `24 × 24 px` (UI) |
| **Clear Space** | Minimum `12.5%` of icon width (`64px` on a `512px` canvas) on all sides |

> **Renderer note (Inkscape / Skia / Browsers):** Corner radii are stored as explicit numeric values (`91.2`, `112`) rather than percentage strings so curves render identically across SVG engines.

---

## 4. Implementation Notes

* **Favicon setup:** Copy `j2v-icon.svg` to your web root as `favicon.svg`. For legacy PNG exports, render at `32×32`, `180×180` (Apple Touch), `192×192`, and `512×512`.
* **Tight-cropped inline marks:** Both `j2v-icon-mark*.svg` files keep the `512×512` square bounding box for consistent alignment. If tight optical cropping is required in a navbar, override the viewBox to `viewBox="30 94 452 324"`.
* **Platform icon masks (iOS / Android / Windows):** If the host OS applies its own rounded mask, set `rx="0" ry="0"` on the outer `<rect>` of `j2v-icon.svg` so the tile bleeds cleanly to the mask edge.

---

## 5. Do's & Don'ts

**Do**
* Keep the `#F97316` i-Dot and `#FFFFFF` play cutout unchanged across all color variants.
* Maintain the 1:1 aspect ratio when scaling.
* Use `j2v-icon-inverted.svg` or `j2v-icon-mark-light.svg` on `#2563EB` backgrounds.

**Don't**
* Do not place `j2v-icon.svg` directly on a `#2563EB` background (the tile merges into the surface).
* Do not place `j2v-icon-mark.svg` on dark or blue backgrounds (low contrast on the `#2563EB` braces).
* Do not alter the `40%` corner radius (`rx="91.2" ry="91.2"`) of the nested i-Dot squircle.
* Do not add drop shadows, gradients, or outlines around the `#F97316` i-Dot.