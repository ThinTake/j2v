# Extension: SaaS, Mobile & Fintech Product Reel (`saas-reel`)

Use for vertical short-form product explainers, viral reels, TikTok / Instagram / Shorts ads, mobile app showcases, and Notion/Fintech style problem-to-solution product demos (`720x1280` or `1080x1920`, 25–75s).

---

## 1. Aesthetic DNA: Warm Editorial & Tangible Skeuomorphism

Traditional video authoring agents default to a dark-blue cyberpunk cage with generic cyan grids. High-converting SaaS product reels (like viral Notion, WorkIndia, Linear, and fintech clips) rely on **tangible, warm physical metaphors**: real paper registers, WhatsApp notification bursts, analog clocks, and sleek mobile app frames.

### Color Palette & Textures
```json
"fonts": ["Caveat", "Plus Jakarta Sans", "Inter"],
"variables": {
  "bg": "#FBFBFD",
  "paper": "#FFFFFF",
  "ink": "#0F172A",
  "textMuted": "#64748B",
  "accent": "#EA580C",
  "accentGreen": "#25D366",
  "markYellow": "#FEF08A",
  "border": "rgba(226, 232, 240, 0.8)",
  "shadow": "0 24px 48px rgba(15, 23, 42, 0.12)"
}
```

### Background Pattern Rule
Never leave a vertical ground bare white or generic solid color. Use the native parameterized dot matrix:
```json
"style": {
  "backgroundColor": "#FBFBFD",
  "background": "pattern:dots(rgba(15,23,42,0.08), 2.0, 32.0)"
}
```

---

## 2. Typography Rules: Dual-Font Personality

SaaS reels marry two distinct typographic voices:
1. **The Human / Editorial Voice (`Caveat, cursive` or `Kalam, cursive`)**:
   Used for narrator dialogue, sticky notes, handwriting quotes, and handwritten problem callouts.
   ```json
   "style": {
     "fontFamily": "Caveat, cursive",
     "fontSize": "38px",
     "color": "#0F172A",
     "lineHeight": 1.3
   }
   ```
2. **The Product / System Voice (`Plus Jakarta Sans` or `Inter, sans-serif`)**:
   Used for UI buttons, smartphone status bars, metrics, and badges.
   ```json
   "style": {
     "fontFamily": "Plus Jakarta Sans, sans-serif",
     "fontSize": "20px",
     "fontWeight": 700,
     "color": "#0F172A"
   }
   ```

3. **High-Contrast Text Highlighting**:
   Use native `<mark>` tags for authentic yellow highlighter strokes.
   Use `bg=` (or `background=` / `style="background: ..."`) for a custom
   highlight color; `color=` sets the text color:
   ```html
   Stop relying on <mark>manual register books</mark> every morning.
   <!-- custom highlight: -->
   <!-- <mark bg="#fed7aa">urgent</mark> -->
   ```
   Or use kinetic progressive word highlighting on hero headings:
   ```json
   {
     "tag": "h1",
     "content": "Automate daily site attendance in 3 taps",
     "attrs": {
       "wordHighlight": true,
       "highlightColor": "#EA580C",
       "dimColor": "rgba(15, 23, 42, 0.35)"
     }
   }
   ```

---

## 3. High-Craft Visual Primitives & Templates

### A. The Smartphone Mockup (`<phone-frame>`)
Instead of floating screenshots in mid-air, mount the product UI inside a hardware frame with dynamic island and status bar:
```json
{
  "tag": "phone-frame",
  "attrs": {
    "carrierTime": "9:41 AM",
    "width": "480px",
    "height": "860px"
  },
  "slots": {
    "screen": [
      {
        "tag": "div",
        "style": { "display": "flex", "flexDirection": "column", "padding": "24px", "backgroundColor": "#F8FAFC", "height": "100%" },
        "children": [
          { "tag": "h3", "content": "Live Geofence Active", "style": { "color": "#0F172A", "fontSize": "22px", "fontWeight": 800 } }
        ]
      }
    ]
  }
}
```

### B. The Lined Legal Pad (`<notepad-card>`)
For "before" states showing outdated manual paperwork:
```json
{
  "tag": "notepad-card",
  "attrs": {
    "title": "DAILY SITE REGISTER",
    "date": "OCT 24",
    "width": "620px"
  },
  "slots": {
    "lines": [
      {
        "tag": "p",
        "content": "1. Rajesh K. — <s>09:05 AM</s> (Late)",
        "style": { "fontFamily": "Caveat, cursive", "fontSize": "30px", "color": "#0F172A" }
      }
    ]
  }
}
```

### C. Chat Notification Toasts (`<whatsapp-toast>`)
To dramatize worker excuses or inbound client messages:
```json
{
  "tag": "whatsapp-toast",
  "attrs": {
    "sender": "Sunil (Site Super)",
    "message": "Sir, road blocked! Mark my attendance please.",
    "time": "Just now"
  },
  "animationIn": { "preset": "slideDown", "duration": "0.35s" }
}
```

### D. Analog Clock with Sweeping Hands (`<clock-analog>`)
To visually communicate wasted hours or late arrivals:
```json
{
  "tag": "clock-analog",
  "attrs": {
    "size": "200px",
    "hourAngle": 270,
    "minuteAngle": 0
  }
}
```

---

## 4. Reel Narrative Blueprint (4-Act Structure, 30–60s)

```mermaid
flowchart LR
    A["Act 1: The Bottleneck Artifact<br/>(Lined Paper / Excel Mess)"] --> B["Act 2: The Chaos Cascade<br/>(Analog Clock + WhatsApp Bursts)"]
    B --> C["Act 3: The Punch Cut Pivot<br/>(Vibrant Orange Color Shift)"]
    C --> D["Act 4: The Mobile Product Solution<br/>(Phone Frame + Geofence UI + CTA)"]
```

1. **Act 1: The Physical Bottleneck (0s – 8s)**
   - Ground: Cream `#FBFBFD` with subtle `pattern:dots`.
   - Centerpiece: Skeuomorphic attendance register or receipt card.
   - Micro-action: Strikethrough on text (`<s>09:15</s>`) or bold red marker stamp.

2. **Act 2: The Chaos Cascade (8s – 18s)**
   - Centerpiece: Analog clock hands ticking forward rapidly.
   - Dynamic toasts: 2–3 WhatsApp chat notification bubbles slide down sequentially with spring physics.

3. **Act 3: The Punch Cut Pivot (18s – 26s)**
   - Dramatic visual contrast: Ground cuts to vibrant Terracotta `#EA580C` or Carbon `#0F172A`.
   - Massive kinetic typography: `fontSize: "64px"`, high contrast white text.
   - `<mark bg="#ffffff">` or word-highlight pop.

4. **Act 4: The Pocket Solution & CTA (26s – 45s)**
   - Ground returns to Daylight Cream.
   - Smartphone mockup slides in from bottom (`slideUp` with overshoot spring).
   - Screen shows clean geofenced map or 1-tap green checkmark animation.
   - Bottom CTA button: `#EA580C` pill with high-contrast download / trial copy.
