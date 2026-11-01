#!/usr/bin/env bash
# ==============================================================================
# J2V Docker Image Builder & Registry Pusher (Bash / Linux / macOS / WSL)
#
# Builds the production j2v-server image (Dockerfile) and pushes it to a
# custom container registry (GHCR, Docker Hub, private registry, ...).
#
#   Registry / image / tag can be passed as flags or environment variables:
#     J2V_DOCKER_REGISTRY   e.g. ghcr.io/hardik-choudhary
#     J2V_DOCKER_IMAGE      default: j2v-server
#     J2V_DOCKER_TAG        default: v<version from Cargo.toml>
#     J2V_DOCKER_PLATFORM   e.g. linux/amd64 or linux/amd64,linux/arm64
#     J2V_DOCKER_JOBS       parallel cargo jobs inside the build (default: 4)
#
# Build caching: the Dockerfile uses BuildKit cache mounts for the Cargo
# registry and target dir, so repeat builds only recompile changed crates.
# Do NOT run 'docker builder prune' if you want fast rebuilds — it wipes
# these caches. --registry-cache additionally shares layer cache via the
# registry (useful for CI / other machines; cache mounts themselves are
# local-only and never exported).
# ==============================================================================
set -euo pipefail

REGISTRY="${J2V_DOCKER_REGISTRY:-}"
IMAGE="${J2V_DOCKER_IMAGE:-j2v-server}"
TAG="${J2V_DOCKER_TAG:-}"
PUSH=true
TAG_LATEST=true
PLATFORM="${J2V_DOCKER_PLATFORM:-}"
DOCKERFILE="Dockerfile"
JOBS="${J2V_DOCKER_JOBS:-4}"
REGISTRY_CACHE=false

while [[ $# -gt 0 ]]; do
  case "$1" in
    --registry)
      REGISTRY="$2"
      shift 2
      ;;
    --image)
      IMAGE="$2"
      shift 2
      ;;
    --tag)
      TAG="$2"
      shift 2
      ;;
    --no-push)
      PUSH=false
      shift
      ;;
    --no-latest)
      TAG_LATEST=false
      shift
      ;;
    --platform)
      PLATFORM="$2"
      shift 2
      ;;
    --dockerfile)
      DOCKERFILE="$2"
      shift 2
      ;;
    --jobs)
      JOBS="$2"
      shift 2
      ;;
    --registry-cache)
      REGISTRY_CACHE=true
      shift
      ;;
    -h|--help)
      echo "Usage: ./scripts/docker-push.sh [OPTIONS]"
      echo "  --registry <host[/owner]>  Target registry, e.g. ghcr.io/hardik-choudhary"
      echo "                              (env: J2V_DOCKER_REGISTRY; empty = local image only)"
      echo "  --image <name>              Image name (default: j2v-server, env: J2V_DOCKER_IMAGE)"
      echo "  --tag <tag>                 Image tag (default: v<version>, env: J2V_DOCKER_TAG)"
      echo "  --no-push                   Build only, do not push"
      echo "  --no-latest                 Do not also tag/push ':latest'"
      echo "  --platform <list>           Build platforms, e.g. linux/amd64,linux/arm64"
      echo "                              (env: J2V_DOCKER_PLATFORM; multi-arch implies --push via buildx)"
      echo "  --dockerfile <path>         Dockerfile to use (default: Dockerfile)"
      echo "  --jobs <n>                  Parallel cargo jobs in build (default: 4, env: J2V_DOCKER_JOBS)"
      echo "  --registry-cache            Share layer cache via '<repo>:buildcache'"
      echo "                              (type=registry cache-from/to; requires --registry)"
      echo ""
      echo "Login first, e.g.: echo \"\$CR_PAT\" | docker login ghcr.io -u <user> --password-stdin"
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
echo " J2V Docker Image Builder & Pusher (Unix)"
echo "=========================================================="

# 1. Resolve tag from workspace version when not given
if [[ -z "${TAG}" ]]; then
  VERSION=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
  TAG="v${VERSION:-0.1.0}"
fi

# 2. Compose image references
if [[ -n "${REGISTRY}" ]]; then
  REF="${REGISTRY%/}/${IMAGE}:${TAG}"
else
  REF="${IMAGE}:${TAG}"
fi
LATEST_REF="${REF%:*}:latest"

echo "Dockerfile   : ${DOCKERFILE}"
echo "Image Ref    : ${REF}"
if [ "${TAG_LATEST}" = true ]; then
  echo "Also tagged  : ${LATEST_REF}"
fi
echo "Push         : ${PUSH}"
echo "Build jobs   : ${JOBS}"
if [[ -n "${PLATFORM}" ]]; then
  echo "Platform(s)  : ${PLATFORM}"
fi
if [ "${REGISTRY_CACHE}" = true ]; then
  echo "Registry cache: ${REF%:*}:buildcache"
fi

command -v docker >/dev/null 2>&1 || { echo "Error: 'docker' CLI not found on PATH."; exit 1; }
docker buildx version >/dev/null 2>&1 || { echo "Error: 'docker buildx' is required (Docker Engine 24+ with BuildKit)."; exit 1; }

if [ "${REGISTRY_CACHE}" = true ] && [[ -z "${REGISTRY}" ]]; then
  echo "Error: --registry-cache shares cache via the registry, so --registry (or \$J2V_DOCKER_REGISTRY) is required."
  exit 1
fi

if [[ -n "${PLATFORM}" && "${PLATFORM}" == *"arm64"* ]]; then
  echo "WARNING: arm64 on a non-ARM host builds under QEMU emulation and can take 5-10x longer." >&2
  echo "WARNING: Build amd64 locally; build arm64 on native hardware or CI." >&2
fi

CACHE_REF=""
if [ "${REGISTRY_CACHE}" = true ]; then
  CACHE_REF="${REF%:*}:buildcache"
fi

BUILD_START=$(date +%s)

# 3. Multi-arch requires buildx + push (images cannot be loaded locally)
if [[ "${PLATFORM}" == *","* ]]; then
  if [ "${PUSH}" = false ]; then
    echo "Error: multi-platform builds (--platform with ',') require pushing; drop --no-push."
    exit 1
  fi
  echo "--> Building multi-arch image with buildx and pushing..."
  BUILD_ARGS+=(--platform "${PLATFORM}" -f "${DOCKERFILE}" --build-arg "CARGO_BUILD_JOBS=${JOBS}" -t "${REF}")
  if [ "${TAG_LATEST}" = true ]; then
    BUILD_ARGS+=(-t "${LATEST_REF}")
  fi
  if [ "${REGISTRY_CACHE}" = true ]; then
    BUILD_ARGS+=(--cache-from "type=registry,ref=${CACHE_REF}" --cache-to "type=registry,ref=${CACHE_REF},mode=max")
  fi
  BUILD_ARGS+=(--push .)
  docker "${BUILD_ARGS[@]}"
else
  echo "--> Building image with buildx (--load)..."
  BUILD_ARGS=(buildx build --load -f "${DOCKERFILE}" --build-arg "CARGO_BUILD_JOBS=${JOBS}" -t "${REF}")
  if [ "${TAG_LATEST}" = true ]; then
    BUILD_ARGS+=(-t "${LATEST_REF}")
  fi
  if [[ -n "${PLATFORM}" ]]; then
    BUILD_ARGS+=(--platform "${PLATFORM}")
  fi
  if [ "${REGISTRY_CACHE}" = true ]; then
    BUILD_ARGS+=(--cache-from "type=registry,ref=${CACHE_REF}" --cache-to "type=registry,ref=${CACHE_REF},mode=max")
  fi
  BUILD_ARGS+=(.)
  docker "${BUILD_ARGS[@]}"

  # 4. Push (needs a registry; otherwise the image stays local)
  if [ "${PUSH}" = true ]; then
    if [[ -z "${REGISTRY}" ]]; then
      echo "Error: --registry is required to push (or set J2V_DOCKER_REGISTRY)."
      echo "Hint: login first, e.g. echo \"\$CR_PAT\" | docker login ghcr.io -u <user> --password-stdin"
      exit 1
    fi
    echo "--> Pushing ${REF} ..."
    docker push "${REF}" || {
      echo "Push failed. Did you 'docker login ${REGISTRY}' first?"
      exit 1
    }
    if [ "${TAG_LATEST}" = true ]; then
      echo "--> Pushing ${LATEST_REF} ..."
      docker push "${LATEST_REF}" || {
        echo "Push failed. Did you 'docker login ${REGISTRY}' first?"
        exit 1
      }
    fi
  else
    echo "--> Skipping push (--no-push specified). Image available locally as ${REF}"
  fi
fi

BUILD_END=$(date +%s)
echo "Build took     : $(( (BUILD_END - BUILD_START) / 3600 ))h$(( ((BUILD_END - BUILD_START) % 3600) / 60 ))m$(( (BUILD_END - BUILD_START) % 60 ))s"

echo "=========================================================="
echo " [SUCCESS] ${REF}"
echo "=========================================================="
