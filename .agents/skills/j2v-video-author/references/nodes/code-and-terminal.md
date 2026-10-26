# Code & Terminal

```json
{"tag": "rich-code", "attrs": {"language": "rust", "theme": "dracula", "showFrame": true, "title": "engine.rs", "showLineNumbers": true, "typing": true, "typingSpeed": 30, "caret": true}, "content": "fn main() {\n  apex::set(\"k\", v).await?;\n}"}
{"tag": "terminal", "attrs": {"prompt": "$ ", "typingSpeed": 28, "cols": 80, "rows": 12, "showHeader": true, "title": "apex — zsh",
 "commands": [{"cmd": "apex set user:42 '{\"plan\":\"pro\"}'", "output": "OK 0.48ms", "pauseAfter": "1.0s"}, {"cmd": "apex get user:42", "output": "{\"plan\":\"pro\"} 0.41ms"}]}}
```

`rich-code`: `content` or `attrs.code` required; `language/lang`, `theme`, `showLineNumbers`, `highlightLines`, `typing/typingSpeed/typingDelay`, `scrollFrom/scrollTo`, `codeSteps[]` for morphs. `terminal`: `commands[{cmd,output,pauseAfter}]` or `events[]` or `src`; `prompt`, `typingSpeed/outputSpeed`, `cols/rows`, `theme`.

Demo pattern: type `set`, show `OK 0.48ms`, then `get`. Sync to voice via `triggerBy: voice@35%`. Typing nodes pair with `fadeIn` entrances only.
