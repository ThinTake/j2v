<#
.SYNOPSIS
    Bumps the workspace version and re-syncs Cargo.lock.

.DESCRIPTION
    Updates [workspace.package] version in the root Cargo.toml, then runs
    'cargo update --workspace' so Cargo.lock agrees with it. Also re-syncs
    the lockfiles of the excluded standalone workspaces (apps/j2v-preview,
    tools/j2v-wpt), which path-depend on workspace crates and go stale on
    every bump. Commit all touched files together afterwards.

    This is required because scripts/docker-push.ps1 derives the image tag
    from Cargo.toml while the Dockerfile builds with '--locked', which
    refuses to build when Cargo.lock is stale. Always bump via this script
    instead of editing Cargo.toml by hand.

.PARAMETER Version
    New version, e.g. '0.1.2'. Must be semver (X.Y.Z with optional
    pre-release/build metadata).

.EXAMPLE
    .\scripts\bump-version.ps1 0.1.2
    # Cargo.toml 0.1.1 -> 0.1.2, all lockfiles re-synced. Then: git add Cargo.toml Cargo.lock apps/j2v-preview/Cargo.lock tools/j2v-wpt/Cargo.lock; git commit
#>

[CmdletBinding()]
param (
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$Version
)

$ErrorActionPreference = "Stop"

if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.\-]+)?(\+[0-9A-Za-z.\-]+)?$') {
    Write-Error "Invalid version '$Version'. Expected semver, e.g. 0.1.2"
    exit 1
}

$RepoRoot = Resolve-Path "$PSScriptRoot\.."
Set-Location $RepoRoot
$Manifest = Join-Path $RepoRoot "Cargo.toml"

# 1. Update the version under [workspace.package] only (first `version = ...`
#    at/after that section header; dependency versions below it stay untouched)
$text = [IO.File]::ReadAllText($Manifest)
$section = "[workspace.package]"
$idx = $text.IndexOf($section)
if ($idx -lt 0) {
    Write-Error "Section '$section' not found in Cargo.toml."
    exit 1
}
$head = $text.Substring(0, $idx)
$tail = $text.Substring($idx)
$re = [regex]'version\s*=\s*"[^"]+"'
$m = $re.Match($tail)
if (-not $m.Success) {
    Write-Error "No version field found under '$section'."
    exit 1
}
$current = ($m.Value -replace '^version\s*=\s*"', '') -replace '"$', ''
if ($current -ceq $Version) {
    Write-Host "Cargo.toml already at $Version, skipping edit." -ForegroundColor DarkYellow
} else {
    $newTail = $re.Replace($tail, ('version = "{0}"' -f $Version), 1, 0)
    [IO.File]::WriteAllText($Manifest, $head + $newTail)
    Write-Host "Cargo.toml version $current -> $Version" -ForegroundColor Green
}

# 2. Re-sync lockfiles (offline first; a pure version bump needs no network).
# Root workspace plus the excluded standalone workspaces in root
# Cargo.toml `exclude = [...]`: they have their own Cargo.lock but
# path-depend on workspace crates, so a root-only `cargo update` leaves
# them stale until the next build rewrites them. Their own [package]
# versions are independent and intentionally not bumped.
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "'cargo' CLI not found on PATH."
    exit 1
}
function Invoke-CargoUpdate([string[]]$ManifestArgs) {
    # NOTE: cargo writes diagnostics to stderr, which is terminating under
    # $ErrorActionPreference='Stop', so drop to 'Continue' around native
    # calls and branch on $LASTEXITCODE instead.
    $prevEA = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    & cargo update @ManifestArgs --workspace --offline
    $code = $LASTEXITCODE
    if ($code -ne 0) {
        Write-Host "Offline sync failed, retrying with network ..." -ForegroundColor Yellow
        & cargo update @ManifestArgs --workspace
        $code = $LASTEXITCODE
    }
    $ErrorActionPreference = $prevEA
    return $code
}
$SyncTargets = @(
    @{ Label = "Cargo.lock";               Args = @() },
    @{ Label = "apps/j2v-preview/Cargo.lock"; Args = @("--manifest-path", (Join-Path $RepoRoot "apps/j2v-preview/Cargo.toml")) },
    @{ Label = "tools/j2v-wpt/Cargo.lock";    Args = @("--manifest-path", (Join-Path $RepoRoot "tools/j2v-wpt/Cargo.toml")) }
)
foreach ($target in $SyncTargets) {
    if ($target.Args.Count -ge 2 -and -not (Test-Path $target.Args[1])) { continue }
    Write-Host "--> Syncing $($target.Label) ..." -ForegroundColor Yellow
    $syncCode = Invoke-CargoUpdate $target.Args
    if ($syncCode -ne 0) {
        Write-Error "cargo update failed for $($target.Label) with exit code $syncCode."
        exit $syncCode
    }
}

# 3. Verify every lockfile is now in sync (fails if still stale)
foreach ($target in $SyncTargets) {
    if ($target.Args.Count -ge 2 -and -not (Test-Path $target.Args[1])) { continue }
    $prevEA = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    & cargo metadata @($target.Args) --locked --format-version 1 --no-deps | Out-Null
    $metaCode = $LASTEXITCODE
    $ErrorActionPreference = $prevEA
    if ($metaCode -ne 0) {
        Write-Error "$($target.Label) is still out of sync after cargo update."
        exit $metaCode
    }
}

if (Get-Command git -ErrorAction SilentlyContinue) {
    $prevEA2 = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    & git diff --stat -- Cargo.toml Cargo.lock apps/j2v-preview/Cargo.lock tools/j2v-wpt/Cargo.lock
    $ErrorActionPreference = $prevEA2
}

Write-Host "==========================================================" -ForegroundColor Green
Write-Host " [SUCCESS] version $Version - commit all touched files:" -ForegroundColor Green
Write-Host ('   git add Cargo.toml Cargo.lock apps/j2v-preview/Cargo.lock tools/j2v-wpt/Cargo.lock; git commit -m "chore: bump to v{0}"' -f $Version) -ForegroundColor Green
Write-Host "==========================================================" -ForegroundColor Green
