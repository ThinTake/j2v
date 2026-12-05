#!/usr/bin/env bash
# ==============================================================================
# J2V Portable Distribution Packager (Bash / Linux / macOS)
# ==============================================================================
set -euo pipefail

PROFILE="release"
SKIP_BUILD=false
NO_ZIP=false
OUTPUT_DIR="dist"
TARGET=""

# Parse command line options
while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile)
      PROFILE="$2"
      shift 2
      ;;
    --skip-build)
      SKIP_BUILD=true
      shift
      ;;
    --no-zip)
      NO_ZIP=true
      shift
      ;;
    --output-dir)
      OUTPUT_DIR="$2"
      shift 2
      ;;
    --target)
      TARGET="$2"
      shift 2
      ;;
    -h|--help)
      echo "Usage: ./scripts/package.sh [OPTIONS]"
      echo "  --profile <release|dev>   Cargo build profile (default: release)"
      echo "  --skip-build              Skip cargo build step"
      echo "  --no-zip                  Assemble folder only, do not create zip/tarball"
      echo "  --output-dir <path>       Output directory (default: dist)"
      echo "  --target <triple>         Rust target triple"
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
echo " J2V Portable Distribution Packager (Unix)"
echo "=========================================================="

# 1. Read version from Cargo.toml
VERSION=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
if [[ -z "${VERSION}" ]]; then
  VERSION="0.1.0"
fi

# 2. Determine Platform and Architecture
OS_NAME="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"
case "${ARCH}" in
  x86_64|amd64) ARCH="x64" ;;
  aarch64|arm64) ARCH="arm64" ;;
esac

if [[ -n "${TARGET}" ]]; then
  TARGET_ARCH="${TARGET}"
else
  TARGET_ARCH="${OS_NAME}-${ARCH}"
fi

PACKAGE_NAME="j2v-v${VERSION}-${TARGET_ARCH}"
echo "Target Package : ${PACKAGE_NAME}"
echo "Cargo Profile  : ${PROFILE}"

# 3. Compile CLI and Dynamic Extensions
if [ "${SKIP_BUILD}" = false ]; then
  echo "--> Compiling binaries and dynamic extensions (${PROFILE})..."
  BUILD_ARGS=("build")
  if [ "${PROFILE}" = "release" ]; then
    BUILD_ARGS+=("--release")
  fi
  if [ -n "${TARGET}" ]; then
    BUILD_ARGS+=("--target" "${TARGET}")
  fi
  BUILD_ARGS+=("-p" "j2v-cli" "-p" "j2v-server" "-p" "j2v-math" "-p" "j2v-3d")

  cargo "${BUILD_ARGS[@]}"

  echo "--> Compiling live preview desktop app (${PROFILE})..."
  PREVIEW_BUILD_ARGS=("build" "--manifest-path" "${REPO_ROOT}/apps/j2v-preview/Cargo.toml")
  if [ "${PROFILE}" = "release" ]; then
    PREVIEW_BUILD_ARGS+=("--release")
  fi
  if [ -n "${TARGET}" ]; then
    PREVIEW_BUILD_ARGS+=("--target" "${TARGET}")
  fi
  cargo "${PREVIEW_BUILD_ARGS[@]}"
else
  echo "--> Skipping cargo build (--skip-build specified)..."
fi

# 4. Locate Compiled Binaries
PROFILE_DIR="${PROFILE}"
if [ "${PROFILE}" = "dev" ]; then
  PROFILE_DIR="debug"
fi

if [ -n "${TARGET}" ]; then
  BINARY_DIR="target/${TARGET}/${PROFILE_DIR}"
else
  BINARY_DIR="target/${PROFILE_DIR}"
fi

if [ ! -d "${BINARY_DIR}" ] && [ -n "${CARGO_TARGET_DIR:-}" ]; then
  if [ -n "${TARGET}" ]; then
    BINARY_DIR="${CARGO_TARGET_DIR}/${TARGET}/${PROFILE_DIR}"
  else
    BINARY_DIR="${CARGO_TARGET_DIR}/${PROFILE_DIR}"
  fi
fi

EXE_NAME="j2v"
if [ "${OS_NAME}" = "darwin" ]; then
  MATH_LIB="libj2v_math.dylib"
  THREE_D_LIB="libj2v_3d.dylib"
else
  MATH_LIB="libj2v_math.so"
  THREE_D_LIB="libj2v_3d.so"
fi

EXE_PATH="${BINARY_DIR}/${EXE_NAME}"
MATH_PATH="${BINARY_DIR}/${MATH_LIB}"
THREE_D_PATH="${BINARY_DIR}/${THREE_D_LIB}"

PREVIEW_EXE_NAME="j2v-preview"
PREVIEW_EXE_PATH="${BINARY_DIR}/${PREVIEW_EXE_NAME}"
if [ ! -f "${PREVIEW_EXE_PATH}" ]; then
  if [ -n "${TARGET}" ]; then
    PREVIEW_ALT="apps/j2v-preview/target/${TARGET}/${PROFILE_DIR}/${PREVIEW_EXE_NAME}"
  else
    PREVIEW_ALT="apps/j2v-preview/target/${PROFILE_DIR}/${PREVIEW_EXE_NAME}"
  fi
  if [ -f "${PREVIEW_ALT}" ]; then
    PREVIEW_EXE_PATH="${PREVIEW_ALT}"
  fi
fi

if [ ! -f "${EXE_PATH}" ]; then
  echo "Error: Binary not found at ${EXE_PATH}"
  exit 1
fi

# 5. Assemble Distribution Directory
STAGING_DIR="${OUTPUT_DIR}/${PACKAGE_NAME}"
echo "--> Assembling distribution tree at: ${STAGING_DIR}"

rm -rf "${STAGING_DIR}"
mkdir -p "${STAGING_DIR}/extensions"
mkdir -p "${STAGING_DIR}/assets"
mkdir -p "${STAGING_DIR}/templates"
mkdir -p "${STAGING_DIR}/examples"
mkdir -p "${STAGING_DIR}/docs"

cp "${EXE_PATH}" "${STAGING_DIR}/${EXE_NAME}"
chmod +x "${STAGING_DIR}/${EXE_NAME}"

SERVER_EXE_PATH="${BINARY_DIR}/j2v-server"
if [ -f "${SERVER_EXE_PATH}" ]; then
  cp "${SERVER_EXE_PATH}" "${STAGING_DIR}/j2v-server"
  chmod +x "${STAGING_DIR}/j2v-server"
fi

if [ -f "${PREVIEW_EXE_PATH}" ]; then
  cp "${PREVIEW_EXE_PATH}" "${STAGING_DIR}/${PREVIEW_EXE_NAME}"
  chmod +x "${STAGING_DIR}/${PREVIEW_EXE_NAME}"
elif [ "${SKIP_BUILD}" = false ]; then
  echo "Error: Preview binary not found at ${PREVIEW_EXE_PATH}"
  exit 1
else
  echo "Warning: Preview binary not found at ${PREVIEW_EXE_PATH}; skipping."
fi

# Strip symbols if strip command is available and profile is release
if [ "${PROFILE}" = "release" ] && command -v strip >/dev/null 2>&1; then
  echo "--> Stripping symbols from release binaries..."
  strip "${STAGING_DIR}/${EXE_NAME}" || true
  [ -f "${STAGING_DIR}/j2v-server" ] && strip "${STAGING_DIR}/j2v-server" || true
  [ -f "${STAGING_DIR}/${PREVIEW_EXE_NAME}" ] && strip "${STAGING_DIR}/${PREVIEW_EXE_NAME}" || true
fi

if [ -f "${MATH_PATH}" ]; then
  cp "${MATH_PATH}" "${STAGING_DIR}/extensions/${MATH_LIB}"
  if [ "${PROFILE}" = "release" ] && command -v strip >/dev/null 2>&1; then
    strip "${STAGING_DIR}/extensions/${MATH_LIB}" || true
  fi
fi

if [ -f "${THREE_D_PATH}" ]; then
  cp "${THREE_D_PATH}" "${STAGING_DIR}/extensions/${THREE_D_LIB}"
  if [ "${PROFILE}" = "release" ] && command -v strip >/dev/null 2>&1; then
    strip "${STAGING_DIR}/extensions/${THREE_D_LIB}" || true
  fi
fi

# Copy fonts
if [ -d "assets/fonts" ]; then
  cp -r assets/fonts "${STAGING_DIR}/assets/"
fi

# Copy templates
if [ -d "templates" ]; then
  cp -r templates/* "${STAGING_DIR}/templates/"
fi

# Copy license and docs
[ -f "LICENSE" ] && cp "LICENSE" "${STAGING_DIR}/"
[ -d "licenses" ] && cp -r licenses "${STAGING_DIR}/"
[ -f "README.md" ] && cp "README.md" "${STAGING_DIR}/"
[ -d "docs" ] && cp -r docs/* "${STAGING_DIR}/docs/"
# Internal design plans are never distributed.
rm -rf "${STAGING_DIR}/docs/plans"

# Generate or copy THIRD_PARTY_LICENSES.md
if [ -f "scripts/generate-third-party-licenses.py" ] && command -v python3 >/dev/null 2>&1; then
  echo "--> Generating THIRD_PARTY_LICENSES.md..."
  python3 scripts/generate-third-party-licenses.py --output "${STAGING_DIR}/THIRD_PARTY_LICENSES.md" || {
    [ -f "THIRD_PARTY_LICENSES.md" ] && cp "THIRD_PARTY_LICENSES.md" "${STAGING_DIR}/"
  }
elif [ -f "THIRD_PARTY_LICENSES.md" ]; then
  cp "THIRD_PARTY_LICENSES.md" "${STAGING_DIR}/"
fi

# Copy curated examples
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
  if [ -f "examples/${ex}" ]; then
    cp "examples/${ex}" "${STAGING_DIR}/examples/"
  fi
done

if [ -d "examples/assets" ]; then
  cp -r examples/assets "${STAGING_DIR}/examples/"
fi

# Create QUICKSTART.md
cat << 'EOF' > "${STAGING_DIR}/QUICKSTART.md"
# J2V Portable Distribution

Welcome to **J2V** — the native, ultra-high-performance JSON-to-Video engine written in Rust and Google Skia.

This portable distribution contains everything required to run J2V without installing runtimes or compilers.

---

## Quickstart

Run directly from this directory:

### 1. Verify Installation
```bash
./j2v --version
./j2v --help
```

### 2. Validate a Project
```bash
./j2v validate examples/showcase.json
```

### 3. Render a Frame Snapshot
```bash
./j2v frame examples/showcase.json -t 1.0s -o preview.png
```

### 4. Generate Filmstrip Contact Sheet
```bash
./j2v strip examples/showcase.json -n 6 -c 3 -o filmstrip.png
```

### 5. Launch Live Desktop Preview
```bash
./j2v preview examples/showcase.json
```

### 6. Render Video (MP4 / WebM)
```bash
./j2v render examples/showcase.json -o showcase.mp4
```

> **FFmpeg Note**:
> `validate`, `frame`, `strip`, `preview`, `inspect`, `duration`, and `mcp` run 100% natively without FFmpeg.
> Full streaming video rendering (`j2v render`) requires FFmpeg installed on system PATH.

EOF

# 6. Verify Self-Contained Execution
echo "--> Verifying standalone execution in distribution folder..."
"${STAGING_DIR}/${EXE_NAME}" --version

# 7. Create Archive (.tar.gz or .zip)
if [ "${NO_ZIP}" = false ]; then
  mkdir -p "${OUTPUT_DIR}"
  ARCHIVE_PATH="${OUTPUT_DIR}/${PACKAGE_NAME}.tar.gz"
  tar -czf "${ARCHIVE_PATH}" -C "${OUTPUT_DIR}" "${PACKAGE_NAME}"
  echo "=========================================================="
  echo " [SUCCESS] Archive created: ${ARCHIVE_PATH}"
  echo "=========================================================="
fi
