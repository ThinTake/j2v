# J2V Skills

Source of truth for the repository's agent skills:

- `j2v-video-author` — author videos with the local `j2v` CLI / MCP server.
- `j2v-server-video-author` — author videos on a remote J2V Render Server.
- `j2v-rhai-templates` — reusable templates and reactive Rhai frame plugins.
- `j2v-brag` — turn a project into a 15–25s launch video.

`.agents/skills/j2v-*` contains junctions to these directories so agents can
discover them without duplicating the assets (the brag skill alone is ~30 MB).
The junctions are git-ignored; recreate them after cloning:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/link-skills.ps1
```

On macOS/Linux:

```sh
mkdir -p .agents/skills
for d in skills/j2v-*; do
  name=$(basename "$d")
  [ -e ".agents/skills/$name" ] || [ -L ".agents/skills/$name" ] || \
    ln -s "../../$d" ".agents/skills/$name"
done
```

`docs/agent/` remains the canonical source for the `j2v-video-author` and
`j2v-rhai-templates` SKILL.md bodies. After editing docs, refresh the installed
copies with `j2v skill install --force` (it writes through the junctions).
