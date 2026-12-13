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

- **104 page-building tag rows** — 31 ✅ supported · 50 ⚠️ generic fallback · 23 ❌ not rendered.
- J2V validator accepts **59** tags (`KNOWN_TAGS`): 31 HTML tags above + 28 J2V-only tags listed at the end. Painter-only aliases `image`→`img` and `skottie`→`lottie` are not in `KNOWN_TAGS` (validator warns).
- 15 inline HTML tags (`span`, `strong`, `b`, `em`, `i`, `u`, `s`, `code`, `kbd`, `mark`, `small`, `sub`, `sup`, `a`, `label`) are listed in `INLINE_TAGS` (`crates/j2v-render/src/layout_bridge.rs`) and flow inside shared SkParagraph Inline Formatting Context (IFC) runs rather than block boxes.

| § | Section | Rows | ✅ | ⚠️ | ❌ |
| :--- | :--- | ---: | ---: | ---: | ---: |
| 0 | Sectioning Root & Content Sectioning | 17 | 6 | 11 | 0 |
| 1 | Text Content | 14 | 6 | 8 | 0 |
| 2 | Inline Text Semantics | 29 | 3 | 21 | 5 |
| 3 | Image & Multimedia | 6 | 3 | 0 | 3 |
| 4 | Embedded Content | 5 | 0 | 0 | 5 |
| 5 | SVG, MathML & Canvas (Graphics) | 3 | 2 | 0 | 1 |
| 6 | Demarcating Edits | 2 | 0 | 2 | 0 |
| 7 | Table Content | 10 | 10 | 0 | 0 |
| 8 | Forms & Controls | 15 | 1 | 5 | 9 |
| 9 | Interactive Elements | 3 | 0 | 3 | 0 |

Tick = reviewed against current engine. Untick when you change a status.

## 0 · Sectioning Root & Content Sectioning

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<body>` | ⚠️ | no `<body>` node tag — a scene/project root node plays this role in J2V |
| ☐ | `<address>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<article>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<aside>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<footer>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<header>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<h1>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h2>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h3>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h4>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h5>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<h6>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<hgroup>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<main>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<nav>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<section>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<search>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |

## 1 · Text Content

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<blockquote>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<dd>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<div>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<dl>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<dt>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<figcaption>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<figure>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<hr>` | ✅ | accepted in `KNOWN_TAGS`, but no dedicated rule painting/UA height yet — style with explicit `height`/`border`/`backgroundColor` |
| ☐ | `<li>` | ✅ | accepted in `KNOWN_TAGS`, but renders as a plain container/text box (no default list marker) |
| ☐ | `<menu>` | ⚠️ | generic fallback; use `ul` (✅) for lists |
| ☐ | `<ol>` | ✅ | accepted in `KNOWN_TAGS`, but renders as a plain container (no automatic numbering/indentation) |
| ☐ | `<p>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |
| ☐ | `<pre>` | ⚠️ | generic fallback; set `whiteSpace: pre` for exact whitespace |
| ☐ | `<ul>` | ✅ | accepted in `KNOWN_TAGS`, but renders as a plain container (no automatic bullets/indentation) |

## 2 · Inline Text Semantics

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<a>` | ⚠️ | in `INLINE_TAGS` (IFC inline flow); renders its text only, `href` ignored (no links in rendered video) |
| ☐ | `<abbr>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<b>` | ⚠️ | generic fallback (in `INLINE_TAGS`), but UA default applies bold (`ua_text_defaults`) |
| ☐ | `<bdi>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<bdo>` | ⚠️ | generic fallback; set `direction` style instead |
| ☐ | `<br>` | ❌ | standalone `<br>` node renders nothing; use `"\n"` in `content`, or `<br>` markup inside rich-text content |
| ☐ | `<cite>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<code>` | ⚠️ | generic fallback (in `INLINE_TAGS`); monospace not automatic — use `fontFamily` mono or the `rich-code` node |
| ☐ | `<data>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<dfn>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<em>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA italic) |
| ☐ | `<i>` | ⚠️ | generic fallback (in `INLINE_TAGS`), but UA default applies italic (`ua_text_defaults`) |
| ☐ | `<kbd>` | ⚠️ | generic fallback (in `INLINE_TAGS`); monospace not automatic |
| ☐ | `<mark>` | ⚠️ | generic fallback (in `INLINE_TAGS`); highlight background not automatic — set `backgroundColor` on a span |
| ☐ | `<q>` | ⚠️ | generic fallback; no quotation marks added (CSS `quotes` ❌) |
| ☐ | `<rp>` | ❌ | no ruby layout; renders as plain separate text |
| ☐ | `<rt>` | ❌ | no ruby layout; renders as plain separate text |
| ☐ | `<ruby>` | ❌ | no ruby layout (CSS `ruby-*` ❌); base text renders as plain text |
| ☐ | `<s>` | ⚠️ | generic fallback (in `INLINE_TAGS`); strikethrough not automatic — set `textDecoration: line-through` |
| ☐ | `<samp>` | ⚠️ | generic fallback; monospace not automatic |
| ☐ | `<small>` | ⚠️ | generic fallback (in `INLINE_TAGS`); smaller size not automatic — set `fontSize` |
| ☐ | `<span>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`) |
| ☐ | `<strong>` | ✅ | dedicated J2V node (`KNOWN_TAGS`, in `INLINE_TAGS`, UA bold) |
| ☐ | `<sub>` | ⚠️ | generic fallback (in `INLINE_TAGS`); auto baseline shift (`-0.33 * fontSize`) inside IFC runs (`layout_bridge.rs`), manual `baselineShift` needed when standalone |
| ☐ | `<sup>` | ⚠️ | generic fallback (in `INLINE_TAGS`); auto baseline shift (`+0.33 * fontSize`) inside IFC runs (`layout_bridge.rs`), manual `baselineShift` needed when standalone |
| ☐ | `<time>` | ⚠️ | generic fallback: renders `content` as plain text or children as a plain box; tag semantics/attrs ignored, validator warns “unknown tag” |
| ☐ | `<u>` | ⚠️ | generic fallback (in `INLINE_TAGS`); underline not automatic — set `textDecoration: underline` |
| ☐ | `<var>` | ⚠️ | generic fallback; italic not automatic |
| ☐ | `<wbr>` | ❌ | soft break opportunity not exposed; word breaking via `overflowWrap` style |

## 3 · Image & Multimedia

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<area>` | ❌ | image maps are pointer interaction; not rendered |
| ☐ | `<audio>` | ✅ | dedicated node; see also J2V-only `waveform` |
| ☐ | `<img>` | ✅ | dedicated node (`attrs.src`); tag `image` is a supported alias |
| ☐ | `<map>` | ❌ | image maps are pointer interaction; not rendered |
| ☐ | `<track>` | ❌ | subtitle tracks are a media-player concept; use J2V `captions` node instead |
| ☐ | `<video>` | ✅ | dedicated J2V node (`KNOWN_TAGS`) |

## 4 · Embedded Content

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<embed>` | ❌ | external plugin content not embedded; use `img`/`video`/`svg` nodes |
| ☐ | `<iframe>` | ❌ | no nested browsing context; use `video`/`img`/`svg` nodes (or `shader`) |
| ☐ | `<object>` | ❌ | external resource embedding unsupported; use `img`/`video`/`svg` nodes |
| ☐ | `<picture>` | ❌ | responsive source selection unsupported; pick one `img` node per scene design |
| ☐ | `<source>` | ❌ | child selector only; media nodes take `src` attrs directly |

## 5 · SVG, MathML & Canvas (Graphics)

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<svg>` | ✅ | dedicated `<svg>` node: SVG document + SMIL animation (see docs/plans/svg-smil-animation.md) |
| ☐ | `<math>` | ✅ | dedicated `math` node (RaTeX/LaTeX via optional plugin; `typst` node also available) |
| ☐ | `<canvas>` | ❌ | requires scripting API; use `shader`/`shape`/`svg`/`3d` nodes instead |

## 6 · Demarcating Edits

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<del>` | ⚠️ | generic fallback; deletion styling/semantics ignored |
| ☐ | `<ins>` | ⚠️ | generic fallback; insertion styling/semantics ignored |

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
| ☐ | `<button>` | ⚠️ | generic fallback: renders `content` as plain text; build button visuals with a styled `div` |
| ☐ | `<datalist>` | ❌ | child of interactive controls; not rendered |
| ☐ | `<fieldset>` | ⚠️ | generic fallback container |
| ☐ | `<form>` | ⚠️ | generic fallback container; no submission/interaction |
| ☐ | `<input>` | ❌ | interactive control; renders nothing — mock form fields with styled `div`/`text` nodes |
| ☐ | `<label>` | ⚠️ | in `INLINE_TAGS` (IFC inline flow) and painter renders `label` content as text; not in `KNOWN_TAGS` (validator warns) |
| ☐ | `<legend>` | ⚠️ | generic fallback; renders as plain text/box |
| ☐ | `<meter>` | ❌ | use the J2V `progress` node (✅) for gauges/bars |
| ☐ | `<optgroup>` | ❌ | child of `select`; not rendered |
| ☐ | `<option>` | ❌ | child of `select`; not rendered |
| ☐ | `<output>` | ❌ | form result container; not rendered — display results with `text`/`counter` nodes |
| ☐ | `<progress>` | ✅ | dedicated J2V `progress` data node (attrs-driven value), not HTML progressbar semantics |
| ☐ | `<select>` | ❌ | interactive control; renders nothing — mock dropdowns with styled nodes |
| ☐ | `<selectedcontent>` | ❌ | child of `select`; not rendered |
| ☐ | `<textarea>` | ❌ | interactive control; renders nothing — use `text`/`rich-code` nodes for sample text |

## 9 · Interactive Elements

| ☐ | Tag | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<details>` | ⚠️ | generic fallback: children always rendered (no disclosure toggle in video) |
| ☐ | `<dialog>` | ⚠️ | generic fallback box; no modal/top-layer behavior |
| ☐ | `<summary>` | ⚠️ | generic fallback text; no toggle behavior |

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
