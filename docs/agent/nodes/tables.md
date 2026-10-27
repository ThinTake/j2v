# Tables

```json
{"tag": "table", "style": {"width": "1200px", "tableLayout": "fixed", "borderCollapse": "collapse"},
 "children": [
  {"tag": "thead", "children": [{"tag": "tr", "children": [{"tag": "th", "content": "Engine"}, {"tag": "th", "content": "p99"}]}]},
  {"tag": "tbody", "children": [
   {"tag": "tr", "children": [{"tag": "td", "content": "ApexKV"}, {"tag": "td", "content": "0.48ms"}]},
   {"tag": "tr", "children": [{"tag": "td", "content": "Redis"}, {"tag": "td", "content": "1.9ms"}]}]}]}
{"tag": "td", "content": "Group total", "attrs": {"colspan": 2}}
```

Cells need `content` or `children`. `colspan/rowspan` on `th/td` only. Use `tableLayout: fixed` + `borderCollapse: collapse` for benchmarks. Header `th` auto-bold. For repeated tables, move borders/padding into a `styles` class.
