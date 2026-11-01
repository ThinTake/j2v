<#
.SYNOPSIS
    Builds the production j2v-server Docker image and pushes it to a custom registry.

.DESCRIPTION
    Builds the production image (Dockerfile: j2v + j2v-server + extensions on
    debian-slim with FFmpeg) and pushes it to a container registry
    (GHCR, Docker Hub, private registry, ...).

    Registry / image / tag can be passed as parameters or environment variables:
      J2V_DOCKER_REGISTRY   e.g. ghcr.io/hardik-choudhary
      J2V_DOCKER_IMAGE      default: j2v-server
      J2V_DOCKER_TAG        default: v<version from Cargo.toml>
      J2V_DOCKER_PLATFORM   e.g. linux/amd64 or linux/amd64,linux/arm64
      J2V_DOCKER_JOBS       parallel cargo jobs inside the build (default: 4)

    Build caching: the Dockerfile uses BuildKit cache mounts for the Cargo
    registry and target dir, so repeat builds only recompile changed crates.
    Do NOT run 'docker builder prune' if you want fast rebuilds — it wipes
    these caches. -RegistryCache additionally shares layer cache via the
    registry (useful for CI / other machines; cache mounts themselves are
    local-only and never exported).

.PARAMETER Registry
    Target registry, e.g. 'ghcr.io/hardik-choudhary'. Empty = local image only.

.PARAMETER Image
    Image name (default: 'j2v-server').

.PARAMETER Tag
    Image tag (default: 'v<workspace version>').

.PARAMETER NoPush
    Build only; do not push.

.PARAMETER NoLatest
    Do not also tag/push ':latest'.

.PARAMETER Platform
    Build platform(s), e.g. 'linux/amd64,linux/arm64'.
    Multi-arch builds use 'docker buildx build --push' and imply pushing.

.PARAMETER Dockerfile
    Dockerfile to use (default: 'Dockerfile').

.PARAMETER Jobs
    Parallel cargo build jobs inside the Docker build (default: 4, env: J2V_DOCKER_JOBS).
    Passed as --build-arg CARGO_BUILD_JOBS. Lower to 2 if the build OOMs.

.PARAMETER RegistryCache
    Also use '--cache-from/--cache-to type=registry' at '<repo>:buildcache'
    so layer cache is shared via the registry (CI / other machines).
    Requires pushing (a registry), hence a -Registry value.

.EXAMPLE
    .\scripts\docker-push.ps1 -Registry ghcr.io/hardik-choudhary
    # Builds j2v-server:v0.1.0 + :latest and pushes to GHCR (login first).

.EXAMPLE
    .\scripts\docker-push.ps1 -NoPush
    # Local build only: j2v-server:v0.1.0

.EXAMPLE
    $env:J2V_DOCKER_REGISTRY = "ghcr.io/hardik-choudhary"
    .\scripts\docker-push.ps1 -Platform "linux/amd64,linux/arm64"
    # Multi-arch build pushed to GHCR.
#>

[CmdletBinding()]
param (
    [string]$Registry = $env:J2V_DOCKER_REGISTRY,

    [string]$Image = $(if ($env:J2V_DOCKER_IMAGE) { $env:J2V_DOCKER_IMAGE } else { "j2v-server" }),

    [string]$Tag = $env:J2V_DOCKER_TAG,

    [switch]$NoPush,

    [switch]$NoLatest,

    [string]$Platform = $env:J2V_DOCKER_PLATFORM,

    [string]$Dockerfile = "Dockerfile",

    [int]$Jobs = $(if ($env:J2V_DOCKER_JOBS) { [int]$env:J2V_DOCKER_JOBS } else { 4 }),

    [switch]$RegistryCache
)

$ErrorActionPreference = "Stop"

$RepoRoot = Resolve-Path "$PSScriptRoot\.."
Set-Location $RepoRoot

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host " J2V Docker Image Builder & Pusher" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Resolve tag from workspace version when not given
if ([string]::IsNullOrWhiteSpace($Tag)) {
    $CargoToml = Get-Content "$RepoRoot\Cargo.toml" -Raw
    if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
        $Tag = "v$($matches[1])"
    } else {
        $Tag = "v0.1.0"
    }
}

# 2. Compose image references
$Repo = if ([string]::IsNullOrWhiteSpace($Registry)) { $Image } else { "$($Registry.TrimEnd('/'))/$Image" }
$Ref = "${Repo}:${Tag}"
$LatestRef = "${Repo}:latest"

Write-Host "Dockerfile   : $Dockerfile" -ForegroundColor Green
Write-Host "Image Ref    : $Ref" -ForegroundColor Green
if (-not $NoLatest) {
    Write-Host "Also tagged  : $LatestRef" -ForegroundColor Green
}
Write-Host "Push         : $(-not $NoPush)" -ForegroundColor Green
Write-Host "Build jobs   : $Jobs" -ForegroundColor Green
if (-not [string]::IsNullOrWhiteSpace($Platform)) {
    Write-Host "Platform(s)  : $Platform" -ForegroundColor Green
}
if ($RegistryCache) {
    Write-Host "Registry cache: ${Repo}:buildcache" -ForegroundColor Green
}

if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
    Write-Error "'docker' CLI not found on PATH."
    exit 1
}
& docker buildx version | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Error "'docker buildx' is required (Docker Engine 24+ with BuildKit). Upgrade Docker Desktop."
    exit 1
}

if ($RegistryCache -and [string]::IsNullOrWhiteSpace($Registry)) {
    Write-Error "-RegistryCache shares cache via the registry, so -Registry (or `$env:J2V_DOCKER_REGISTRY) is required."
    exit 1
}

if (-not [string]::IsNullOrWhiteSpace($Platform) -and $Platform -match "arm64") {
    Write-Warning "arm64 on this (non-ARM) host builds under QEMU emulation and can take 5-10x longer. Build amd64 locally; build arm64 on native hardware or CI."
}

$CacheArgs = @()
if ($RegistryCache) {
    $CacheRef = "${Repo}:buildcache"
    $CacheArgs = @("--cache-from", "type=registry,ref=$CacheRef", "--cache-to", "type=registry,ref=$CacheRef,mode=max")
}

$BuildStart = Get-Date

# 3. Multi-arch requires buildx + push (images cannot be loaded locally)
if (-not [string]::IsNullOrWhiteSpace($Platform) -and $Platform.Contains(",")) {
    if ($NoPush) {
        Write-Error "Multi-platform builds (-Platform with ',') require pushing; drop -NoPush."
        exit 1
    }
    Write-Host "`n--> Building multi-arch image with buildx and pushing..." -ForegroundColor Yellow
    $BuildArgs = @("buildx", "build", "--platform", $Platform, "-f", $Dockerfile, "--build-arg", "CARGO_BUILD_JOBS=$Jobs", "-t", $Ref)
    if (-not $NoLatest) {
        $BuildArgs += @("-t", $LatestRef)
    }
    $BuildArgs += $CacheArgs
    $BuildArgs += @("--push", ".")
    & docker @BuildArgs
    if ($LASTEXITCODE -ne 0) {
        Write-Error "docker buildx failed with exit code $LASTEXITCODE. Did you run 'docker login $Registry' first?"
        exit $LASTEXITCODE
    }
} else {
    Write-Host "`n--> Building image with buildx (--load)..." -ForegroundColor Yellow
    $BuildArgs = @("buildx", "build", "--load", "-f", $Dockerfile, "--build-arg", "CARGO_BUILD_JOBS=$Jobs", "-t", $Ref)
    if (-not $NoLatest) {
        $BuildArgs += @("-t", $LatestRef)
    }
    if (-not [string]::IsNullOrWhiteSpace($Platform)) {
        $BuildArgs += @("--platform", $Platform)
    }
    $BuildArgs += $CacheArgs
    $BuildArgs += "."
    & docker @BuildArgs
    if ($LASTEXITCODE -ne 0) {
        Write-Error "docker buildx build failed with exit code $LASTEXITCODE."
        exit $LASTEXITCODE
    }

    # 4. Push (needs a registry; otherwise the image stays local)
    if (-not $NoPush) {
        if ([string]::IsNullOrWhiteSpace($Registry)) {
            Write-Error "-Registry is required to push (or set `$env:J2V_DOCKER_REGISTRY). Hint: docker login <registry> first."
            exit 1
        }
        Write-Host "`n--> Pushing $Ref ..." -ForegroundColor Yellow
        & docker push $Ref
        if ($LASTEXITCODE -ne 0) {
            Write-Error "Push failed with exit code $LASTEXITCODE. Did you run 'docker login $Registry' first?"
            exit $LASTEXITCODE
        }
        if (-not $NoLatest) {
            Write-Host "--> Pushing $LatestRef ..." -ForegroundColor Yellow
            & docker push $LatestRef
            if ($LASTEXITCODE -ne 0) {
                Write-Error "Push failed with exit code $LASTEXITCODE. Did you run 'docker login $Registry' first?"
                exit $LASTEXITCODE
            }
        }
    } else {
        Write-Host "`n--> Skipping push (-NoPush specified). Image available locally as $Ref" -ForegroundColor DarkYellow
    }
}

$Elapsed = (Get-Date) - $BuildStart
Write-Host ("Build took     : {0:h\:mm\:ss}" -f $Elapsed) -ForegroundColor Green

Write-Host "==========================================================" -ForegroundColor Green
Write-Host " [SUCCESS] $Ref" -ForegroundColor Green
Write-Host "==========================================================" -ForegroundColor Green
