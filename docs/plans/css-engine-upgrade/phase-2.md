# Phase 2: Full Selectors Level 4 via `parcel_selectors`

**Prerequisites:** Phase 1 complete and green.  
**Goal:** Replace J2V's minimal custom selector parser/matcher (`crates/j2v-css/src/selector.rs`, which currently drops any selector containing `:`, `[`, `+`, or `~`) with Servo's `parcel_selectors 0.28.3` engine — **already present in `Cargo.lock`** as a transitive dependency of `lightningcss 1.0.0-alpha.72`.

**Capabilities Unlocked:**
- Combinators: descendant (`A B`), child (`A > B`), adjacent sibling (`A + B`), general sibling (`A ~ B`)
- Structural pseudo-classes: `:root`, `:empty`, `:first-child`, `:last-child`, `:only-child`, `:nth-child(An+B)`, `:nth-last-child(An+B)`, `:first-of-type`, `:last-of-type`, `:only-of-type`, `:nth-of-type(An+B)`, `:nth-last-of-type(An+B)`
- Functional pseudo-classes: `:not(...)`, `:is(...)`, `:where(...)` (with exact zero-specificity semantics for `:where()`)
- Attribute selectors: `[attr]`, `[attr=val]`, `[attr~=val]`, `[attr|=val]`, `[attr^=val]`, `[attr$=val]`, `[attr*=val]`, plus `i`/`s` case flags — including J2V's `Node.role`, `Node.surface`, `Node.id`, `attrs.class`, and `attrs.*`

---

## 1. Files to Modify / Create

| File | Action | Purpose |
| :--- | :--- | :--- |
| `Cargo.toml` | Modify | Promote `parcel_selectors = "0.28.3"` to `[workspace.dependencies]` (matches exact version in `Cargo.lock` line 4124 — zero new lockfile entries!). |
| `crates/j2v-css/Cargo.toml` | Modify | Add `parcel_selectors.workspace = true` and `cssparser.workspace = true`. |
| `crates/j2v-css/src/dom.rs` | **Create** | Immutable flat `DomArena` + `DomElement<'a>` implementing `parcel_selectors::tree::Element<'i, Impl = lightningcss::selector::Selectors>`. |
| `crates/j2v-css/src/selector.rs` | Modify | Replace custom string parser with `lightningcss::selector::SelectorList` parsing, diagnostic filtering for interactive/pseudo-element selectors, and `CompiledSelector { raw: String, specificity: u32 }`. |
| `crates/j2v-css/src/stylesheet.rs` | Modify | Store `Vec<CompiledSelector>` on `CompiledRule`. |
| `crates/j2v-css/src/cascade.rs` | Modify | Two-pass cascade: Pass 1 builds `DomArena` and evaluates `parcel_selectors::matching::matches_selector` with `NthIndexCache`; Pass 2 applies matched normal & `!important` styles to `&mut [Node]`. |
| `crates/j2v-css/src/lib.rs` | Modify | Declare `pub mod dom;`. |

---

## 2. Critical Design Rule: Zero Lifetime Friction

`lightningcss::selector::SelectorList<'i>` borrows `'i` from its input `&'i str`. Because `CompiledSheet` must be `'static` (e.g. `static BUILTIN_ANIMATION_SHEET: OnceLock<CompiledSheet>`), **do NOT store `SelectorList<'i>` inside `CompiledRule`**.

Instead:
1. At compile time (`compile_stylesheets_with_context`), parse selectors with `lightningcss`, inspect each `Selector<'_>` in `SelectorList.0`:
   - Reject selectors containing unsupported pseudo-elements (`::before`, `::after`, `::first-line`, `::first-letter`, etc.) or interactive-only pseudo-classes (`:hover`, `:focus`, `:focus-visible`, `:focus-within`, `:active`, `:visited`, `:checked`, `:disabled`, `:enabled`, `:target`) with a clear `CssDiagnostic` warning so authors know why those rules do not match in offline video rendering.
   - Keep every valid selector as:
     ```rust
     #[derive(Debug, Clone, PartialEq, Eq)]
     pub struct CompiledSelector {
         /// Canonical CSS representation of one selector (no top-level commas).
         pub raw: String,
         /// Exact packed specificity from `parcel_selectors::parser::Selector::specificity()`.
         pub specificity: u32,
     }
     ```
2. At cascade time (`apply_sheets_to_nodes(nodes: &mut [Node], sheet: &CompiledSheet)`), parse each `CompiledSelector.raw` once into a local `Vec<lightningcss::selector::Selector<'_>>` borrowing `&'s str` from `sheet` for the duration of the cascade call!
   - Use `lightningcss::traits::ParseWithOptions::parse_string_with_options(&sel.raw, ParserOptions::default())` to produce `SelectorList<'_>`.
   - This requires **zero `unsafe`**, **zero self-referential crates**, and **zero `static-self` dependency**.

---

## 3. Step-by-Step Implementation Instructions

### Step 2.1 — Workspace Dependencies
1. Edit root `/workspace/j2v/Cargo.toml` under `[workspace.dependencies]`:
   ```toml
   parcel_selectors = "0.28.3"
   ```
2. Edit `/workspace/j2v/crates/j2v-css/Cargo.toml`:
   ```toml
   [dependencies]
   j2v-types.workspace = true
   serde_json.workspace = true
   lightningcss.workspace = true
   parcel_selectors.workspace = true
   cssparser.workspace = true
   ```
3. Run `cargo check -p j2v-css --locked` right away to prove `Cargo.lock` did NOT change.

### Step 2.2 — Build `crates/j2v-css/src/dom.rs`

1. Define the flat node arena:
   ```rust
   use std::collections::HashMap;
   use j2v_types::node::Node;
   use lightningcss::selector::{PseudoClass, PseudoElement, Selectors};
   use parcel_selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
   use parcel_selectors::context::MatchingContext;
   use parcel_selectors::matching::ElementSelectorFlags;
   use parcel_selectors::tree::{Element, OpaqueElement};

   #[derive(Debug)]
   pub struct DomNodeData {
       pub tag: String, // ASCII lowercase
       pub id: Option<String>,
       pub classes: Vec<String>,
       /// Stringified attributes (lowercase keys) for `[attr]` matching.
       pub attrs: HashMap<String, String>,
       pub is_empty: bool,
       pub parent: Option<usize>,
       pub prev_sibling: Option<usize>,
       pub next_sibling: Option<usize>,
   }

   #[derive(Debug, Default)]
   pub struct DomArena {
       pub nodes: Vec<DomNodeData>,
   }
   ```
2. Implement `DomArena::from_nodes(roots: &[Node]) -> Self`:
   - Traverse `roots` recursively in exact pre-order DFS (matching the exact order Pass 2 will walk `&mut [Node]`).
   - For each sibling slice `slice: &[Node]` with `parent: Option<usize>`:
     - Track `prev_idx: Option<usize> = None`.
     - For each `node` in `slice`:
       - `let idx = arena.nodes.len();`
       - Link `prev_sibling: prev_idx` and if `let Some(p) = prev_idx { arena.nodes[p].next_sibling = Some(idx); }`.
       - Populate `classes = crate::selector::node_classes(&node.attrs)`.
       - Populate `attrs`:
         - For every `(k, v)` in `&node.attrs`, stringify scalars (`String` → clone, `Bool`/`Number` → `v.to_string()`, skip `Object`/`Array` except `"class"`/`"className"` joined by spaces). Store under lowercase key `k.to_ascii_lowercase()`.
         - Also insert `"id"` if `node.id` is `Some`, `"role"` if `node.role` is `Some`, `"surface"` if `node.surface` is `Some`, `"slot"` if `node.slot` is `Some`, and `"class"` as `classes.join(" ")` if non-empty.
       - Compute `is_empty`: `node.children.is_empty() && node.content.as_deref().map_or(true, |c| c.is_empty())`.
       - Push `DomNodeData`.
       - Recurse on `&node.children` with `Some(idx)`.
       - Update `prev_idx = Some(idx)`.
3. Implement `DomElement<'a>` (`#[derive(Clone, Copy, Debug)] pub struct DomElement<'a> { pub arena: &'a DomArena, pub index: usize }`) and `impl<'i, 'a> Element<'i> for DomElement<'a>`:
   - `type Impl = Selectors;`
   - `opaque(&self)` → `OpaqueElement::new(&self.arena.nodes[self.index])`
   - `parent_element(&self)` → `self.data().parent.map(|i| DomElement { arena: self.arena, index: i })`
   - `parent_node_is_shadow_root(&self)` → `false`
   - `containing_shadow_host(&self)` → `None`
   - `is_pseudo_element(&self)` → `false`
   - `prev_sibling_element(&self)` → `self.data().prev_sibling.map(|i| DomElement { arena: self.arena, index: i })`
   - `next_sibling_element(&self)` → `self.data().next_sibling.map(|i| DomElement { arena: self.arena, index: i })`
   - `is_html_element_in_html_document(&self)` → `true`
   - `has_local_name(&self, local_name: &lightningcss::values::ident::Ident<'i>)` → `self.data().tag.eq_ignore_ascii_case(local_name.as_ref())`
   - `has_namespace(&self, ns: &lightningcss::values::string::CowArcStr<'i>)` → `ns.as_ref().is_empty()`
   - `is_same_type(&self, other: &Self)` → `self.data().tag == other.data().tag`
   - `attr_matches(&self, ns, local_name, operation)`:
     ```rust
     let ns_ok = match ns {
         NamespaceConstraint::Any => true,
         NamespaceConstraint::Specific(url) => url.as_ref().is_empty(),
     };
     if !ns_ok {
         return false;
     }
     let key = local_name.as_ref().to_ascii_lowercase();
     match self.data().attrs.get(&key) {
         Some(val) => operation.eval_str(val),
         None => false,
     }
     ```
   - `match_non_ts_pseudo_class`:
     ```rust
     match pc {
         PseudoClass::Root => self.is_root(),
         PseudoClass::Empty => self.is_empty(),
         PseudoClass::Dir { direction } => {
             let want = match direction {
                 lightningcss::selector::Direction::Ltr => "ltr",
                 lightningcss::selector::Direction::Rtl => "rtl",
             };
             self.data()
                 .attrs
                 .get("dir")
                 .is_some_and(|v| v.eq_ignore_ascii_case(want))
         }
         _ => false,
     }
     ```
   - `match_pseudo_element(&self, _pe, _ctx)` → `false`
   - `is_link(&self)` → `self.data().tag == "a" && self.data().attrs.contains_key("href")`
   - `is_html_slot_element(&self)` → `self.data().tag == "slot"`
   - `has_id(&self, id, case_sensitivity)` → `self.data().id.as_deref().is_some_and(|v| case_sensitivity.eq(v.as_bytes(), id.as_ref().as_bytes()))`
   - `has_class(&self, name, case_sensitivity)` → `self.data().classes.iter().any(|c| case_sensitivity.eq(c.as_bytes(), name.as_ref().as_bytes()))`
   - `imported_part(&self, _)` → `None`
   - `is_part(&self, _)` → `false`
   - `is_empty(&self)` → `self.data().is_empty`
   - `is_root(&self)` → `self.data().parent.is_none()`

   **Pitfall Check:** Notice `is_root(&self)` returns `true` for top-level scene nodes (`parent.is_none()`). Also check Phase 3's `:root { --var: ...; }` behavior: top-level scene nodes match `:root`, AND Phase 3 will additionally seed root custom properties from `:root` rules onto the scene root scope so even if a scene has multiple sibling roots, `:root` variables inherit into every top-level node and their descendants.

### Step 2.3 — Update `crates/j2v-css/src/selector.rs`

1. Replace `Compound`, `Combinator`, `ParsedSelector`, `parse_single`, `parse_compound`, `matches_with_ancestors` with:
   ```rust
   #[derive(Debug, Clone, PartialEq, Eq)]
   pub struct CompiledSelector {
       pub raw: String,
       pub specificity: u32,
   }
   ```
2. Implement `pub fn compile_selector_list_str(s: &str) -> (Vec<CompiledSelector>, Vec<String>)`:
   - Parse via `lightningcss::selector::SelectorList::parse_string_with_options(s, ParserOptions::default())`.
   - On `Err(_)`: push warning `"unparsable selector skipped: '{s}'"`.
   - On `Ok(list)`: call `compile_selector_list(&list)`.
3. Implement `pub fn compile_selector_list(list: &lightningcss::selector::SelectorList<'_>) -> (Vec<CompiledSelector>, Vec<String>)`:
   - For each `sel` in `&list.0`:
     - Serialize `sel` to `raw: String` using `lightningcss::printer::Printer`.
     - Inspect components (`sel.iter_raw_match_order()`) for:
       - `Component::PseudoElement(_)` → push diagnostic `"unsupported pseudo-element selector skipped: '{raw}'"` and skip.
       - `Component::NonTSPseudoClass(pc)` where `!matches!(pc, PseudoClass::Root | PseudoClass::Empty | PseudoClass::Dir { .. })` → push diagnostic `"unsupported interactive/dynamic pseudo-class skipped: '{raw}'"` and skip.
       - Recursively check nested selector lists inside `Component::Negation(sels)`, `Component::Is(sels)`, `Component::Where(sels)`.
     - Otherwise push `CompiledSelector { raw, specificity: sel.specificity() }`.
4. Keep `pub fn node_classes(attrs: &HashMap<String, serde_json::Value>) -> Vec<String>` intact.

### Step 2.4 — Two-Pass Matching in `crates/j2v-css/src/cascade.rs`

1. In `apply_sheets_to_nodes(nodes: &mut [Node], sheet: &CompiledSheet)`:
   - Early return if `sheet.rules.is_empty() || nodes.is_empty()`.
   - Pre-parse all selectors in `sheet.rules` once into a local `Vec<Vec<(lightningcss::selector::Selector<'_>, u32)>>` (borrowing `&'s str` from `sheet`).
   - Build `let arena = DomArena::from_nodes(nodes);`.
   - Allocate `let mut nth_cache = parcel_selectors::NthIndexCache::default();`.
   - Allocate `let mut resolved: Vec<Option<(Style, Style)>> = Vec::with_capacity(arena.nodes.len());`.
   - For `idx in 0..arena.nodes.len()`:
     - `let el = DomElement { arena: &arena, index: idx };`
     - Create `MatchingContext::new(MatchingMode::Normal, None, Some(&mut nth_cache), QuirksMode::NoQuirks)`.
     - For each `(rule, parsed_sels)` in `sheet.rules.iter().zip(&compiled_selectors)`:
       - Find max `specificity` among selectors where `parcel_selectors::matching::matches_selector(sel, 0, None, &el, &mut ctx, &mut |_, _| {})` is `true`.
       - Record match if any.
     - Sort normal and `!important` matches using Phase 1's `@layer` + `specificity` + `order` comparator.
     - Store `Some((normal_overlay, imp_overlay))` or `None` in `resolved[idx]`.
   - Pass 2: walk `nodes: &mut [Node]` in exact pre-order DFS with `let mut cursor = 0usize;`:
     - Apply `resolved[cursor]` (normal via `fill_missing`, important via `merge_overlay`), increment `cursor`, recurse on `&mut node.children`.
     - `debug_assert_eq!(cursor, arena.nodes.len());`.

2. Check `crates/j2v-cli/src/commands/validate.rs` line ~230: it reads `rule.selectors.first().map(|s| s.raw.as_str())`. Because `CompiledSelector` still has `pub raw: String`, `validate.rs` compiles without modification!

---

## 3. Unit Tests to Add

Add comprehensive tests in `crates/j2v-css/src/cascade.rs`:
1. `nth_child_and_first_last_only_child`: 4 sibling `div`s under a parent — verify `:first-child`, `:last-child`, `:nth-child(2n)`, `:nth-child(odd)`, `:nth-last-child(2)`.
2. `nth_of_type_distinguishes_tags`: mix `h1` and `p` siblings — verify `p:nth-of-type(2)` hits the second `p`, not the second child.
3. `sibling_combinators_adjacent_and_general`: verify `.lead + p` only hits the immediately following `p`, while `.lead ~ p` hits all subsequent `p` siblings.
4. `attribute_selectors_all_operators_and_j2v_fields`: test `[data-tier]`, `[data-tier="pro"]`, `[data-tier^="p"]`, `[data-tier$="o"]`, `[data-tier*="r"]`, `[data-tags~="fast"]`, `[role="headline"]`, `[surface="dark"]`.
5. `functional_pseudo_classes_not_is_where_specificity`:
   - `:not(.muted)` skips muted nodes.
   - `:is(#hero, .card)` takes highest specificity `(1, 0, 0)` when matching `#hero` or even `.card` (per Selectors 4!).
   - `:where(#hero.card)` has `0` specificity and loses to plain `div`.
6. `empty_and_root_pseudo_classes`: empty node matches `:empty`; node with `content: Some("hi")` or non-empty `children` does NOT match `:empty`.
7. `unsupported_pseudo_element_and_hover_emit_diagnostic_and_never_match`: `.card:hover` and `.card::before` emit warnings and do not apply styles.

---

## 4. Verification Gate (Must Pass Before Phase 3)

```bash
cargo check --workspace --locked
cargo test -p j2v-css
cargo test -p j2v-timeline
cargo test -p j2v-cli
```
