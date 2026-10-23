# Lottie Animation Node (`<lottie>`)

The `<lottie>` node provides native, vector-based Bodymovin/Lottie animation rendering powered by Google Skia's built-in **Skottie** engine. It renders complex Adobe After Effects vector animations, character motion, UI micro-interactions, and loader spinners with sub-millisecond frame seeking and zero browser dependencies.

- **Implementation**: [`crates/j2v-render/src/lottie_node.rs`](../crates/j2v-render/src/lottie_node.rs)
- **Wiring**: [`crates/j2v-render/src/painter.rs`](../crates/j2v-render/src/painter.rs) (`"lottie"` and `"skottie"` arms)
- **Engine**: Skia Skottie C++ core bindings via `skia-safe`.

---

## 1. Minimal Usage

Pass a local JSON asset path relative to the project directory:

```json
{
  "tag": "lottie",
  "attrs": {
    "src": "assets/celebration.json"
  },
  "style": {
    "width": "400px",
    "height": "400px"
  }
}
```

---

## 2. Complete Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `src` / `content` | string | `null` | The Lottie animation source: local file path, remote HTTP/HTTPS URL, inline JSON string, or a `data:` URI (§3). |
| `speed` | number | `1.0` | Playback speed multiplier. `2.0` plays twice as fast; `0.5` plays in half-speed slow motion. |
| `loop` | boolean | `true` | When `true`, loops continuously across the node's duration. When `false`, plays once and holds the final frame. |

### Style Properties

| Style Property | Values | Default | Description |
| :--- | :--- | :--- | :--- |
| `objectFit` | `"contain"`, `"cover"`, `"fill"`, `"none"` | `"contain"` | How the animation viewBox scales to fit the node's bounding rectangle. |
| `width` / `height` | length / percentage | `auto` | Bounding dimensions. Lottie animations scale cleanly to any resolution without pixelation. |
| `opacity`, `transform` | standard CSS | standard | Standard CSS transforms (`scale`, `rotate`, `translate`) and filters can be applied to the entire animation canvas. |

---

## 3. Supported Asset Sources

The `<lottie>` node accepts four distinct source formats:

### A. Local Files (Relative to Project Root)
```json
{
  "tag": "lottie",
  "attrs": { "src": "animations/confetti.json" }
}
```
*Paths are resolved against the project's base directory, allowing consistent rendering regardless of the CLI working directory.*

### B. Remote HTTP/HTTPS URLs
```json
{
  "tag": "lottie",
  "attrs": { "src": "https://assets.example.com/lottie/success-check.json" }
}
```
*Remote assets are fetched with a 15-second network timeout and memoized in `LottieCache` so they are downloaded only once.*

### C. Inline Raw JSON String
```json
{
  "tag": "lottie",
  "attrs": {
    "src": "{\"v\":\"5.5.2\",\"fr\":60,\"ip\":0,\"op\":180,\"w\":500,\"h\":500,\"layers\":[...]}"
  }
}
```
*Raw JSON strings are parsed directly in memory without disk I/O.*

### D. Data URI
```json
{
  "tag": "lottie",
  "attrs": {
    "src": "data:application/lottie+json,%7B%22v%22%3A%225.5.7%22%2C%22fr%22%3A60%2C...%7D"
  }
}
```
*Both base64 (`;base64,`) and percent-encoded payloads are decoded by the shared RFC 2397 parser. MIME type is not required; any data URI whose payload decodes to animation JSON works. A leading UTF-8 BOM is tolerated.*

---

## 4. Playback & Timeline Synchronization

The Skottie animation clock is strictly synchronized with the node's local timeline:

$$\text{elapsed} = \text{local\_time} \times |\text{speed}|$$

- **Looping (`loop: true`)**:
  $$\text{frame} = \text{in\_point} + (\text{elapsed} \pmod{\text{duration}}) \times \text{fps}$$
  The animation wraps seamlessly at the boundary.
- **One-Shot Playback (`loop: false`)**:
  $$\text{frame} = \min(\text{in\_point} + \text{elapsed} \times \text{fps},\, \text{out\_point} - 0.001)$$
  The animation executes once from start to finish, then freezes on the last frame for the remainder of the scene.

---

## 5. Practical Examples

### Success Checkmark Overlay

```json
{
  "tag": "lottie",
  "attrs": {
    "src": "assets/checkmark.json",
    "loop": false,
    "speed": 1.2
  },
  "style": {
    "width": "240px",
    "height": "240px",
    "position": "absolute",
    "top": "50%",
    "left": "50%",
    "transform": "translate(-50%, -50%)"
  }
}
```

### Background Ambient Motion with Cover Scaling

```json
{
  "tag": "lottie",
  "attrs": {
    "src": "assets/gradient_waves.json",
    "loop": true,
    "speed": 0.8
  },
  "style": {
    "width": "100%",
    "height": "100%",
    "objectFit": "cover",
    "opacity": 0.35
  }
}
```

---

## 6. Resilience & Graceful Fallback

If an asset file is missing, corrupt, or network-blocked, the `<lottie>` node does not panic or crash the video render. Instead, it renders a styled dark card (`rgba(20, 30, 55, 0.8)`) with rounded corners and an icon badge indicating the asset state, while logging a diagnostic warning to stderr.
