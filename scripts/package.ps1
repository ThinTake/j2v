<#
.SYNOPSIS
    Packages J2V into a standalone portable ZIP distribution for the current platform.

.DESCRIPTION
    Compiles the J2V CLI binary (j2v-cli) and optional dynamic extensions (j2v-math, j2v-3d)
    in release mode, collects all bundled fonts, docs, curated examples, and license files,
    organizes them into a portable directory layout, and creates a ready-to-distribute ZIP archive.

.PARAMETER Profile
    Cargo build profile to use: 'release' (default) or 'dev'.

.PARAMETER SkipBuild
    Skip running 'cargo build' and package existing artifacts from the target directory.

.PARAMETER OutputDir
    Destination directory for the package folder and ZIP archive (default: 'dist').

.PARAMETER Target
    Optional Rust target triple (e.g. 'x86_64-pc-windows-msvc', 'aarch64-unknown-linux-gnu').

.PARAMETER NoZip
    Only assemble the distribution folder; do not compress into a ZIP file.

.EXAMPLE
    .\scripts\package.ps1
    # Compiles release binaries and creates dist\j2v-v0.1.0-windows-x64.zip

.EXAMPLE
    .\scripts\package.ps1 -SkipBuild
    # Packages already-compiled binaries without rebuilding
#>

[CmdletBinding()]
param (
    [ValidateSet("release", "dev")]
    [string]$Profile = "release",

    [switch]$SkipBuild,

    [string]$OutputDir = "dist",

    [string]$Target = "",

    [switch]$NoZip
)

$ErrorActionPreference = "Stop"

# Ensure short paths on Windows to avoid MAX_PATH (260-char) limitations
if ($env:OS -like "*Windows*" -or $IsWindows) {
    try {
        if (-not $env:CARGO_TARGET_DIR) {
            New-Item -ItemType Directory -Force -Path "C:\rust\target" -ErrorAction Stop | Out-Null
            $env:CARGO_TARGET_DIR = "C:\rust\target"
        }
        if (-not $env:CARGO_HOME) {
            New-Item -ItemType Directory -Force -Path "C:\rust\cargo_home" -ErrorAction Stop | Out-Null
            $env:CARGO_HOME = "C:\rust\cargo_home"
        }
    } catch {
        Write-Warning "Could not prepare short C:\rust paths; falling back to default Cargo paths. ($($_.Exception.Message))"
    }
}

$RepoRoot = Resolve-Path "$PSScriptRoot\.."
Set-Location $RepoRoot

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host " J2V Portable Distribution Packager" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Read package version from Cargo.toml
$CargoToml = Get-Content "$RepoRoot\Cargo.toml" -Raw
if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
    $Version = $matches[1]
} else {
    $Version = "0.1.0"
}

# 2. Determine Platform and Architecture
if ($Target -ne "") {
    $TargetArch = $Target
} else {
    $OSName = if ($IsMacOS -or ($env:OSTYPE -like "*darwin*")) {
        "macos"
    } elseif ($IsLinux -or ($env:OSTYPE -like "*linux*")) {
        "linux"
    } else {
        "windows"
    }

    $Arch = if ([System.Environment]::Is64BitOperatingSystem) {
        if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq [System.Runtime.InteropServices.Architecture]::Arm64) {
            "arm64"
        } else {
            "x64"
        }
    } else {
        "x86"
    }

    $TargetArch = "$OSName-$Arch"
}

$PackageName = "j2v-v$Version-$TargetArch"
Write-Host "Target Package : $PackageName" -ForegroundColor Green
Write-Host "Cargo Profile  : $Profile" -ForegroundColor Green
if ($env:CARGO_TARGET_DIR) {
    Write-Host "Target Dir     : $env:CARGO_TARGET_DIR" -ForegroundColor DarkGray
}

# 3. Compile CLI and Dynamic Extensions
if (-not $SkipBuild) {
    Write-Host "`n--> Compiling binaries and extensions (Profile: $Profile)..." -ForegroundColor Yellow

    $BuildArgs = @("build")
    if ($Profile -eq "release") {
        $BuildArgs += "--release"
    }
    if ($Target -ne "") {
        $BuildArgs += @("--target", $Target)
    }
    $BuildArgs += @("-p", "j2v-cli", "-p", "j2v-server", "-p", "j2v-math", "-p", "j2v-3d")

    Write-Host "Running: cargo $($BuildArgs -join ' ')" -ForegroundColor DarkGray
    & cargo @BuildArgs
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Cargo build failed with exit code $LASTEXITCODE."
        exit $LASTEXITCODE
    }

    $PreviewBuildArgs = @("build", "--manifest-path", "$RepoRoot\apps\j2v-preview\Cargo.toml")
    if ($Profile -eq "release") {
        $PreviewBuildArgs += "--release"
    }
    if ($Target -ne "") {
        $PreviewBuildArgs += @("--target", $Target)
    }

    Write-Host "Running: cargo $($PreviewBuildArgs -join ' ')" -ForegroundColor DarkGray
    & cargo @PreviewBuildArgs
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Preview app Cargo build failed with exit code $LASTEXITCODE."
        exit $LASTEXITCODE
    }
    Write-Host "--> Compilation completed successfully." -ForegroundColor Green
} else {
    Write-Host "`n--> Skipping compilation (-SkipBuild enabled)..." -ForegroundColor DarkYellow
}

# 4. Locate Compiled Binaries
$ProfileDir = if ($Profile -eq "dev") { "debug" } else { $Profile }
$SearchDirs = @()
if ($Target -ne "") {
    if ($env:CARGO_TARGET_DIR) { $SearchDirs += "$env:CARGO_TARGET_DIR\$Target\$ProfileDir" }
    $SearchDirs += "$RepoRoot\target\$Target\$ProfileDir"
} else {
    if ($env:CARGO_TARGET_DIR) { $SearchDirs += "$env:CARGO_TARGET_DIR\$ProfileDir" }
    $SearchDirs += "$RepoRoot\target\$ProfileDir"
    $SearchDirs += "C:\rust\target\$ProfileDir"
}

$BinaryDir = $null
foreach ($dir in $SearchDirs) {
    if ((Test-Path "$dir\j2v.exe") -or (Test-Path "$dir\j2v")) {
        $BinaryDir = $dir
        break
    }
}

if (-not $BinaryDir) {
    Write-Error "Could not find compiled j2v executable in: $($SearchDirs -join ', ')"
    exit 1
}

Write-Host "`nUsing binaries from: $BinaryDir" -ForegroundColor DarkCyan

$ExeName = if ($IsWindows -or ($env:OS -like "*Windows*")) { "j2v.exe" } else { "j2v" }
$PreviewExeName = if ($IsWindows -or ($env:OS -like "*Windows*")) { "j2v-preview.exe" } else { "j2v-preview" }
$MathLibName = if ($IsWindows -or ($env:OS -like "*Windows*")) {
    "j2v_math.dll"
} elseif ($IsMacOS) {
    "libj2v_math.dylib"
} else {
    "libj2v_math.so"
}

$ThreeDLibName = if ($IsWindows -or ($env:OS -like "*Windows*")) {
    "j2v_3d.dll"
} elseif ($IsMacOS) {
    "libj2v_3d.dylib"
} else {
    "libj2v_3d.so"
}

$ExePath = Join-Path $BinaryDir $ExeName
$MathLibPath = Join-Path $BinaryDir $MathLibName
$ThreeDLibPath = Join-Path $BinaryDir $ThreeDLibName

$PreviewSearchDirs = @($BinaryDir)
if ($Target -ne "") {
    $PreviewSearchDirs += "$RepoRoot\apps\j2v-preview\target\$Target\$ProfileDir"
} else {
    $PreviewSearchDirs += "$RepoRoot\apps\j2v-preview\target\$ProfileDir"
}
$PreviewExePath = $null
foreach ($dir in $PreviewSearchDirs) {
    $candidate = Join-Path $dir $PreviewExeName
    if (Test-Path $candidate) {
        $PreviewExePath = $candidate
        break
    }
}

if (-not (Test-Path $ExePath)) {
    Write-Error "Main executable not found: $ExePath"
    exit 1
}

# 5. Assemble Distribution Directory
$DistRoot = Join-Path $RepoRoot $OutputDir
$StagingDir = Join-Path $DistRoot $PackageName

Write-Host "`n--> Assembling distribution tree at: $StagingDir" -ForegroundColor Yellow

if (Test-Path $StagingDir) {
    Remove-Item -Recurse -Force $StagingDir
}

New-Item -ItemType Directory -Force -Path "$StagingDir\extensions" | Out-Null
New-Item -ItemType Directory -Force -Path "$StagingDir\assets" | Out-Null
New-Item -ItemType Directory -Force -Path "$StagingDir\templates" | Out-Null
New-Item -ItemType Directory -Force -Path "$StagingDir\examples" | Out-Null
New-Item -ItemType Directory -Force -Path "$StagingDir\docs" | Out-Null

# Copy main binary
Copy-Item $ExePath "$StagingDir\$ExeName"
Write-Host "  [+] $ExeName (CLI binary)" -ForegroundColor Gray

# Copy server binary if present
$ServerExeName = if ($IsWindows -or ($env:OS -like "*Windows*")) { "j2v-server.exe" } else { "j2v-server" }
$ServerExePath = Join-Path $BinaryDir $ServerExeName
if (Test-Path $ServerExePath) {
    Copy-Item $ServerExePath "$StagingDir\$ServerExeName"
    Write-Host "  [+] $ServerExeName (HTTP Server & Asynchronous Queue)" -ForegroundColor Gray
}

# Copy live preview desktop app
if ($PreviewExePath -and (Test-Path $PreviewExePath)) {
    Copy-Item $PreviewExePath "$StagingDir\$PreviewExeName"
    Write-Host "  [+] $PreviewExeName (Live Preview desktop utility)" -ForegroundColor Gray
} elseif (-not $SkipBuild) {
    Write-Error "Preview executable ($PreviewExeName) not found in: $($PreviewSearchDirs -join ', ')"
    exit 1
} else {
    Write-Warning "Preview executable ($PreviewExeName) not found; skipping."
}

# Copy extensions
if (Test-Path $MathLibPath) {
    Copy-Item $MathLibPath "$StagingDir\extensions\$MathLibName"
    Write-Host "  [+] extensions\$MathLibName" -ForegroundColor Gray
} else {
    Write-Warning "Math extension library not found at: $MathLibPath"
}

if (Test-Path $ThreeDLibPath) {
    Copy-Item $ThreeDLibPath "$StagingDir\extensions\$ThreeDLibName"
    Write-Host "  [+] extensions\$ThreeDLibName" -ForegroundColor Gray
} else {
    Write-Warning "3D extension library not found at: $ThreeDLibPath"
}

# Copy bundled font assets
if (Test-Path "$RepoRoot\assets\fonts") {
    Copy-Item -Recurse "$RepoRoot\assets\fonts" "$StagingDir\assets\fonts"
    Write-Host "  [+] assets\fonts (Google Sans, Noto Sans Mono, CJK, Emoji, Symbols)" -ForegroundColor Gray
} else {
    Write-Error "assets\fonts directory is missing from repository!"
    exit 1
}

# Copy bundled templates
if (Test-Path "$RepoRoot\templates") {
    Copy-Item -Recurse "$RepoRoot\templates\*" "$StagingDir\templates\"
    Write-Host "  [+] templates (Device mockups: iphone, android, desktop, computer, laptop, tablet, browser)" -ForegroundColor Gray
}

# Copy LICENSE
if (Test-Path "$RepoRoot\LICENSE") {
    Copy-Item "$RepoRoot\LICENSE" "$StagingDir\LICENSE"
    Write-Host "  [+] LICENSE" -ForegroundColor Gray
}

# Copy extension license notices (RaTeX MIT + KaTeX OFL)
if (Test-Path "$RepoRoot\licenses") {
    Copy-Item -Recurse "$RepoRoot\licenses" "$StagingDir\licenses"
    Write-Host "  [+] licenses (RaTeX / KaTeX notices)" -ForegroundColor Gray
}

# Generate / Copy THIRD_PARTY_LICENSES.md
$GenScript = Join-Path $RepoRoot "scripts\generate-third-party-licenses.py"
if (Test-Path $GenScript) {
    try {
        & python $GenScript --output "$StagingDir\THIRD_PARTY_LICENSES.md" | Out-Null
        Write-Host "  [+] THIRD_PARTY_LICENSES.md (generated)" -ForegroundColor Gray
    } catch {
        if (Test-Path "$RepoRoot\THIRD_PARTY_LICENSES.md") {
            Copy-Item "$RepoRoot\THIRD_PARTY_LICENSES.md" "$StagingDir\THIRD_PARTY_LICENSES.md"
            Write-Host "  [+] THIRD_PARTY_LICENSES.md (copied fallback)" -ForegroundColor Gray
        }
    }
} elseif (Test-Path "$RepoRoot\THIRD_PARTY_LICENSES.md") {
    Copy-Item "$RepoRoot\THIRD_PARTY_LICENSES.md" "$StagingDir\THIRD_PARTY_LICENSES.md"
    Write-Host "  [+] THIRD_PARTY_LICENSES.md (copied)" -ForegroundColor Gray
}

# Copy documentation
if (Test-Path "$RepoRoot\docs") {
    Copy-Item -Recurse "$RepoRoot\docs\*" "$StagingDir\docs\"
    # Internal design plans are never distributed.
    if (Test-Path "$StagingDir\docs\plans") {
        Remove-Item -Recurse -Force "$StagingDir\docs\plans"
    }
    Write-Host "  [+] docs (User guide, tutorials, and Diataxis reference)" -ForegroundColor Gray
}

# Copy curated examples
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
        Copy-Item $src "$StagingDir\examples\"
        Write-Host "  [+] examples\$ex" -ForegroundColor Gray
    }
}

# Copy example assets if needed
if (Test-Path "$RepoRoot\examples\assets") {
    Copy-Item -Recurse "$RepoRoot\examples\assets" "$StagingDir\examples\assets"
    Write-Host "  [+] examples\assets" -ForegroundColor Gray
}

# Generate QUICKSTART.md
$QuickstartContent = @"
# J2V Portable Distribution (v$Version)

Welcome to **J2V** — the native, ultra-high-performance JSON-to-Video engine written in Rust and Google Skia.

This portable distribution contains everything required to run J2V without installing any runtimes or compilers.

---

## Directory Structure

````
$PackageName/
├── $ExeName               # Standalone J2V executable
├── $ServerExeName        # HTTP Server & asynchronous queue
├── $PreviewExeName       # Live Desktop Preview utility (invoked via 'j2v preview')
├── extensions/          # Dynamic C-ABI extensions (RaTeX math & 3D rendering)
│   ├── $MathLibName
│   └── $ThreeDLibName
├── assets/
│   └── fonts/          # Bundled zero-copy variable fonts (Google Sans, Noto Mono, CJK, Emoji)
├── templates/           # Bundled device mockups & reusable templates (iphone, android, desktop, etc.)
├── examples/            # Ready-to-run demo projects
├── docs/                # Comprehensive documentation, API references, and tutorials
├── QUICKSTART.md        # This file
├── LICENSE              # J2V License (ThinTake (OPC) Private Limited)
├── licenses/            # RaTeX MIT and KaTeX SIL OFL notices
└── THIRD_PARTY_LICENSES.md # Third-party notices and open-source licenses
````

---

## Quickstart (Zero Installation)

Open a terminal (PowerShell, Command Prompt, or Bash) in this folder:

### 1. Verify Installation
```bash
./$ExeName --version
./$ExeName --help
```

### 2. Validate a Project
Check syntax, layout box models, CSS properties, and timeline references:
```bash
./$ExeName validate examples/showcase.json
```

### 3. Extract a Single Frame Preview (Sub-Second)
Render any point on the video timeline directly to PNG, JPEG, or WebP:
```bash
./$ExeName frame examples/showcase.json -t 1.0s -o preview.png
```

### 4. Generate a Multi-Frame Filmstrip / Contact Sheet
Inspect transitions and visual timing without rendering a full video:
```bash
./$ExeName strip examples/showcase.json -n 6 -c 3 -o filmstrip.png
```

### 5. Launch Live Desktop Preview
Inspect playback, scrub frames, and adjust preview quality interactively:
```bash
./$ExeName preview examples/showcase.json
```

### 6. Render Video (MP4 / WebM)
Render full streaming video with 48kHz audio synchronization:
```bash
./$ExeName render examples/showcase.json -o showcase.mp4
```

> **FFmpeg Note**:
> - Commands like `validate`, `inspect`, `duration`, `frame`, `strip`, `preview`, `docs`, and `mcp` run **100% natively** without FFmpeg.
> - Full streaming video rendering (`j2v render`) requires FFmpeg installed on your `PATH`.
>   - **Windows**: `winget install Gyan.FFmpeg`
>   - **macOS**: `brew install ffmpeg`
>   - **Linux**: `sudo apt install ffmpeg` or `sudo dnf install ffmpeg`

---

## Model Context Protocol (MCP) Pair Programming

J2V includes a built-in MCP server for AI coding assistants (Claude Desktop, Cursor, Antigravity, OpenCode).

### Claude Desktop Configuration (`claude_desktop_config.json`)
```json
{
  "mcpServers": {
    "j2v": {
      "command": "C:\\path\\to\\$PackageName\\$ExeName",
      "args": ["mcp"]
    }
  }
}
```

### Cursor Configuration (`Settings -> Features -> MCP`)
- **Name**: `j2v`
- **Type**: `command`
- **Command**: `C:\path\to\$PackageName\$ExeName mcp`

---

## Embedded Documentation Commands

The `$ExeName` binary has full documentation built-in:
```bash
# Browse documentation index
./$ExeName docs list

# View node documentation
./$ExeName nodes list

# View CSS style properties
./$ExeName styles list

# Search documentation
./$ExeName docs search "spring easing"
```

Enjoy rendering videos at native Rust speed!
"@

$QuickstartPath = Join-Path $StagingDir "QUICKSTART.md"
Set-Content -Path $QuickstartPath -Value $QuickstartContent -Encoding UTF8
Write-Host "  [+] QUICKSTART.md" -ForegroundColor Gray

# Also copy top-level README.md
if (Test-Path "$RepoRoot\README.md") {
    Copy-Item "$RepoRoot\README.md" "$StagingDir\README.md"
    Write-Host "  [+] README.md" -ForegroundColor Gray
}

# 6. Verify Self-Contained Execution
Write-Host "`n--> Verifying standalone execution in distribution folder..." -ForegroundColor Yellow
$VerifyExe = Join-Path $StagingDir $ExeName
$VerifyVersion = & $VerifyExe --version
Write-Host "Verified binary execution: $VerifyVersion" -ForegroundColor Green

# 7. Compress into ZIP Archive
if (-not $NoZip) {
    $ZipPath = Join-Path $DistRoot "$PackageName.zip"
    Write-Host "`n--> Compressing archive to: $ZipPath" -ForegroundColor Yellow

    if (Test-Path $ZipPath) {
        Remove-Item -Force $ZipPath
    }

    Compress-Archive -Path "$StagingDir\*" -DestinationPath $ZipPath -Force

    $ZipSizeMB = [math]::Round(((Get-Item $ZipPath).Length / 1MB), 2)
    Write-Host "==========================================================" -ForegroundColor Green
    Write-Host " [SUCCESS] Distribution Package Created!" -ForegroundColor Green
    Write-Host " Package Directory : $StagingDir" -ForegroundColor White
    Write-Host " Portable Archive  : $ZipPath ($ZipSizeMB MB)" -ForegroundColor White
    Write-Host "==========================================================" -ForegroundColor Green
} else {
    Write-Host "==========================================================" -ForegroundColor Green
    Write-Host " [SUCCESS] Distribution Directory Assembled (-NoZip)!" -ForegroundColor Green
    Write-Host " Directory: $StagingDir" -ForegroundColor White
    Write-Host "==========================================================" -ForegroundColor Green
}
