<#
.SYNOPSIS
    Builds and packages J2V for Linux (x64) using Docker.

.DESCRIPTION
    Uses the multi-stage Dockerfile's builder-dist target to compile Linux release binaries
    (j2v, j2v-server, j2v-preview, libj2v_math.so, libj2v_3d.so), extracts them, and bundles them
    with all font assets, templates, docs, curated examples, and licenses into a
    complete portable distribution folder (dist/j2v-v<version>-linux-x64) and .tar.gz archive.

.PARAMETER OutputDir
    Destination root directory for the package (default: 'dist').

.PARAMETER SkipBuild
    Skip running 'docker build' if the image is already built.

.PARAMETER ImageName
    Name/tag for the Docker builder image (default: 'j2v-linux-builder').

.PARAMETER NoArchive
    Only assemble the distribution folder; do not create a .tar.gz / .zip archive.

.PARAMETER AlsoZip
    Also create a .zip archive alongside the standard Linux .tar.gz.

.EXAMPLE
    .\scripts\package-linux-docker.ps1
    # Full build and packaging to dist\j2v-v0.1.15-linux-x64 and .tar.gz

.EXAMPLE
    .\scripts\package-linux-docker.ps1 -SkipBuild
    # Re-package using already-built docker image
#>

[CmdletBinding()]
param (
    [string]$OutputDir = "dist",
    [switch]$SkipBuild,
    [string]$ImageName = "j2v-linux-builder",
    [switch]$NoArchive,
    [switch]$AlsoZip
)

$ErrorActionPreference = "Stop"

$RepoRoot = Resolve-Path "$PSScriptRoot\.."
Set-Location $RepoRoot

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host " J2V Linux Docker Distribution Packager" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Verify Docker is running
try {
    & docker info >$null 2>&1
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Docker daemon is not running. Please start Docker Desktop first."
        exit 1
    }
} catch {
    Write-Error "Docker is not installed or not in PATH."
    exit 1
}

# 2. Read package version from Cargo.toml
$CargoToml = Get-Content "$RepoRoot\Cargo.toml" -Raw
if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
    $Version = $matches[1]
} else {
    $Version = "0.1.0"
}

$PackageName = "j2v-v$Version-linux-x64"
$DistRoot = Join-Path $RepoRoot $OutputDir
$StagingDir = Join-Path $DistRoot $PackageName
$ConvenienceDir = Join-Path $DistRoot "linux"

Write-Host "Package Name : $PackageName" -ForegroundColor Green
Write-Host "Version      : $Version" -ForegroundColor Green
Write-Host "Output Dir   : $StagingDir" -ForegroundColor Green

# 3. Build Docker image (builder stage)
if (-not $SkipBuild) {
    Write-Host "`n--> Building Linux binaries via Docker ($ImageName)..." -ForegroundColor Yellow
    & docker build --target builder-dist -t $ImageName .
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Docker build failed."
        exit $LASTEXITCODE
    }
    Write-Host "--> Docker build successful." -ForegroundColor Green
} else {
    Write-Host "`n--> Skipping docker build (-SkipBuild specified)..." -ForegroundColor DarkYellow
}

# 4. Prepare staging directory
Write-Host "`n--> Preparing package directory structure..." -ForegroundColor Yellow
if (Test-Path $StagingDir) {
    Remove-Item -Recurse -Force $StagingDir
}
New-Item -ItemType Directory -Force -Path "$StagingDir\extensions" | Out-Null
New-Item -ItemType Directory -Force -Path "$StagingDir\assets" | Out-Null
New-Item -ItemType Directory -Force -Path "$StagingDir\templates" | Out-Null
New-Item -ItemType Directory -Force -Path "$StagingDir\examples" | Out-Null
New-Item -ItemType Directory -Force -Path "$StagingDir\docs" | Out-Null

# 5. Extract compiled Linux binaries from Docker container
Write-Host "`n--> Extracting compiled Linux binaries from container..." -ForegroundColor Yellow
$TempContainer = "j2v-extract-" + [System.Guid]::NewGuid().ToString("N").Substring(0, 8)
try {
    & docker create --name $TempContainer $ImageName >$null
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to create temporary extraction container."
    }

    # Extract CLI, Server, and Live Preview
    & docker cp "$TempContainer`:/out/j2v" "$StagingDir/j2v"
    Write-Host "  [+] j2v (Linux CLI binary)" -ForegroundColor Gray

    & docker cp "$TempContainer`:/out/j2v-server" "$StagingDir/j2v-server"
    Write-Host "  [+] j2v-server (Linux HTTP/MCP Server binary)" -ForegroundColor Gray

    & docker cp "$TempContainer`:/out/j2v-preview" "$StagingDir/j2v-preview"
    Write-Host "  [+] j2v-preview (Linux Live Preview desktop binary)" -ForegroundColor Gray

    # Extract dynamic extensions
    & docker cp "$TempContainer`:/out/libj2v_math.so" "$StagingDir/extensions/libj2v_math.so"
    Write-Host "  [+] extensions/libj2v_math.so (RaTeX extension)" -ForegroundColor Gray

    & docker cp "$TempContainer`:/out/libj2v_3d.so" "$StagingDir/extensions/libj2v_3d.so"
    Write-Host "  [+] extensions/libj2v_3d.so (Kiss3d/WGPU extension)" -ForegroundColor Gray
} finally {
    & docker rm -f $TempContainer >$null 2>&1
}

# 6. Copy bundled assets, templates, and documentation
Write-Host "`n--> Copying bundled assets and documentation..." -ForegroundColor Yellow

# Fonts
if (Test-Path "$RepoRoot\assets\fonts") {
    Copy-Item -Recurse -Force "$RepoRoot\assets\fonts" "$StagingDir\assets\fonts"
    Write-Host "  [+] assets/fonts (Bundled Google Sans, Noto Sans, CJK, Emoji)" -ForegroundColor Gray
}

# Templates
if (Test-Path "$RepoRoot\templates") {
    Copy-Item -Recurse -Force "$RepoRoot\templates\*" "$StagingDir\templates\"
    Write-Host "  [+] templates/ (Device mockups)" -ForegroundColor Gray
}

# Documentation
if (Test-Path "$RepoRoot\docs") {
    Copy-Item -Recurse -Force "$RepoRoot\docs\*" "$StagingDir\docs\"
    # Internal design plans are never distributed.
    if (Test-Path "$StagingDir\docs\plans") {
        Remove-Item -Recurse -Force "$StagingDir\docs\plans"
    }
    Write-Host "  [+] docs/ (Guides, references, tutorials)" -ForegroundColor Gray
}

# Curated Examples
$CuratedExamples = @(
    "showcase.json",
    "ratex-math-demo.json",
    "3d-demo.json",
    "text-showcase-test.json",
    "rich-code-demo.json",
    "transition-showcase.json",
    "color-animation-showcase.json",
    "narrator-demo.json"
)
foreach ($ex in $CuratedExamples) {
    $src = Join-Path "$RepoRoot\examples" $ex
    if (Test-Path $src) {
        Copy-Item -Force $src "$StagingDir\examples\"
        Write-Host "  [+] examples/$ex" -ForegroundColor Gray
    }
}
if (Test-Path "$RepoRoot\examples\assets") {
    Copy-Item -Recurse -Force "$RepoRoot\examples\assets" "$StagingDir\examples\assets"
    Write-Host "  [+] examples/assets/" -ForegroundColor Gray
}

# Licenses & README
if (Test-Path "$RepoRoot\LICENSE") {
    Copy-Item -Force "$RepoRoot\LICENSE" "$StagingDir\LICENSE"
    Write-Host "  [+] LICENSE" -ForegroundColor Gray
}
if (Test-Path "$RepoRoot\licenses") {
    Copy-Item -Recurse -Force "$RepoRoot\licenses" "$StagingDir\licenses"
    Write-Host "  [+] licenses/" -ForegroundColor Gray
}
if (Test-Path "$RepoRoot\README.md") {
    Copy-Item -Force "$RepoRoot\README.md" "$StagingDir\README.md"
    Write-Host "  [+] README.md" -ForegroundColor Gray
}
if (Test-Path "$RepoRoot\THIRD_PARTY_LICENSES.md") {
    Copy-Item -Force "$RepoRoot\THIRD_PARTY_LICENSES.md" "$StagingDir\THIRD_PARTY_LICENSES.md"
    Write-Host "  [+] THIRD_PARTY_LICENSES.md" -ForegroundColor Gray
}

# QUICKSTART.md
$QuickstartContent = @"
# J2V Portable Distribution for Linux (x64)

Welcome to **J2V** — the native, ultra-high-performance JSON-to-Video engine written in Rust and Google Skia.

This package contains everything required to run J2V on Linux or WSL without installing Rust, Clang, or C++ toolchains.

---

## 1. Make Executable
```bash
chmod +x j2v j2v-server j2v-preview
```

## 2. Verify Installation
```bash
./j2v --version
./j2v --help
```

## 3. Validate a Project
```bash
./j2v validate examples/showcase.json
```

## 4. Extract a Single Frame Preview
```bash
./j2v frame examples/showcase.json -t 1.0s -o preview.png
```

## 5. Generate a Filmstrip Contact Sheet
```bash
./j2v strip examples/showcase.json -n 6 -c 3 -o filmstrip.png
```

## 6. Launch Live Desktop Preview
```bash
./j2v preview examples/showcase.json
```

## 7. Render Streaming Video (MP4 / WebM)
```bash
./j2v render examples/showcase.json -o showcase.mp4
```

> **FFmpeg Note**:
> Frame capture, validation, filmstrips, live preview, inspection, and the MCP server run natively without FFmpeg.
> Full video rendering (\`./j2v render\`) requires FFmpeg installed on your PATH:
> - **Debian/Ubuntu/WSL**: \`sudo apt install ffmpeg\`
> - **Fedora/RHEL**: \`sudo dnf install ffmpeg\`
> - **Arch Linux**: \`sudo pacman -S ffmpeg\`

---

## Model Context Protocol (MCP) Server

To run J2V as an MCP server for AI coding assistants:
```bash
./j2v mcp
```
Or start the HTTP server daemon:
```bash
./j2v-server
```
"@
Set-Content -Path (Join-Path $StagingDir "QUICKSTART.md") -Value $QuickstartContent -Encoding UTF8
Write-Host "  [+] QUICKSTART.md" -ForegroundColor Gray

# Also sync to dist/linux for convenience
Write-Host "`n--> Updating dist/linux convenience folder..." -ForegroundColor Yellow
if (Test-Path $ConvenienceDir) {
    Remove-Item -Recurse -Force $ConvenienceDir
}
New-Item -ItemType Directory -Force -Path $ConvenienceDir | Out-Null
Copy-Item -Recurse -Force "$StagingDir\*" "$ConvenienceDir\"

# 7. Test execution via WSL if available
if (Get-Command wsl -ErrorAction SilentlyContinue) {
    try {
        $forwardSlashDir = $StagingDir.Replace('\', '/')
        $wslPath = (& wsl wslpath -a -u "$forwardSlashDir").Trim()
        Write-Host "`n--> Verifying binary execution in WSL..." -ForegroundColor Yellow
        $wslOutput = & wsl bash -c "cd '$wslPath' && chmod +x j2v && ./j2v --version" 2>$null
        if ($LASTEXITCODE -eq 0 -and $wslOutput) {
            Write-Host "WSL Verification Passed: $wslOutput" -ForegroundColor Green
        }
    } catch {
        # Non-fatal if WSL is not configured
    }
}

# 8. Create Archives (.tar.gz and optional .zip)
if (-not $NoArchive) {
    $TarGzPath = Join-Path $DistRoot "$PackageName.tar.gz"
    Write-Host "`n--> Creating .tar.gz archive at: $TarGzPath" -ForegroundColor Yellow

    if (Test-Path $TarGzPath) { Remove-Item -Force $TarGzPath }

    # Prefer native tar.exe (available in Windows 10/11)
    if (Get-Command tar.exe -ErrorAction SilentlyContinue) {
        & tar.exe -czf $TarGzPath -C $DistRoot $PackageName
    } elseif (Get-Command tar -ErrorAction SilentlyContinue) {
        & tar -czf $TarGzPath -C $DistRoot $PackageName
    }

    if (Test-Path $TarGzPath) {
        $TarSizeMB = [math]::Round(((Get-Item $TarGzPath).Length / 1MB), 2)
        Write-Host "Archive created: $TarGzPath ($TarSizeMB MB)" -ForegroundColor Green
    }

    if ($AlsoZip) {
        $ZipPath = Join-Path $DistRoot "$PackageName.zip"
        Write-Host "--> Creating .zip archive at: $ZipPath" -ForegroundColor Yellow
        if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
        Compress-Archive -Path "$StagingDir\*" -DestinationPath $ZipPath -Force
    }
}

Write-Host "`n==========================================================" -ForegroundColor Green
Write-Host " [SUCCESS] Linux Distribution Packaged!" -ForegroundColor Green
Write-Host " Directory   : $StagingDir" -ForegroundColor White
Write-Host " Convenience : $ConvenienceDir" -ForegroundColor White
if (-not $NoArchive -and (Test-Path $TarGzPath)) {
    Write-Host " Tarball     : $TarGzPath" -ForegroundColor White
}
Write-Host "==========================================================" -ForegroundColor Green
