# HTML Checklist — Page-Building Tags vs. J2V

> **Purpose:** one tick-box inventory of the HTML tags that *build a page* (content,
> text, media, tables, forms, graphics), each marked with its current J2V status —
> the tag-level companion to [`css-checklist.md`](./css-checklist.md).
>
> **Scope:** page-building tags only. Excluded by design (not rows below):
> Main root: `html` · Document metadata: `base`, `head`, `link`, `meta`, `style`, `title` · Scripting: `script`, `noscript` · Web Components: `slot`, `template` · Interactive permission: `geolocation` · Obsolete/deprecated (MDN): `acronym`, `big`, `center`, `content`, `dir`, `fencedframe`, `font`, `frame`, `frameset`, `image` (but see J2V alias below), `marquee`, `menuitem`, `nobr`, `noembed`, `noframes`, `param`, `plaintext`, `rb`, `rtc`, `shadow`, `strike`, `tt`, `xmp`.
>
> **Sources (fetched 2026-12-13):** [MDN HTML elements reference](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements)
> (grouped by function; scope follows its groups) · [W3Schools HTML tags](https://www.w3schools.com/tags/).
> W3Schools' tag list adds nothing beyond MDN's set (its extra names are the obsolete ones above, e.g. `param`).
>
> **Status rule:** ✅ = tag is in `KNOWN_TAGS` (`crates/j2v-types/src/validator/fuzzy.rs`),
> i.e. a dedicated J2V node. ⚠️ = not in `KNOWN_TAGS`, but the painter's generic fallback
> (`crates/j2v-render/src/painter.rs`, content-rendering match) still renders `content`
> as plain text / children as a plain box — tag semantics and attrs ignored, validator
> warns “unknown tag”. ❌ = renders nothing meaningful as a node. Inline markup inside
> rich-text `content` (`<b>`, `<em>`, `<br>`, …) is parsed by text shaping in code/table/
> captions nodes — that is separate from using these tag names as nodes.

## Legend

| Mark | Meaning |
| :--- | :--- |
| ✅ Supported | Dedicated J2V node tag (`KNOWN_TAGS`) |
| ⚠️ Generic fallback | Renders as plain text/box; semantics ignored, validator warns |
| ❌ Not rendered | No meaningful node rendering (interactive/child-only/scripting) |

## At a glance

- **104 page-building tag rows** — 90 ✅ supported · 0 ⚠️ generic fallback · 14 ❌ excluded (plan §2B).
- J2V validator accepts **118** tags (`KNOWN_TAGS`): 90 HTML tags above + 28 J2V-only tags listed at the end. Painter-only aliases `image`→`img` and `skottie`→`lottie` are not in `KNOWN_TAGS` (validator warns).
- 30 inline HTML tags (`span`, `strong`, `b`, `em`, `i`, `u`, `s`, `code`, `kbd`, `samp`, `mark`, `small`, `sub`, `sup`, `a`, `abbr`, `cite`, `dfn`, `var`, `q`, `time`, `data`, `bdi`, `bdo`, `del`, `ins`, `br`, `wbr`, `label`, `output`) are listed in `INLINE_TAGS` (`crates/j2v-render/src/layout_bridge.rs`) and flow inside shared SkParagraph Inline Formatting Context (IFC) runs rather than block boxes.

| § | Section | Rows | ✅ | ⚠️ | ❌ |
| :--- | :--- | ---: | ---: | ---: | ---: |
| 0 | Sectioning Root & Content Sectioning | 17 | 17 | 0 | 0 |
| 1 | Text Content | 14 | 14 | 0 | 0 |
| 2 | Inline Text Semantics | 29 | 26 | 0 | 3 |
| 3 | Image & Multimedia | 6 | 3 | 0 | 3 |
| 4 | Embedded Content | 5 | 0 | 0 | 5 |
| 5 | SVG, MathML & Canvas (Graphics) | 3 | 2 | 0 | 1 |
| 6 | Demarcating Edits | 2 | 2 | 0 | 0 |
| 7 | Table Content | 10 | 10 | 0 | 0 |
| 8 | Forms & Controls | 15 | 13 | 0 | 2 |
| 9 | Interactive Elements | 3 | 3 | 0 | 0 |

Tick = reviewed against current engine. Untick when you change a status.

## 0 · Sectioning Root & Content Sectioning

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<body>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); a scene/project root node plays the `<body>` role |
| ☐ | `<address>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, UA italic |
| ☐ | `<article>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, styles cascade as for `div` |
| ☐ | `<aside>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, styles cascade as for `div` |
| ☐ | `<footer>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, styles cascade as for `div` |
| ☐ | `<header>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, styles cascade as for `div` |
| ☐ | `<h1>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h2>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h3>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h4>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h5>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h6>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<hgroup>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, styles cascade as for `div` |
| ☐ | `<main>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, styles cascade as for `div` |
| ☐ | `<nav>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, styles cascade as for `div` |
| ☐ | `<section>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, styles cascade as for `div` |
| ☐ | `<search>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container, styles cascade as for `div` |

## 1 · Text Content

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<blockquote>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); UA 40px inline margins when unset |
| ☐ | `<dd>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); UA 40px margin-inline-start when unset |
| ☐ | `<div>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<dl>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container for `dt`/`dd` pairs |
| ☐ | `<dt>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block term |
| ☐ | `<figcaption>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block caption |
| ☐ | `<figure>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); UA 40px inline margins when unset |
| ☐ | `<hr>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); UA rule 100% × 1px with 8px block margins, 1px rule painted in `color` (fallback `#888888` @ 50%) when unstyled — explicit height/border/background wins |
| ☐ | `<li>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); marker from the implicit list-item counter — `value` attr sets it directly, following items step from there |
| ☐ | `<menu>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); list container like `ul` (disc markers) |
| ☐ | `<ol>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); `start` / `reversed` (child-count seed) / `type` (`1|a|A|i|I`) attrs seed the marker counter, 24px inline-start gutter padding when unset |
| ☐ | `<p>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<pre>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); UA monospace + `whiteSpace: pre` preserves whitespace (author style wins) |
| ☐ | `<ul>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); disc markers + 24px inline-start gutter padding when unset (author `listStyle*` wins) |

## 2 · Inline Text Semantics

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<a>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); UA link color + underline, `href` non-interactive in video |
| ☐ | `<abbr>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); dotted underline when `attrs.title` present |
| ☐ | `<b>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA bold 700) |
| ☐ | `<bdi>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); FSI/PDI bidi controls in IFC runs |
| ☐ | `<bdo>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); `attrs.dir` sets direction + bidi override controls in IFC runs |
| ☐ | `<br>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); hard break inside IFC runs, standalone occupies one empty line |
| ☐ | `<cite>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA italic) |
| ☐ | `<code>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA monospace) |
| ☐ | `<data>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, `attrs.value`) |
| ☐ | `<dfn>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA italic) |
| ☐ | `<em>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA italic) |
| ☐ | `<i>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA italic) |
| ☐ | `<kbd>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA monospace) |
| ☐ | `<mark>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); UA yellow background + black text |
| ☐ | `<q>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); quotation marks added in IFC runs (nested quotes alternate) |
| ☐ | `<rp>` | ❌ | no ruby layout; renders as plain separate text; excluded (html-conformance §2B) |
| ☐ | `<rt>` | ❌ | no ruby layout; renders as plain separate text; excluded (html-conformance §2B) |
| ☐ | `<ruby>` | ❌ | no ruby layout (CSS `ruby-*` ❌); base text renders as plain text; excluded (html-conformance §2B) |
| ☐ | `<s>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA strikethrough) |
| ☐ | `<samp>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA monospace) |
| ☐ | `<small>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA `0.833em` font size) |
| ☐ | `<span>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`) |
| ☐ | `<strong>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA bold) |
| ☐ | `<sub>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); UA `0.833em` + `-0.33em` baseline shift (IFC placeholder when inline) |
| ☐ | `<sup>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); UA `0.833em` + `+0.33em` baseline shift (IFC placeholder when inline) |
| ☐ | `<time>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, `attrs.datetime`) |
| ☐ | `<u>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA underline) |
| ☐ | `<var>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA italic) |
| ☐ | `<wbr>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); U+200B soft-break opportunity in IFC runs |

## 3 · Image & Multimedia

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<area>` | ❌ | image maps are pointer interaction; not rendered; excluded (html-conformance §2B) |
| ☐ | `<audio>` | ✅ | dedicated node; see also J2V-only `waveform` |
| ☐ | `<img>` | ✅ | dedicated node (`attrs.src`); tag `image` is a supported alias |
| ☐ | `<map>` | ❌ | image maps are pointer interaction; not rendered; excluded (html-conformance §2B) |
| ☐ | `<track>` | ❌ | subtitle tracks are a media-player concept; use J2V `captions` node instead; excluded (html-conformance §2B) |
| ☐ | `<video>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |

## 4 · Embedded Content

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<embed>` | ❌ | external plugin content not embedded; use `img`/`video`/`svg` nodes; excluded (html-conformance §2B) |
| ☐ | `<iframe>` | ❌ | no nested browsing context; use `video`/`img`/`svg` nodes (or `shader`); excluded (html-conformance §2B) |
| ☐ | `<object>` | ❌ | external resource embedding unsupported; use `img`/`video`/`svg` nodes; excluded (html-conformance §2B) |
| ☐ | `<picture>` | ❌ | responsive source selection unsupported; pick one `img` node per scene design; excluded (html-conformance §2B) |
| ☐ | `<source>` | ❌ | child selector only; media nodes take `src` attrs directly; excluded (html-conformance §2B) |

## 5 · SVG, MathML & Canvas (Graphics)

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<svg>` | ✅ | dedicated `<svg>` node: SVG document + SMIL animation (see docs/plans/svg-smil-animation.md) |
| ☐ | `<math>` | ✅ | dedicated `math` node (RaTeX/LaTeX via optional plugin; `typst` node also available) |
| ☐ | `<canvas>` | ❌ | requires scripting API; use `shader`/`shape`/`svg`/`3d` nodes instead; excluded (html-conformance §2B) |

## 6 · Demarcating Edits

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<del>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA strikethrough) |
| ☐ | `<ins>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA underline) |

## 7 · Table Content

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<caption>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<col>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<colgroup>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<table>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<tbody>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<td>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<tfoot>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<th>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<thead>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<tr>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |

## 8 · Forms & Controls

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<button>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); UA chrome (`#efefef` fill, 1px `#767676` border, radius 4px, padding 6/14px, centered) when unstyled, `disabled` dims to 0.5 opacity |
| ☐ | `<datalist>` | ❌ | child of interactive controls; not rendered; excluded (html-conformance §2B) |
| ☐ | `<fieldset>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); UA box (1px `#c0c0c0` border, radius 2px, padding 10/12px) when unstyled |
| ☐ | `<form>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); semantic block container for form chrome (no submission/interaction in video) |
| ☐ | `<input>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); static mockup by `attrs.type` — text/password (bullet-masked)/checkbox/radio/range/color/button/submit/reset/hidden, with `value`/`placeholder`/`checked`/`min`/`max` attrs |
| ☐ | `<label>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); inline text, `attrs.for` visual only |
| ☐ | `<legend>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); first child of `fieldset` straddles the top border (border cut behind it) |
| ☐ | `<meter>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); Skia gauge from `value`/`min`/`max`/`low`/`high`/`optimum` attrs — band colors optimum `#22c55e`, one band away `#f59e0b`, two `#ef4444`; `value` is animatable |
| ☐ | `<optgroup>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); grouping data carrier for `<select>` options (`label` attr), never painted standalone |
| ☐ | `<option>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); data carrier consumed by `<select>` (`selected`/`value`/`label` attrs), never painted as a standalone box |
| ☐ | `<output>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`); inline result text from `content` else `attrs.value` |
| ☐ | `<progress>` | ✅ | dedicated J2V `progress` data node (attrs-driven value), not HTML progressbar semantics |
| ☐ | `<select>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); dropdown mockup displaying the `selected` option (searched recursively in `optgroup`) + chevron |
| ☐ | `<selectedcontent>` | ❌ | child of `select`; not rendered; excluded (html-conformance §2B) |
| ☐ | `<textarea>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); static mockup showing `content`/`value`/`placeholder`, `rows`/`cols` set intrinsic size |

## 9 · Interactive Elements

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<details>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); closed shows only `<summary>` (▸), `open` attribute reveals all children (▾) |
| ☐ | `<dialog>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); closed paints nothing (display:none semantics), `open` paints the UA white box (1px black border, radius 6px, padding 16px, shadow) |
| ☐ | `<summary>` | ✅ | dedicated J2V node (`KNOWN_TAGS`); block with UA 18px padding-left, triangle reflects parent `<details>` state |

## J2V-Only Tags (no HTML counterpart)

Accepted node tags with no MDN/W3Schools element — J2V's video-native vocabulary.
Detail: `docs/reference/nodes/` (one file per category).

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<flex>` | ✅ | accepted in `KNOWN_TAGS`; matches default flex container layout (no special tag-level overrides) |
| ☐ | `<row>` | ✅ | accepted in `KNOWN_TAGS`, but no automatic `flexDirection: row` yet — set `style.flexDirection: "row"` explicitly |
| ☐ | `<grid>` | ✅ | accepted in `KNOWN_TAGS`, but no automatic `display: grid` yet — set `style.display: "grid"` explicitly |
| ☐ | `<text>` | ✅ | generic text node (HTML has no `<text>` element) |
| ☐ | `<waveform>` | ✅ | audio waveform, charts, KPI readouts, animated counters, QR codes |
| ☐ | `<chart>` | ✅ | audio waveform, charts, KPI readouts, animated counters, QR codes |
| ☐ | `<kpi>` | ✅ | audio waveform, charts, KPI readouts, animated counters, QR codes |
| ☐ | `<counter>` | ✅ | audio waveform, charts, KPI readouts, animated counters, QR codes |
| ☐ | `<qrcode>` | ✅ | audio waveform, charts, KPI readouts, animated counters, QR codes |
| ☐ | `<rich-code>` | ✅ | syntax-highlighted code blocks and terminal sessions |
| ☐ | `<terminal>` | ✅ | syntax-highlighted code blocks and terminal sessions |
| ☐ | `<typst>` | ✅ | typeset documents, 3D models, animation/shape/particle/icon/shader nodes, diagrams |
| ☐ | `<3d>` | ✅ | typeset documents, 3D models, animation/shape/particle/icon/shader nodes, diagrams |
| ☐ | `<lottie>` | ✅ | typeset documents, 3D models, animation/shape/particle/icon/shader nodes, diagrams |
| ☐ | `<shape>` | ✅ | typeset documents, 3D models, animation/shape/particle/icon/shader nodes, diagrams |
| ☐ | `<particles>` | ✅ | typeset documents, 3D models, animation/shape/particle/icon/shader nodes, diagrams |
| ☐ | `<icon>` | ✅ | typeset documents, 3D models, animation/shape/particle/icon/shader nodes, diagrams |
| ☐ | `<shader>` | ✅ | typeset documents, 3D models, animation/shape/particle/icon/shader nodes, diagrams |
| ☐ | `<diagram>` | ✅ | typeset documents, 3D models, animation/shape/particle/icon/shader nodes, diagrams |
| ☐ | `<flow>` | ✅ | typeset documents, 3D models, animation/shape/particle/icon/shader nodes, diagrams |
| ☐ | `<camera>` | ✅ | camera moves, on-screen cursor, narrator avatar, tickers, callouts, A/B compare, captions, presenter |
| ☐ | `<cursor>` | ✅ | camera moves, on-screen cursor, narrator avatar, tickers, callouts, A/B compare, captions, presenter |
| ☐ | `<narrator>` | ✅ | camera moves, on-screen cursor, narrator avatar, tickers, callouts, A/B compare, captions, presenter |
| ☐ | `<ticker>` | ✅ | camera moves, on-screen cursor, narrator avatar, tickers, callouts, A/B compare, captions, presenter |
| ☐ | `<callout>` | ✅ | camera moves, on-screen cursor, narrator avatar, tickers, callouts, A/B compare, captions, presenter |
| ☐ | `<compare>` | ✅ | camera moves, on-screen cursor, narrator avatar, tickers, callouts, A/B compare, captions, presenter |
| ☐ | `<captions>` | ✅ | camera moves, on-screen cursor, narrator avatar, tickers, callouts, A/B compare, captions, presenter |
| ☐ | `<presenter>` | ✅ | camera moves, on-screen cursor, narrator avatar, tickers, callouts, A/B compare, captions, presenter |
| ☐ | `<image>` | ⚠️ | painter-only alias of `<img>` (not in `KNOWN_TAGS`, validator warns; MDN lists `<image>` as obsolete) |
| ☐ | `<skottie>` | ⚠️ | painter-only alias of `<lottie>` (not in `KNOWN_TAGS`, validator warns) |

## How to use / maintain this checklist

1. **Planning:** ⚠️ tags are free wins to promote — adding one name to `KNOWN_TAGS` plus a
   UA-style rule (like `strong`/`em`) upgrades it from generic fallback to supported.
   ❌ rows need real node work (or are interactive/scripting concepts J2V deliberately skips).
2. **Implementing a tag:** add dedicated handling (painter/layout node), add the name to
   `KNOWN_TAGS`, document it under `docs/reference/nodes/`, then flip the row here.
3. **Re-verifying:** statuses derive from `KNOWN_TAGS` + the painter fallback on 2026-12-13;
   `docs/reference/nodes/` wins over this file on conflict.

---

*Snapshot generated 2026-12-13 from the MDN/W3Schools references above and J2V sources named in the header.*
