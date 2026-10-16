# CSS Style Coverage — Gap Analysis & Implementation Plan

**Date:** 2026-10-16
**Baseline:** `a19b391` + in-flight working-tree changes (`table_node.rs`, table styles)
**Companion:** `rust-plan/reports/COMPATIBILITY-AUDIT-v3.md`
**Nature:** plan only. No source files were modified in producing this document.

---

## 1. The short answer

**By the measure of what actually appears in this repository, CSS style support is done.**

| Metric | Value |
|---|---|
| `Style` struct fields | 132 |
| Distinct style properties used across all project files | 125 |
| Declaration-weighted coverage | **11 846 / 11 852 = 99.95 %** |
| Properties used in the repo that are still unsupported | **`boxSizing` only** (6 declarations) |

Across three audits the coverage has moved 99.1 % → 99.92 % → 99.95 %. The remaining 6
declarations are `boxSizing`, which Taffy handles natively and needs only a mapper (Tier 0 below).

But "used in this repo" is not the same as "usable." The TypeScript engine paints through a real
DOM (`packages/core/src/renderer/scene.ts:18`), so it inherits the entire CSS specification. The
Rust engine hand-implements a 132-field subset. The real gap is everything a careful author —
or an LLM — *could* plausibly write but hasn't written yet.

This plan covers that gap, prioritised by how likely an LLM is to emit each property.

---

## 2. Already landed since the v3 audit (in-flight, uncommitted)

These close findings from `COMPATIBILITY-AUDIT-v3.md` §3:

| Landed | Closes |
|---|---|
| `table_node.rs` (2 508 lines), dispatched at `painter.rs:1027` | v3 §3.1 — tables had no layout |
| `borderCollapse`, `borderSpacing`, `tableLayout`, `captionSide` | `borderCollapse` — one of two unsupported repo properties |
| `verticalAlign` + `<sub>` / `<sup>` inline handling (`text.rs:946,975-978`) | Content-parity gap flagged in discussion |
| `padding` → `BoxEdges` with shorthand-aware `Deserialize` (`values.rs:192`) | Enables `padding: "18px 24px"` as well as per-side objects |

`BoxEdges` normalises a CSS shorthand string into a 1-to-4 token list before parsing, so existing
`"16px"` / `"10px 20px"` declarations remain backward compatible. No migration needed.

---

## 3. Prioritised work

### Tier 0 — repo-visible gap (1 item, ~1 day)

| Property | Detail |
|---|---|
| `boxSizing` | Taffy 0.7.7 has a native `box_sizing` field (`taffy/src/style/`), currently unmapped in `converter.rs`. Map `content-box` → `BoxSizing::ContentBox`, `border-box` → `BorderBox`, default `BorderBox`. **Zero new parsing.** |

This is the only property this repository actually exercises and cannot render. Do it first
because it is nearly free.

---

### Tier 1 — high-value, an LLM will plausibly write these (~1 week)

Ranked by expected frequency of appearance in generated j2v JSON.

| # | Property | Where it lands | Notes |
|---|---|---|---|
| 1 | `visibility` | `painter.rs` paint gate | `hidden` / `visible` / `collapse`. The layout-preserving hide — `display: none` currently *collapses layout*, which is wrong for staged reveals. Cheapest high-value win: one early-return in `paint_node`. |
| 2 | `order` | `layout_bridge.rs` + `painter.rs` | **Not in Taffy 0.7.7.** Must be applied by sorting children *before* handing them to Taffy, and mirrored in `get_sorted_children` so paint order matches. Flexbox reordering without touching tree order — very common in generated layouts. |
| 3 | `inset` shorthand | `converter.rs` | Taffy has native `inset`. `top`/`right`/`bottom`/`left` are used 9× already; the shorthand an LLM is most likely to write is dropped. 1-to-4 token split, sides still win. |
| 4 | `justifyItems` / `justifySelf` | `converter.rs` | Taffy has both natively. Container alignment (`justifyContent`, `alignItems`) is supported; grid *item* alignment is not. |
| 5 | `placeItems` / `placeContent` | `converter.rs` | Shorthands for the above. |
| 6 | `overflowWrap` / `wordBreak` | `text.rs` → SkParagraph | Long unbroken strings (URLs, CJK — and the Noto SC/TC/JP/KR fallback chain is already bundled) overflow instead of breaking. |
| 7 | `objectPosition` | `painter.rs` image/video/lottie/svg branches | `objectFit` is supported so cropping already works; focal-point control does not. |
| 8 | `overflowX` / `overflowY` | `painter.rs` clip | Only the combined `overflow` exists. |
| 9 | `font` shorthand | `style.rs` + `text.rs` | `font: italic bold 16px/1.5 sans` fails while all four longhands work. Needs a `deserialize_with` that expands into `fontStyle` / `fontWeight` / `fontSize` / `lineHeight` / `fontFamily`. |

**Sequencing note.** Items 3, 4, 5 are pure `converter.rs` mapper additions against Taffy fields
that already exist — roughly a day for all three, with no new rendering logic. Items 1, 6, 7, 8,
9 are each self-contained. Item 2 is the only one with a design decision (how to order children
for layout without Taffy support) and should be scheduled separately.

---

### Tier 2 — coherent medium-value groups

#### Logical properties (RTL coherence)

`direction: rtl` is supported, but there is no logical-property vocabulary. Either ship the whole
family or none — a partial set is more confusing than none.

| Group | Properties |
|---|---|
| Margin | `marginInline`, `marginInlineStart`, `marginInlineEnd`, `marginBlock`, `marginBlockStart`, `marginBlockEnd` |
| Padding | `paddingInline`, `paddingBlock`, `paddingInlineStart`, `paddingInlineEnd`, `paddingBlockStart`, `paddingBlockEnd` |
| Inset | `insetInline`, `insetInlineStart`, `insetInlineEnd`, `insetBlock`, `insetBlockStart`, `insetBlockEnd` |
| Border radius | `borderStartStartRadius`, `borderStartEndRadius`, `borderEndStartRadius`, `borderEndEndRadius` |

Note `padding` already became `BoxEdges` for table support — logical padding slots into that type
cleanly rather than needing new parsing.

#### Paragraph-level typography

Each is a few lines against the existing SkParagraph path:

| Property | Notes |
|---|---|
| `textIndent` | Not present. First-line indent. |
| `textAlignLast` | Not present. `justify` exists but last-line alignment does not. |
| `fontVariantCaps` | `small-caps` / `all-small-caps`. Sits beside the existing `fontVariantNumeric` OpenType handling — map to an `add_font_feature` tag. |

---

### Tier 3 — explicitly out of scope

Recommended *against*, with reasons:

| Property | Why not |
|---|---|
| `float` / `clear` | Legacy. Flex/grid cover every use case that matters for generated video. |
| `position: fixed` / `sticky` | Meaningless in a fixed-duration render with no viewport or scroll. |
| Scroll properties | No scroll containers in a video timeline. |
| `pointer-events` / `user-select` / `cursor` CSS | No interactivity. (`<cursor>` is a node, and is implemented.) |
| Container queries | Overkill without scroll/viewport semantics. |
| `border-image` | Skia support is partial; low value at video resolutions. |
| `writing-mode: vertical` / `text-combine-upright` | SkParagraph vertical support is uncertain — likely a research spike, not a feature. |
| `columns` / `column-count` | Multi-column text has no strong video use case and is expensive to lay out. |

---

## 4. The higher-leverage recommendation

**Do not chase the specification. Add unknown-property warnings.**

Every property in Tiers 1–2 is a bet on what an author might write. The bet will always be partly
wrong, and the failure mode is silent: an unknown key in `style` is dropped by serde (the struct
has no `#[serde(deny_unknown_fields)]`), so the node renders with default styling and no
diagnostic. That is the same defect class as the dead keyframes, no-op presets and degradable
easings found in audits v1 and v2 — all silent, all fixed by explicit work rather than by
guessing.

A single deserialisation hook that collects unrecognised `style` keys and emits them as warnings
would:

- make every future Tier-1/Tier-2 omission self-reporting instead of invisible;
- give a real usage signal for which properties to implement next, instead of a guess;
- cost roughly a day, against roughly a week for all of Tier 1.

This belongs with the schema validator (`COMPATIBILITY-AUDIT-v3.md` §3.2, still absent) — both
are "tell the author when the engine cannot honour what they wrote."

**Suggested order:** Tier 0 → unknown-style-property warnings → Tier 1 items 3/4/5 (free Taffy
mappers) → Tier 1 remainder → validator → Tier 2 as usage justifies.

---

## 5. Verification

Style work is unusually amenable to differential testing, since the TS engine is the oracle.

| Check | Method |
|---|---|
| Per-property render | One-property project per item, rendered on both engines, pixel-diffed |
| Layout properties | Assert Taffy output (bounds) rather than pixels — `showcase-mega.json` already covers 212 `position: absolute` cases |
| Regression | Full suite must stay at 250 passed / 0 failed / 0 warnings |
| Real-world corpus | Re-run the repo census (§1) after each batch; coverage must not regress below 99.95 % |
| `padding` back-compat | Confirm `"16px"`, `"10px 20px"` and per-side objects all still parse after the `BoxEdges` change |

Performance is the one thing to watch. The audit baseline is ~7.7 fps on `showcase-mega.json` and
~15 fps on `showcase.json`; use the **interleaved A/B method** recorded in
`COMPATIBILITY-AUDIT-v3.md` §5.1 rather than sequential runs — this host varies by more than 2×
under load and produced a false 50 % regression reading in v3.

---

## Appendix — Verification commands

```bash
# Current coverage census
#   parse all Style fields from style.rs, walk every project JSON in the repo

# Confirm taffy-native fields available in 0.7.7
T=$(find /root/.cargo/registry/src -maxdepth 2 -type d -name "taffy-0.7.7" | head -1)
grep -rhoE "pub [a-z_]+:" $T/src/style/ | sort -u
#   -> confirms inset, justify_items, justify_self, box_sizing exist;
#      `order` does NOT (requires child pre-sorting)

# Confirm what converter.rs already maps
grep -c "inset\|justify_items\|justify_self\|box_sizing" rust/crates/j2v-layout/src/converter.rs

# Regression suite
cd rust && cargo test          # 250 passed expected
cargo build --release          # 0 warnings expected
```