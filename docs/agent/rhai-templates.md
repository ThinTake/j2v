---
name: j2v-rhai-templates
description: Build reusable J2V video templates and reactive Rhai frame plugins. Use this skill whenever the user mentions J2V templates, reusable components, custom tags like ui-card or leaderboard, slots, fragments, props, onFrame hooks, baked frames, reactive expressions with {{ }} or ={{ }}, Rhai scripting, data-driven video from arrays, counters, springs, sine motion, or audio-reactive visuals — even if they don't say the word template. Triggers on any data-to-video list/grid/card task or animation logic task for the j2v CLI.
---

# J2V Rhai Templates & Frame Plugins

You generate **reusable J2V templates** (JSON + Rhai) and **reactive frame plugins** (`={{ }}` / `onFrame`) for the compiled `j2v` CLI. The agent using this skill has **no repo access** — only the `j2v` binary and the project directory.

> Single-source docs: every guide lives inside the `j2v` binary and is served by
> docs tools. **Prefer the tools over guessing.** If MCP tools are available, use
> `search_docs` / `get_doc`. Otherwise use the CLI: `j2v docs search …`, `j2v docs
> show …`. Run `j2v docs list --audience agent` for the workflow cheatsheets.

## Tool Access (MCP first, CLI fallback)

- If MCP tools are available (`get_doc`, `search_docs`, `validate_project`, …), prefer them — no shell needed.
- Otherwise use the `j2v` CLI. Resolve it in this order: `J2V_BIN` env var if set → `j2v` on `PATH` → `./j2v` / `./j2v.exe` next to the project. Never hardcode install paths.
- Never execute Rhai yourself. Write it into JSON; the engine pre-bakes it.
- Never invent helper functions. Only use functions from `get_doc agent/j2v-stdlib`, `agent/rhai-language` built-ins (`sin`, `cos`, `len`, `contains`, `type_of`, `to_float`, `to_int`, `to_string`), or `fn` helpers you define in the same template's `inlineScript`, companion `.rhai`, or top of a `file:` hook.

## Mandatory Workflow (follow in order)

### 1. Decide template vs inline

- Reuse across scenes, typed props, slots, or data loops → template in `templates/<tag>.json` (+ optional `templates/<tag>.rhai`). Details: `get_doc agent/templates`.
- One-off motion, counter, spring, wave, audio pulse → inline `={{ expr }}` or `onFrame` directly in `project.json` nodes. Details: `get_doc agent/frame-dynamics`.
- Complex multi-property or stateful logic → `"onFrame": "file:hooks/x.rhai"`.

### 2. Author the template definition

`templates/<tag>.json` needs exactly: `name`, `props{}` (types `string|number|bool|boolean|color|array|object|map`; never `required:true` + `default` together), `root` (required, must be a primitive tag — never a custom tag), optional `inlineScript` (pure `fn`s only), `fragments{}` for `fragment()` loops. Full shape + discovery priority + path rules: `get_doc agent/templates`.

Key rules: caller passes params under `attrs` (`props` alias also works, `props` wins); caller `id` becomes the expanded root identity; internal IDs auto-prefix as `<instance>__<internal>` — write `badge@end + 0.3s` and let the engine rewrite, never hardcode prefixed IDs; `script`/`file:` paths stay inside their base dir (no absolute paths, no `..`).

### 3. Instantiate correctly

Custom tag + `id` + `start` + params under `attrs` + slot routing (`"slot": "name"` per node). Caller `style` deep-merges over root; timing/animation keys replace; `attrs`/`frameExprs` merge (caller wins). Slots: template declares `{tag:slot}` with fallback `children`; unlabelled children go to `default`, or `body` if none. Details: `get_doc agent/templates`.

### 4. Choose the correct dynamic phase

| Syntax | When it runs | What it sees | Use for |
| :--- | :--- | :--- | :--- |
| `{{ expr }}` | Load time, once | `props`, loop vars, helper `fn`s, `fragment()` | Text, styles, ids, delays, data loops, conditionals |
| `={{ expr }}` | Every active frame, pre-baked | `t/dt/progress/duration/frame/global_time/fps/enter_progress/exit_progress`, `props`, `state`, `audio` | Single-property motion, counters, opacity, transforms |
| `onFrame` string or `file:` | Every active frame, pre-baked | Same frame scope, mutable `state` | Multi-property, springs, accumulators, audio |

Constraints: `={{ }}` only on `content`, `style.<prop>`, `attrs.<prop>` — exactly one level deep. Never nest, never mix into strings (`translateX(={{x}}px)` is illegal — move to `onFrame`). **NEVER write `transition` or `animation` CSS properties in `onFrame` / `={{ }}` — omit the keys entirely** (for continuous loops, declare native CSS animations or `.animate-*` utility classes instead of scripting per-frame transforms). `onFrame` returns `#{content,style,attrs}`, a String (= content), or `()` (no-op). Dynamics banned on table internals (`tr/th/td/…`) — put them on `'table'` or inner spans. Escape literals `\{{`, `\={{`. Full table + recipes: `get_doc agent/frame-dynamics`.

### 5. Validate before declaring success

```powershell
j2v validate project.json            # must be 0 errors, 0 warnings
j2v frame project.json -t 2.0s -o .j2v/preview.png
j2v strip project.json -n 8 -c 4 -o .j2v/film.png   # for motion
j2v duration project.json            # for timeline
j2v bundle project.json -o out.json  # for distribution
```

Fix every error using the catalogs (`template-missing-prop`, `template-prop-type`, `template-unknown-slot`, `template-script-limit`, `template-recursion-limit`, bake errors). Never hand back unvalidated JSON.

## Rhai Gotchas Checklist

Apply on every expression (`get_doc agent/rhai-language` for the full language):

- Fragment-loop ids must embed loop vars (`bar_fill_{{ idx }}`).
- Scenes use `nodes: [...]` — never `root`. `version` is `"1.0"` (string). Every scene needs a unique string `id`.
- `transformOrigin` lives INSIDE `style`. `fontWeight` is a number (`400`–`900`) or `normal|bold|bolder|lighter` — never `"600"`.
- Double quotes/backticks for strings — `'active'` is a char, a compile error.
- `if` conditions must be `bool`: `if get(row, "highlight", false)`, never `if row.highlight`.
- Integers stay integers (`10/4 == 2`); coerce with `to_float()`. J2V stdlib coerces; your helpers must not assume.
- Loop parens trap: `for b in items` / `for i in 0..n` take NO parens; parens ONLY for `for (it, idx) in items`.
- No `props` inside helper `fn` bodies — thread values through `fragment(name, #{...})` vars.
- Backtick `` `${var}` `` collides with project `"variables"` substitution — rename locals or write `` `${var + ""}` ``.
- Keep loops bounded, arrays ≤ 4096, maps ≤ 1024 keys, strings ≤ 64KB. No `eval`.

## Performance Rule

Prefer paint-only `transform`/`opacity` over layout-affecting `width`/`height`/`fontSize`/`content`/margins/flex props. Scale bars with `scaleX` + `transformOrigin`, never by animating `width`.

## Output Contract

- Hand back complete files: `templates/<tag>.json`, optional `*.rhai` / `hooks/*.rhai`, and a `project.json` referencing them with `version`, `meta{width,height,fps}`, `scenes[]`, and `templates{}` registration.
- State which validation you ran and the result. If you could not run `j2v`, say so explicitly and list the unchecked risks.

## CLI Dispatch

```powershell
New-Item -ItemType Directory -Force -Path .j2v | Out-Null
j2v docs list --audience agent              # workflow cheatsheets
j2v docs show agent/templates               # template file layout, slots, fragments
j2v docs show agent/frame-dynamics          # phase table, frame scope, recipes
j2v docs show agent/rhai-language           # Rhai 1.27 syntax usable in J2V
j2v docs show agent/j2v-stdlib              # every J2V-registered Rhai function
j2v docs search "slot fallback" --top-k 5   # ranked answers without guessing
j2v validate project.json --json
```

MCP equivalents: `list_docs`, `get_doc`, `search_docs` (same embedded knowledge), plus `validate_project`, `capture_frame`, `capture_strip`, `get_duration`. Rendering needs FFmpeg on `PATH`. Project bundling is available via `j2v bundle`.

This skill pairs with `j2v-video-author`: that skill owns SPEC, narration-first timing, and the verification gate — templates only change how nodes are authored, never the workflow. The video-author timing rules still apply (narration drives the clock; anchor to `@word:`, never retime by hand).
