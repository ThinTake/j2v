# ==============================================================================
# Stage 1: Build Binaries & Extensions
# ==============================================================================
FROM rust:1-bookworm AS builder

# Install C/C++ toolchain, Clang/LLVM, Ninja, Fontconfig, EGL/GL, and build essentials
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
 && rm -rf /var/lib/apt/lists/*

WORKDIR /usr/src/j2v

# Copy workspace source files
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
COPY vendor/ vendor/
COPY assets/ assets/
COPY docs/ docs/

# Wrapper script to restrict ninja concurrency to 2 to prevent container OOM killer during C++ compilation
RUN printf '#!/bin/sh\nexec /usr/bin/ninja -j 2 "$@"\n' > /usr/local/bin/ninja-lowmem && \
    chmod +x /usr/local/bin/ninja-lowmem

ENV SKIA_NINJA_COMMAND="/usr/local/bin/ninja-lowmem"
ENV CARGO_BUILD_JOBS=2

# Build release binaries (CLI & HTTP Server) and dynamic extensions (Typst Math & 3D)
RUN cargo build --release -p j2v-cli -p j2v-server -p j2v-math -p j2v-3d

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
RUN mkdir -p /app/extensions /app/assets /data/artifacts /data/assets

# Copy binaries and dynamic extension plugins
COPY --from=builder /usr/src/j2v/target/release/j2v /app/j2v
COPY --from=builder /usr/src/j2v/target/release/j2v-server /app/j2v-server
COPY --from=builder /usr/src/j2v/target/release/libj2v_math.so /app/extensions/
COPY --from=builder /usr/src/j2v/target/release/libj2v_3d.so /app/extensions/

# Copy bundled fonts and register with system fontconfig
COPY assets/fonts /app/assets/fonts
RUN fc-cache -f /app/assets/fonts

# Configure default server environment
ENV J2V_HOST="0.0.0.0" \
    J2V_PORT="8080" \
    J2V_BIN="/app/j2v" \
    J2V_ARTIFACTS_DIR="/data/artifacts" \
    J2V_ASSETS_DIR="/data/assets" \
    J2V_MATH_PLUGIN="/app/extensions/libj2v_math.so" \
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
