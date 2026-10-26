# CSS Styles (Taffy Flexbox + Grid)

Style as object `{"display":"flex","gap":16}` or string `"display:flex; gap:16px;"`. kebab-case accepted. Units: `px`, bare number, `%`, `em/rem`, `vw/vh/vmin/vmax`. Colors: hex, `rgb()/rgba()`, `hsl()`, `oklab()/oklch()`, `color-mix()`, named colors.

## Flexbox Shell

```json
{"tag": "div", "style": {"display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center", "gap": "20px", "padding": "32px", "width": "100%"}}
```

Props: `display(flex|grid|block|none)`, `flexDirection(row|column|rowReverse|columnReverse)`, `flexWrap`, `justifyContent(flexStart|center|flexEnd|spaceBetween|spaceAround|spaceEvenly)`, `alignItems`, `alignSelf`, `alignContent`, `flexGrow/Shrink/Basis`, `flex("1 1 200px")`, `order`, `position(relative|absolute)`, `top/right/bottom/left`, `zIndex`, `width/height/min*/max*`, `aspectRatio("16/9")`, `padding*`, `margin*` (`auto` centers), `gap/rowGap/columnGap`.

BOX-MODEL RULE: never combine `width: "100%"` + horizontal `padding` on the same node — it overflows and clips text off-screen. Use `boxSizing: "border-box"` AND inner margins, or full-bleed `left:0/right:0` + child with `marginLeft/marginRight: 96px`. Same for `height: "100%"` heroes: prefer `justifyContent: center` with `boxSizing: border-box`, or make floating cards `position: absolute`.

## Grid

`gridTemplateColumns("1fr 1fr"|"repeat(3,1fr)"|"320px 1fr")`, `gridTemplateRows`, `gridTemplateAreas`, `gridArea`, `gridColumn("1 / span 2")`, `gridRow`, `gridAutoFlow`, `justifyItems/justifySelf`.

## Borders / Surfaces

`border("2px solid #3b82f6")`, `borderWidth/Style/Color`, `borderRadius`, `backgroundColor`, `background("linear-gradient(135deg,#3b82f6,#8b5cf6)")`, `backgroundImage(url()|gradient|pattern:grid)`, `boxShadow("0 24px 48px rgba(0,0,0,0.4)")`, `opacity`, `overflow`, `filter/backdropFilter(blur()|brightness()|saturate())`, `objectFit(cover|contain)`, `clipPath`.

Glass card: `{"border":"1px solid rgba(255,255,255,0.12)","borderRadius":"24px","background":"linear-gradient(135deg,rgba(255,255,255,0.12),rgba(255,255,255,0.03))","backdropFilter":"blur(24px) saturate(160%)"}`.

## Text

`color, fontFamily(Inter|JetBrains Mono|Space Grotesk — auto-downloaded), fontSize, fontWeight(100-900|bold), fontStyle, lineHeight(1.5), letterSpacing, textAlign, textTransform(uppercase), whiteSpace, textWrap(balance), textOverflow, lineClamp, textShadow, textStroke, fontVariantNumeric(tabular-nums for counters)`.

Fonts: `"fonts": ["Inter", {"family":"Fira Code","src":"fonts/Fira.ttf","weights":[400,700]}]`.
