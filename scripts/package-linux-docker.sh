#!/usr/bin/env bash
# ==============================================================================
# J2V Linux Docker Distribution Packager (Bash / WSL / Linux / macOS)
# ==============================================================================
set -euo pipefail

OUTPUT_DIR="dist"
SKIP_BUILD=false
IMAGE_NAME="j2v-linux-builder"
NO_ARCHIVE=false

while [[ $# -gt 0 ]]; do
  case "$1" in
    --skip-build)
      SKIP_BUILD=true
      shift
      ;;
    --output-dir)
      OUTPUT_DIR="$2"
      shift 2
      ;;
    --image-name)
      IMAGE_NAME="$2"
      shift 2
      ;;
    --no-archive)
      NO_ARCHIVE=true
      shift
      ;;
    -h|--help)
      echo "Usage: ./scripts/package-linux-docker.sh [OPTIONS]"
      echo "  --skip-build              Skip docker build step"
      echo "  --output-dir <path>       Output directory (default: dist)"
      echo "  --image-name <name>       Docker image tag (default: j2v-linux-builder)"
      echo "  --no-archive              Assemble folder only, do not create .tar.gz"
      exit 0
      ;;
    *)
      echo "Unknown argument: $1"
      exit 1
      ;;
  esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

echo "=========================================================="
echo " J2V Linux Docker Distribution Packager"
echo "=========================================================="

# 1. Verify Docker is running
if ! docker info >/dev/null 2>&1; then
  echo "Error: Docker daemon is not running. Please start Docker first."
  exit 1
fi

# 2. Read version from Cargo.toml
VERSION=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
if [[ -z "${VERSION}" ]]; then
  VERSION="0.1.0"
fi

PACKAGE_NAME="j2v-v${VERSION}-linux-x64"
STAGING_DIR="${OUTPUT_DIR}/${PACKAGE_NAME}"
CONVENIENCE_DIR="${OUTPUT_DIR}/linux"

echo "Package Name : ${PACKAGE_NAME}"
echo "Output Dir   : ${STAGING_DIR}"

# 3. Build Docker builder stage
if [ "${SKIP_BUILD}" = false ]; then
  echo "--> Building Linux binaries via Docker (${IMAGE_NAME})..."
  docker build --target builder-dist -t "${IMAGE_NAME}" .
  echo "--> Docker build completed successfully."
else
  echo "--> Skipping docker build (--skip-build specified)..."
fi

# 4. Prepare Staging Directory
echo "--> Preparing package directory structure..."
rm -rf "${STAGING_DIR}"
mkdir -p "${STAGING_DIR}/extensions"
mkdir -p "${STAGING_DIR}/assets"
mkdir -p "${STAGING_DIR}/templates"
mkdir -p "${STAGING_DIR}/examples"
mkdir -p "${STAGING_DIR}/docs"

# 5. Extract Binaries from Docker Container
echo "--> Extracting compiled Linux binaries from container..."
TEMP_CONTAINER="j2v-extract-$(date +%s%N | cut -b1-10)"
trap 'docker rm -f "${TEMP_CONTAINER}" >/dev/null 2>&1 || true' EXIT

docker create --name "${TEMP_CONTAINER}" "${IMAGE_NAME}" >/dev/null

docker cp "${TEMP_CONTAINER}:/out/j2v" "${STAGING_DIR}/j2v"
chmod +x "${STAGING_DIR}/j2v"
echo "  [+] j2v"

docker cp "${TEMP_CONTAINER}:/out/j2v-server" "${STAGING_DIR}/j2v-server"
chmod +x "${STAGING_DIR}/j2v-server"
echo "  [+] j2v-server"

docker cp "${TEMP_CONTAINER}:/out/j2v-preview" "${STAGING_DIR}/j2v-preview"
chmod +x "${STAGING_DIR}/j2v-preview"
echo "  [+] j2v-preview"

docker cp "${TEMP_CONTAINER}:/out/libj2v_math.so" "${STAGING_DIR}/extensions/libj2v_math.so"
echo "  [+] extensions/libj2v_math.so"

docker cp "${TEMP_CONTAINER}:/out/libj2v_3d.so" "${STAGING_DIR}/extensions/libj2v_3d.so"
echo "  [+] extensions/libj2v_3d.so"

# 6. Copy Assets, Templates, Docs, Examples
echo "--> Copying bundled assets and documentation..."
[ -d "assets/fonts" ] && cp -r assets/fonts "${STAGING_DIR}/assets/"
[ -d "templates" ] && cp -r templates/* "${STAGING_DIR}/templates/"
[ -d "docs" ] && cp -r docs/* "${STAGING_DIR}/docs/"
# Internal design plans are never distributed.
rm -rf "${STAGING_DIR}/docs/plans"

CURATED_EXAMPLES=(
  "showcase.json"
  "ratex-math-demo.json"
  "3d-demo.json"
  "text-showcase-test.json"
  "rich-code-demo.json"
  "transition-showcase.json"
  "color-animation-showcase.json"
  "narrator-demo.json"
)
for ex in "${CURATED_EXAMPLES[@]}"; do
  [ -f "examples/${ex}" ] && cp "examples/${ex}" "${STAGING_DIR}/examples/"
done
[ -d "examples/assets" ] && cp -r examples/assets "${STAGING_DIR}/examples/"

[ -f "LICENSE" ] && cp "LICENSE" "${STAGING_DIR}/"
[ -d "licenses" ] && cp -r licenses "${STAGING_DIR}/"
[ -f "README.md" ] && cp "README.md" "${STAGING_DIR}/"
[ -f "THIRD_PARTY_LICENSES.md" ] && cp "THIRD_PARTY_LICENSES.md" "${STAGING_DIR}/"

# QUICKSTART.md
cat << 'EOF' > "${STAGING_DIR}/QUICKSTART.md"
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
> Full video rendering (`./j2v render`) requires FFmpeg installed on your PATH:
> - **Debian/Ubuntu/WSL**: `sudo apt install ffmpeg`
> - **Fedora/RHEL**: `sudo dnf install ffmpeg`
> - **Arch Linux**: `sudo pacman -S ffmpeg`

---

## Model Context Protocol (MCP) Server
To run J2V as an MCP server:
```bash
./j2v mcp
```
Or start the HTTP server daemon:
```bash
./j2v-server
```
EOF

# Update convenience folder dist/linux
mkdir -p "${CONVENIENCE_DIR}"
cp -r "${STAGING_DIR}/"* "${CONVENIENCE_DIR}/"

# 7. Create .tar.gz archive
if [ "${NO_ARCHIVE}" = false ]; then
  ARCHIVE_PATH="${OUTPUT_DIR}/${PACKAGE_NAME}.tar.gz"
  echo "--> Creating archive: ${ARCHIVE_PATH}"
  tar -czf "${ARCHIVE_PATH}" -C "${OUTPUT_DIR}" "${PACKAGE_NAME}"
  echo "Archive created successfully."
fi

echo "=========================================================="
echo " [SUCCESS] Linux Distribution Packaged!"
echo " Directory   : ${STAGING_DIR}"
echo " Convenience : ${CONVENIENCE_DIR}"
echo "=========================================================="
