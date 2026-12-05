# syntax=docker/dockerfile:1.7
# ==============================================================================
# Stage 1: Build Binaries & Extensions
#
# Caching strategy (BuildKit cache mounts):
#   - /usr/local/cargo/registry + /usr/local/cargo/git persist downloaded
#     crates between builds, so dependency downloads are not repeated.
#   - /build persists the Cargo target dir between builds, so unchanged
#     crates (incl. the ~870-crate dependency tree) are NOT recompiled.
#     Only crates affected by a source edit rebuild.
#     NOTE: cache-mounted paths are invisible to later stages, so the final
#     artifacts are copied to /out/ before the RUN step ends.
#   - Each build platform gets its own target dir via TARGETARCH, so
#     multi-arch builds (linux/amd64,linux/arm64) cannot collide.
#   - Skia itself is NOT the bottleneck on Linux: rust-skia publishes a
#     prebuilt binary for this exact feature set (~24 MB download), so the
#     multi-hour C++ Skia compile is skipped automatically.
# ==============================================================================
FROM rust:1-bookworm AS builder

ARG CARGO_BUILD_JOBS=4
ARG SKIA_NINJA_JOBS=2
ARG TARGETARCH

# Install C/C++ toolchain, Clang/LLVM, Ninja, Fontconfig, EGL/GL, and build essentials
# lld speeds up linking of the large release artifacts (j2v, j2v-server, .so plugins)
RUN apt-get update && apt-get install -y --no-install-recommends \
    clang \
    llvm \
    libclang-dev \
    ninja-build \
    python3 \
    git \
    pkg-config \
    libfontconfig1-dev \
    libfreetype6-dev \
    libgl-dev \
    libegl-dev \
    libgles-dev \
    libx11-dev \
    libwayland-dev \
    libssl-dev \
    cmake \
    ca-certificates \
    curl \
    lld \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /usr/src/j2v

# Wrapper script to restrict ninja concurrency (Skia C++ fallback path only —
# normally the prebuilt Skia binary is downloaded) to prevent container OOM
# killer during C++ compilation
RUN printf '#!/bin/sh\nexec /usr/bin/ninja -j "$SKIA_NINJA_JOBS" "$@"\n' > /usr/local/bin/ninja-lowmem && \
    chmod +x /usr/local/bin/ninja-lowmem

ENV SKIA_NINJA_COMMAND="/usr/local/bin/ninja-lowmem" \
    CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS}" \
    RUSTFLAGS="-C link-arg=-fuse-ld=lld"

# Copy workspace source files.
# NOTE: top-level assets/ is intentionally NOT copied here — nothing at
# compile time reads it (only crates/j2v-render/assets/* and docs/, which are
# covered by crates/ and docs/). The runtime stage copies assets/fonts
# straight from the build context.
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
COPY vendor/ vendor/
COPY docs/ docs/
COPY templates/ templates/

# Build release binaries (CLI & HTTP Server) and dynamic extensions (RaTeX Math & 3D).
# --locked keeps the build reproducible from Cargo.lock.
# Artifacts are staged to /out/ because /build is a cache mount and cannot be
# referenced by COPY --from in later stages.
RUN --mount=type=cache,id=j2v-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=j2v-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=j2v-build-cache,target=/build \
    CARGO_TARGET_DIR=/build/${TARGETARCH} \
    cargo build --release --locked -p j2v-cli -p j2v-server -p j2v-math -p j2v-3d && \
    mkdir -p /out && \
    cp /build/${TARGETARCH}/release/j2v \
       /build/${TARGETARCH}/release/j2v-server \
       /build/${TARGETARCH}/release/libj2v_math.so \
       /build/${TARGETARCH}/release/libj2v_3d.so \
       /out/

# ==============================================================================
# Stage 1b: Optional Linux Distribution Builder (adds desktop j2v-preview binary)
# Used by scripts/package-linux-docker.{ps1,sh}; headless `runtime` builds skip it.
# ==============================================================================
FROM builder AS builder-dist

RUN apt-get update && apt-get install -y --no-install-recommends \
    libasound2-dev \
    libxkbcommon-dev \
 && rm -rf /var/lib/apt/lists/*

COPY apps/j2v-preview/ apps/j2v-preview/

RUN --mount=type=cache,id=j2v-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=j2v-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=j2v-build-cache,target=/build \
    CARGO_TARGET_DIR=/build/${TARGETARCH} \
    cargo build --release --locked --manifest-path apps/j2v-preview/Cargo.toml && \
    cp /build/${TARGETARCH}/release/j2v-preview /out/j2v-preview

# ==============================================================================
# Stage 2: Minimal Production Runtime
# ==============================================================================
FROM debian:bookworm-slim AS runtime

# Install FFmpeg, Fontconfig, EGL/GL runtime, CA certificates, and curl for healthchecks
RUN apt-get update && apt-get install -y --no-install-recommends \
    ffmpeg \
    fontconfig \
    libfontconfig1 \
    libfreetype6 \
    libgl1 \
    libegl1 \
    libgles2 \
    libx11-6 \
    ca-certificates \
    curl \
 && rm -rf /var/lib/apt/lists/*

# Setup application and data directories
WORKDIR /app
RUN mkdir -p /app/extensions /app/assets /data/artifacts /data/assets /data/projects /data/cache/tts

# Copy binaries and dynamic extension plugins (staged to /out by the builder,
# since the Cargo target dir is a cache mount and not addressable here)
COPY --from=builder /out/j2v /app/j2v
COPY --from=builder /out/j2v-server /app/j2v-server
COPY --from=builder /out/libj2v_math.so /app/extensions/
COPY --from=builder /out/libj2v_3d.so /app/extensions/

# Copy bundled fonts and register with system fontconfig
COPY assets/fonts /app/assets/fonts
RUN fc-cache -f /app/assets/fonts

# Copy bundled templates (device mockups: iphone, android, desktop, etc.)
COPY templates/ /app/templates/

# Configure default server environment
ENV J2V_HOST="0.0.0.0" \
    J2V_PORT="8080" \
    J2V_RENDER_TIMEOUT="1800" \
    J2V_BIN="/app/j2v" \
    J2V_ARTIFACTS_DIR="/data/artifacts" \
    J2V_ASSETS_DIR="/data/assets" \
    J2V_PROJECTS_DIR="/data/projects" \
    J2V_TTS_CACHE_DIR="/data/cache/tts" \
    J2V_3D_PLUGIN="/app/extensions/libj2v_3d.so"

# Working directory where renders resolve assets
WORKDIR /data

# Default port
EXPOSE 8080

# Volume for persisted artifacts and assets
VOLUME ["/data"]

# Health check probe
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
  CMD curl -f http://localhost:8080/health || exit 1

# Start the J2V HTTP Server & MCP task queue
ENTRYPOINT ["/app/j2v-server"]
CMD ["--host", "0.0.0.0", "--port", "8080"]
