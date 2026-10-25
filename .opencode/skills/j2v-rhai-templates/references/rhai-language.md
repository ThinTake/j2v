# Rhai 1.27 Language Reference for J2V (Embedded, Self-Contained)

J2V embeds Rhai 1.27 (`Engine::new()` defaults, `eval` disabled, `sync+serde`
features). This is the complete syntax you may use inside `{{ }}`, `={{ }}`,
`inlineScript`, companion `.rhai`, and `file:` hooks. Do not use anything not
listed here plus `references/j2v-stdlib.md`.

## Variables

- Declare with `let`. Type is dynamic. `let x;` defaults to `()` (unit/nothing).
- Names: ASCII letters, digits, `_`; must contain a letter; first non-`_`
  char must be a letter. Case-sensitive. Cannot be a keyword.
  Valid: `c3po`, `_r2d2_`, `phase_offset`. Invalid: `3abc`, `_1`, `_`.
- `let` is block-local; inner `let x` shadows outer.
- External J2V scope vars (`props`, `t`, `state`, ...) are pre-pushed — use them
  without declaring. `is_def_var("x")` tests existence.

```rhai
let x = 42;
let msg = "hello";
let list = [1, 2, 3];
x += 8;           // 50
```

No strict-variables mode surprises: undefined vars error at runtime. Always
`let`-declare locals before use.

Assignment ops: `= += -= *= /= %= **= <<= >>= &= |= ^=`. Comparison: `== !=`
`> < >= <=`. Logic: `! && ||` plus `??` (null-coalescing: `a ?? b`).

## Types and `type_of()`

| Rhai value | `type_of()` | Notes for J2V |
| :--- | :--- | :--- |
| `42` INT | `"i64"` (J2V JSON ints arrive as INT) | `10/4==2` integer division |
| `42.5` FLOAT | `"f64"` | Use for motion math |
| `true/false` | `"bool"` | Only valid `if`/`while` condition type |
| `"hi"` or `` `hi ${x}` `` | `"string"` (immutable UTF-8) | See Strings |
| `'A'` | `"char"` | Single char only |
| `[1,2]` | `"array"` | See Arrays |
| `#{a:1}` | `"map"` | See Maps |
| `0..10`, `0..=10` | `"range"`, `"range="` | Loop bounds |
| `()` | `"()"` | Nothing; `to_string()` is `""` |

Check before math on JSON data:

```rhai
fn to_num(v) {
  if type_of(v) == "FLOAT" { v }
  else if type_of(v) == "INT" { v.to_float() }
  else if type_of(v) == "string" { v.to_float() }
  else { 0.0 }
}
```

Built-in conversions: `to_int()`, `to_float()`, `to_string()`, `to_debug()`.

## Strings

| Form | Syntax | Interpolation | Escapes |
| :--- | :--- | :--- | :--- |
| Normal | `"hi \"q\" \n"` | No | `\n \r \t \\ \" \' \xHH \uHHHH \UHHHHHHHH` |
| Backtick | `` `x=${x}px` `` | Yes, `${expr}` | No escapes |
| Raw | `#"C:\a\b"#`, `###"..."###` | No | None verbatim |

- Build with `+`: `"a"+"b"`, `` `v=${x}` ``.
- Index: `s[0]`, `s[-1]` (char). Slice: `s[0..3]`, `s[0..=2]`.
  Modifiable: `s[0]='H'; s[0..2]="ab";`
- Iterate chars: `for ch in s { ... }`.
- Test substring: `"avi" in s`, `s.contains("avi")`.
- Common methods: `len()`, `is_empty()`, `contains(sub)`, `starts_with(s)`,
  `ends_with(s)`, `trim()`, `to_upper()`, `to_lower()`, `split(sep)`,
  `replace(from,to)`, `index_of(sub)`, `pad(...)`, `trim()`.
- Length is char count (slow on huge strings — keep < 64KB).

J2V pitfall: single-quote multi-char is an error. Always `let mode = "active";`
never `let mode = 'active';`.

## Arrays

Literal: `[1, 2, 3,]` (trailing comma OK). Elements are Dynamic, mixed types OK.
Index `a[0]`, `a[-1]` (from end). Out-of-bounds read errors — guard with `len`.

```rhai
let a = [1, 2, 3];
a.push(4); a += 5;         // [1,2,3,4,5]
a.pop(); a.shift();        // remove last / first
a.insert(0, 99);
a.remove(1);
a.len(); a.len; a.is_empty();
42 in a; a.contains(42); a.index_of(42);
a.reverse(); a.clear(); a.sort(); a.truncate(2); a.pad(5, 0);
a.extract(1..3); a.splice(1, 2, [7,8]);
for (v, i) in a { print(`${i}:${v}`); }
```

Higher-order (closures, `this` is element):

```rhai
a.map(|v| v + 1); a.map(|v,i| v + i);
a.filter(|v| v > 10); a.some(|v| v > 0); a.all(|v| v > 0);
a.for_each(|v| print(v));
a.reduce(|acc, v| acc + v, 0);
```

Range loops: `for i in 0..n { ... }` (`..` exclusive, `..=` inclusive).

## Object maps (`#{ }`)

Literal: `#{a: 1, b: "hi",}`. Keys are identifiers or string literals
(no interpolation in key position).

```rhai
let m = #{ score: 100, name: "nova" };
m.score; m["score"];            // dot or index
m.bonus = 5;                    // add
"score" in m; m.contains("score");
m.remove("bonus"); m.len(); m.clear();
m.keys(); m.values();
```

- Missing prop reads as `()`, NOT error — but `if m.missing` errors because
  `()` is not `bool`. Always: `if get(m, "k", false)`, `if m.k == true`,
  `if m.score > 0`, or `m.baz ?? default`.
- `?.` Elvis short-circuits `()`: `x?.a?.b ?? 0`.
- Merge: `a + b`, `a += b` (`mixin`), `fill_with`.
- In J2V prefer the two-arg stdlib `get(obj,key,default)` which is `()`-safe.

## Operators

Arithmetic: `+ - * / % **` (power). Bitwise: `& | ^ << >>`. Unary: `-x +x !x`.
`in` / `!in` for arrays, strings, maps. `??` for defaults. `as` for casts where
supported. String `+` concatenates. Array `+` concatenates. Map `+` merges.

Precedence follows C (parens override). Integer `%` and `/` are integer ops
when both sides INT.

## Control flow

Braces mandatory on every branch.

```rhai
// if as statement and expression
if x > 0 { "pos" } else if x < 0 { "neg" } else { "zero" }
let s = if ok { "yes" } else { "no" };
let v = if flag { 42 };   // () when false and no else

// switch: hash lookup, literal cases, _ default last
switch x {
  1 => "one",
  2 | 3 if x > 1 => "small",
  0..10 => "range",
  _ => "other",
}

// while / loop / for
let i = 0;
while i < 3 { if i == 1 { i += 1; continue; } print(i); i += 1; break; }
for v in [1,2,3] { print(v); }
for (v, idx) in rows { print(`${idx}:${v}`); }
for i in 0..rows.len() { print(rows[i]); }
```

`break [value]` / `continue` work in `for`/`while`. Loops are also expressions
(default `()`). Keep loops bounded — 50k ops expand, 10k/frame.
**Paren trap:** single-variable loops NEVER take parens — `for bar in bars`
is correct, `for (bar in bars)` is a parse error (`Expecting ',' after the
iteration variable`). Parens are ONLY for the two-variable form
`for (bar, idx) in bars`.

`throw "msg"` aborts with expression error; `try { ... } catch(e) { ... }`
catches. Avoid throwing in frame code.

## Functions

```rhai
fn add(x, y) { x + y }          // last value is return (semicolon optional)
fn badge(c) { if c == "red" { return "#ef4444"; } "#3b82f6" }
```

- Define only at global level (top of `inlineScript`/`.rhai`/`file:` body).
  Never nest `fn` inside `fn` or inside a block.
- Functions do NOT capture outer vars. Pass everything as params.
- All params are Dynamic by value — mutation never reflects back. Return new
  values instead. Use `state` map for cross-frame persistence, not globals.
- Call before definition is allowed at global level.
- `is_def_fn("name", arity)` tests existence.

Closures/FnPtr: `|a,b| a+b`, `Fn("name")`. Usable with `map/filter/sort_by`.
Keep closures small for op budget.

## Comments and pragmas

`// line`, `/* block */`, `/// doc`. No `eval()` — disabled in J2V sandbox.
No `import`, no filesystem, no network, no threads, no `print` reliance
(output ignored during bake — return values matter).

## J2V-safe subset checklist

Do use: `let`, `if/else`, `switch`, `for/while`, `fn`, arrays/maps/strings
above, math built-ins below, backtick interpolation, `get()` safe access.
Do NOT use: `eval`, `import`, file/OS APIs, `thread`, unbounded `while true`,
deep recursion (>32), huge literals.

Built-in math available without import: `sin cos tan asin acos atan sinh cosh
tanh sqrt cbrt exp exp2 log log10 ln hypot atan2 fmod pow` (as functions),
constants `PI`. Verify spelling with `j2v validate` — unknown fn is
`template-expression-error`.
