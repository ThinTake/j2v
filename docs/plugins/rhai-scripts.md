# Rhai Scripting for Templates and Plugins

J2V embeds [Rhai](https://github.com/rhaiscript/rhai) — a small, sandboxed,
deterministic scripting language — in three places: load-time `{{ }}`,
frame-time `={{ }}` / `onFrame`, and template helper scripts. One language,
one stdlib, three evaluation times.

## 1. The sandbox

The engine is locked down for untrusted template/script execution:

- No filesystem, network, or OS access; the `eval` function is disabled.
- Per-evaluation limits: 50,000 operations (expansion) / 10,000 per baked
  frame, call depth 32, expression depth 128 (64 in functions), 64KB
  strings, 4,096 array items, 1,024 map entries.
- Template nesting depth 16 (cycle-safe: `A -> B -> A` fails with the
  cycle path); 10,000 expanded nodes per project.
- Template/script paths cannot escape their directories.

Violations fail fast with file/line diagnostics — a bad script can never
freeze or crash the engine.

## 2. `.rhai` files vs inline scripts

| Form | Where | Purpose |
| ---- | ----- | ------- |
| Template `script` / companion `<stem>.rhai` | template dir | reusable helpers shared by that template's `{{ }}`, fragment bodies, and (via merging) its instances' evaluations |
| `inlineScript` | inside the template JSON | same as above, for small helpers without an extra file |
| Inline `{{ }}` / `={{ }}` / `onFrame` | scene nodes, template roots, fragments | one-off logic at the use site |
| `onFrame: "file:hooks/pulse.rhai"` | scene or template node | frame hook body living in a standalone file (project-dir-relative at scene level, template-dir-relative inside templates; also inside fragments) |

Companion scripts only ever define helpers — they are compiled once per
template and merged into every evaluation for that template's instances.
`onFrame` file hooks are **whole-file bodies**: the file content becomes
the hook (helpers may live in the same file — they are re-defined per
frame evaluation, which is cheap — or come from the template `script`).

**Interaction model:** `{{ }}` and fragment bodies evaluate with the
template scope (props + flattened prop names + loop vars) plus the merged
helper AST. `={{ }}` / `onFrame` evaluate at bake time with the
[node frame scope](frame-dynamics.md#3-the-per-frame-scope). Template
helpers are merged into all three (the baker inlines each template's
helper source alongside its instances' frame scripts).

## 3. Syntax rules that bite

- **Strings are double-quoted (or backticks).** Single quotes are chars:
  multi-char `'...'` is a parse error. Prefer `"..."` or `` `...` ``.
- **Backtick interpolation:** `` `translateX(${x}px)` `` — `${...}`
  inside backticks. (Do not confuse with `{{ }}`.)
- **Rhai is dynamically typed but strict:** `if` needs a real `bool`.
  A missing map key yields `()` (unit), and `if ()` is a *type error*,
  not falsy. Use `get(obj, "key", default)` or compare explicitly
  (`== true`, `== ""`):
  ```rhai
  if get(row, "highlight", false) { "2px solid #38bdf8" } else { "1px solid #334155" }
  ```
- **Integers stay integers:** JSON `250000` arrives as Rhai `INT`. All
  stdlib numerics coerce (`INT`/`FLOAT`/numeric strings), so
  `format_currency(row.score, "$", 0)` works for `1200` and `1200.5`.
  Custom `fn`s you write should do their own coercion if needed.
- **Literal braces:** `\{{` renders a literal `{{` and is never evaluated
  (e.g. shell snippets like `docker ps --format '{{.Names}}'`). Same for
  `\={{`. Unparseable `{{ ... }}` spans additionally fall back to
  literal text with a one-time `template-literal-braces` warning (legacy
  compat); genuinely broken expressions that *parse* (unknown variables,
  type errors) still fail fast.
- **Avoid `${name}` alone inside backticks when `name` is also a project
  `${variable}`** — variables are substituted into template files too.
  Write `` `${name + ""}` `` or rename instead.

## 4. Standard library reference

Formatting:

| Function | Example | Result |
| -------- | ------- | ------ |
| `format_number(v, d)` | `format_number(1234567.89, 2)` | `"1,234,567.89"` |
| `format_currency(v, sym, d)` | `format_currency(142500.5, "$", 2)` | `"$142,500.50"` |
| `format_compact(v, d)` | `format_compact(45200000, 1)` | `"45.2M"` |
| `format_percent(v, d)` | `format_percent(84.2, 1)` | `"84.2%"` |
| `format_timer(s)` | `format_timer(75)` | `"01:15"` |
| `pad_start(v, len, pad)` | `pad_start("42", 5, "0")` | `"00042"` |

Math: `lerp(a, b, t)`, `clamp(v, lo, hi)`, `remap(v, in_min, in_max,
out_min, out_max)`, `smoothstep(e0, e1, x)`, `round(x, decimals)`
(2-arg overload; 1-arg `round` is built-in), `spring(t, stiffness,
damping, mass)` (analytical under-damped step response, `0..1+`),
`noise1d(x, seed)` / `noise2d(x, y, seed)` (deterministic value noise in
`[-1, 1]`), `rand01(seed, idx)`.

Easing (parity with `j2v-animation`): `ease_in`, `ease_out`,
`ease_in_out`, `ease_out_cubic`, `ease_out_back`, `ease_out_elastic`,
`ease_out_bounce`, `cubic_bezier(x1, y1, x2, y2, t)`.

Colors: `rgba(hex, alpha)` → `"rgba(56, 189, 248, 0.5)"`,
`mix_color(a, b, t)`, `lighten(hex, amt)`, `darken(hex, amt)`.

Maps: `get(obj, key, default)` — missing keys (or `()`) yield `default`.
Builtin map helpers (`contains`, `len`, ...) are also available.

## 5. `fragment(name, vars)` and `props`

- `props` is a map of the current template's params (plus flattened
  top-level names, except Rhai keywords).
- `fragment("row_item", #{ row: row, idx: idx })` instantiates a named
  JSON fragment with merged local variables. Available inside any `{{ }}`
  while its template expands. Nested custom-tag subtrees inside fragments
  are deferred to the nested template's own expansion (own scope).
- Inside fragments, `{{ }}` in `children` arrays splices (`()` drops, a
  node inserts, an array spreads) — this is what replaces `$for`/`$if`.

## 6. Error catalog (what failures look like)

| Symptom | Cause | Fix |
| ------- | ----- | --- |
| `cannot parse expression ...` | Rhai syntax error | check quotes/braces; see rules above |
| `Function not found: foo (...)` | unknown helper/variable | define it in `script`/`inlineScript`, or fix the name |
| `Data type incorrect: () (expecting bool)` | `if` over a missing key | use `get(obj, "k", default)` |
| `Template ... missing required prop ...` | caller omitted a required prop | add it under `attrs` |
| `Unknown slot ... Did you mean ...` | slot typo or wrong template | fix the `slot` name |
| `ScriptLimitExceeded ...` | `while true`/deep recursion/huge arrays | bound the loop |
