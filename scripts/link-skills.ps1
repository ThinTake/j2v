# Link source skills from skills/ into the agent discovery directory.
# J2V keeps its skill sources in skills/ (j2v-brag alone carries ~30 MB of
# audio) and exposes them to agents via .agents/skills/ junctions.
# Run from anywhere: powershell -ExecutionPolicy Bypass -File scripts/link-skills.ps1

$ErrorActionPreference = "Stop"

$repo = Split-Path -Parent $PSScriptRoot
$sourceRoot = Join-Path $repo "skills"
$targetDir = Join-Path $repo ".agents\skills"

if (-not (Test-Path $sourceRoot)) {
    throw "Source skills directory not found: $sourceRoot"
}

New-Item -ItemType Directory -Force -Path $targetDir | Out-Null

$linked = 0
Get-ChildItem $sourceRoot -Directory | ForEach-Object {
    $name = $_.Name
    if (-not (Test-Path (Join-Path $_.FullName "SKILL.md"))) {
        Write-Host "Skipping $name (no SKILL.md)"
        return
    }

    $target = Join-Path $targetDir $name
    if (Test-Path $target) {
        $item = Get-Item $target
        if ($item.LinkType -eq "Junction" -or $item.LinkType -eq "SymbolicLink") {
            Write-Host "Skill already linked: $target"
            return
        }
        throw "Refusing to replace existing non-link path: $target"
    }

    New-Item -ItemType Junction -Path $target -Target $_.FullName | Out-Null
    Write-Host "Linked $target -> $($_.FullName)"
    $script:linked++
}

if ($linked -eq 0) {
    Write-Host "All source skills are already linked."
}
Write-Host "Restart your agent (or reload skills) to pick up changes."
