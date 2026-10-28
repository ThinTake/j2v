# J2V Rhai Standard Library (28 Functions + fragment)

All numbers accept INT, FLOAT, or numeric strings and coerce to f64.
All functions are available in `{{ }}`, `={{ }}`, `onFrame`, `inlineScript`,
companion `.rhai`, and `file:` hooks without import.

## Formatting

| Signature | Meaning | Example → Result |
| :--- | :--- | :--- |
| `format_number(v, decimals)` | Commas + fixed decimals, half-up | `format_number(1234567.891,2)` → `"1,234,567.89"`; `(-9876.5,0)` → `"-9,877"` |
| `format_currency(v, sym, decimals)` | Symbol + commas | `(142500.5,"$",2)` → `"$142,500.50"`; `(-4200,"€",0)` → `"€-4,200"` |
| `format_compact(v, decimals)` | `k ≥1e3, M ≥1e6, B ≥1e9` | `(45200000,1)` → `"45.2M"`; `(1850000000,2)` → `"1.85B"`; `(48210,1)` → `"48.2k"` |
| `format_percent(v, decimals)` | Trailing `%` | `(84.238,1)` → `"84.2%"` |
| `format_timer(seconds)` | `mm:ss`, or `hh:mm:ss` if ≥1h | `(75)` → `"01:15"`; `(3665)` → `"01:01:05"` |
| `pad_start(v, len, pad)` | Left-pad string repr | `("42",5,"0")` → `"00042"` |

## Math and procedural motion

| Signature | Meaning | Example |
| :--- | :--- | :--- |
| `round(x, decimals)` | 2-arg half-up (built-in 1-arg `round(x)` also exists) | `round(3.14159,2)` → `3.14` |
| `lerp(a,b,t)` | `a+(b-a)*t`, `t` clamped 0..1 | `lerp(0,250000,ease_out_cubic(progress))` |
| `clamp(v,lo,hi)` | Bound | `clamp(progress*3.0,0.0,1.0)` |
| `remap(v,in_min,in_max,out_min,out_max)` | Range map; `in_min==in_max` → `out_min` | `remap(5,0,10,0,100)` → `50.0` |
| `smoothstep(e0,e1,x)` | Hermite `3t²-2t³` | `smoothstep(0.0,1.0,0.5)` → `0.5` |
| `spring(t,stiffness,damping,mass)` | Damped oscillator step 0→1+overshoot; `t` 0..1 | `spring(0.5,120.0,14.0,1.0)` → `~1.04` |
| `noise1d(x,seed)` | Deterministic hash noise [-1,1] | `noise1d(t*2.0,42)` for jitter |
| `noise2d(x,y,seed)` | 2D noise [-1,1] | `noise2d(x,y,7)` |
| `rand01(seed,idx)` | Deterministic [0,1) | `rand01(1234,i)` per-index variation |

## Easings (parity with j2v-animation, input 0..1)

| Fn | Curve | Typical |
| :--- | :--- | :--- |
| `ease_in(t)` | `t²` | Accelerate |
| `ease_out(t)` | `t*(2-t)` | Decelerate |
| `ease_in_out(t)` | Quad S-curve | In-out |
| `ease_out_cubic(t)` | `(t-1)³+1` | Count-ups: `lerp(0,target,ease_out_cubic(progress))` |
| `ease_out_back(t)` | Overshoot s=1.70158 | Pop-in |
| `ease_out_elastic(t)` | Decaying sine | Springy settle |
| `ease_out_bounce(t)` | Piecewise bounce | `0.5` → `0.765625` |
| `cubic_bezier(x1,y1,x2,y2,x)` | CSS bezier, Newton 6-iter | `(0.25,0.1,0.25,1.0,0.5)` → `~0.62` |

## Colors

| Signature | Meaning | Example |
| :--- | :--- | :--- |
| `rgba(hex,alpha)` | `#rgb/#rrggbb` + alpha → `rgba()`; invalid → black | `("#38bdf8",0.5)` → `"rgba(56, 189, 248, 0.5)"` |
| `mix_color(a,b,t)` | RGB lerp | `("#000000","#ffffff",0.5)` → `"#808080"` |
| `lighten(hex,amt)` | Toward white 0..1 | `("#38bdf8",0.2)` → `"#5fc7f9"` |
| `darken(hex,amt)` | Scale RGB down 0..1 | `("#38bdf8",0.3)` → `"#2784ad"` |

## Maps

`get(obj,key,default)` — ()-safe lookup. Use for every optional JSON field:
`if get(row,"highlight",false) { ... }`, `get(props,"offset",0.0)`,
`get(row,"score",0)`. Built-ins also available: `map.contains(k)`,
`"k" in map`, `map.len()`, `map.keys()`, `map.values()`.

## Template helper

`fragment(name, varsMap)` — instantiate named `fragments.<name>` with merged
vars. Only valid during load-time expansion (`{{ }}`, `inlineScript`,
companion script). Never valid in `={{ }}`/`onFrame`.

```rhai
fn render_rows(rows, stagger) {
  let out = [];
  let rank = 0;
  for (row, idx) in rows {           // two-var form: parens REQUIRED
    if get(row, "score", 0) > 0 {
      rank += 1;
      out.push(fragment("row_item", #{ row: row, idx: idx, rank: rank,
        delay: `${idx * stagger}s` }));
    }
  }
  out
}
```
Single-variable loops drop the parens: `for row in rows { ... }`.
`for (row in rows)` is a parse error — parens are only for `(item, idx)`.

Whole-string `"{{ render_rows(props.rows, 0.12) }}"` in `children` splices the
returned array inline. Single map inserts; `()` drops (conditional).

## Built-in Rhai (no registration needed)

`sin cos tan asin acos atan sinh cosh tanh sqrt exp ln log`,
`floor ceil`-style via `round(x)` 1-arg, `abs`, `len()`, `contains()`,
`type_of()`, `to_int()/to_float()/to_string()`, backtick `${}` interp,
`0..n` ranges, `in`, `??`, `?.`, array `map/filter/sort/push/pop/len`,
map `keys()/values()/remove()`. If `j2v validate` says `Function not found`,
you used something not in this file — define it yourself or rewrite.
