#!/usr/bin/env bash
# Link source skills from skills/ into the agent discovery directory.
# J2V keeps its skill sources in skills/ (j2v-brag alone carries ~30 MB of
# audio) and exposes them to agents via .agents/skills/ symlinks.
# Run from anywhere: bash scripts/link-skills.sh

set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source_root="$repo/skills"
target_dir="$repo/.agents/skills"

if [ ! -d "$source_root" ]; then
  echo "Source skills directory not found: $source_root" >&2
  exit 1
fi

mkdir -p "$target_dir"

linked=0
for dir in "$source_root"/*/; do
  [ -d "$dir" ] || continue
  name="$(basename "$dir")"
  if [ ! -f "$dir/SKILL.md" ]; then
    echo "Skipping $name (no SKILL.md)"
    continue
  fi

  target="$target_dir/$name"
  if [ -L "$target" ]; then
    echo "Skill already linked: $target"
    continue
  elif [ -e "$target" ]; then
    echo "Refusing to replace existing non-link path: $target" >&2
    exit 1
  fi

  ln -s "../../skills/$name" "$target"
  echo "Linked $target -> ../../skills/$name"
  linked=$((linked + 1))
done

if [ "$linked" -eq 0 ]; then
  echo "All source skills are already linked."
fi
echo "Restart your agent (or reload skills) to pick up changes."
