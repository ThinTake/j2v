# J2V Skills

Source of truth for the repository's agent skills:

- `j2v-video` — author videos with the local `j2v` CLI / MCP server.
- `j2v-image` — create static and motion-frozen graphics (`images[]`, PNG/JPEG/WebP) with `j2v images` / `render_images`.
- `j2v-server-video-author` — author videos on a remote J2V Render Server.
- `j2v-rhai-templates` — reusable templates and reactive Rhai frame plugins.
- `j2v-brag` — turn a project into a 15–25s launch video.
- `j2v-hairline` — Hairline-style isometric line figures (rounded solids, one stroke palette) as J2V video centerpieces that answer a narration beat; Python generator + validator + Rhai template tier, repo-distributed like `j2v-brag`.

`.agents/skills/j2v-*` contains junctions to these directories so agents can
discover them without duplicating the assets (the brag skill alone is ~30 MB).
The junctions are git-ignored; recreate them after cloning:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/link-skills.ps1
```

On macOS/Linux:

```sh
bash scripts/link-skills.sh
```

`docs/agent/` is the canonical source for the three binary-embedded skills:
`j2v-video` (`docs/agent/SKILL.md` + `docs/agent/extensions/*.md`),
`j2v-image` (`docs/agent/image-projects.md`),
`j2v-server-video-author` (`docs/agent/server-video-author.md`), and
`j2v-rhai-templates` (`docs/agent/rhai-templates.md`). After editing docs,
refresh the installed copies with `j2v skill install --skill all --force`
(it writes through the symlinks/junctions).

`j2v-brag` stays repo-distributed rather than embedded in the `j2v` binary
because it bundles ~30 MB of CC0/CC-BY audio assets under `skills/j2v-brag/assets/`.
