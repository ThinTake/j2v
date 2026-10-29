# syntax=docker/dockerfile:1

# ==============================================================================
# Stage 1: Build Binaries & Extensions
# ==============================================================================
FROM rust:1-bookworm AS builder

# Install C/C++ toolchain, Clang/LLVM, Ninja, Fontconfig, and build essentials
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
    libssl-dev \
    cmake \
    ca-certificates \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /usr/src/j2v

# Copy workspace source files
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
COPY vendor/ vendor/
COPY assets/ assets/

# Build release binaries (CLI & HTTP Server) and dynamic extensions (Typst Math & 3D)
ENV RUSTFLAGS="-C target-feature=-crt-static"
RUN cargo build --release -p j2v-cli -p j2v-server -p j2v-math -p j2v-3d

# ==============================================================================
# Stage 2: Minimal Production Runtime
# ==============================================================================
FROM debian:bookworm-slim AS runtime

# Install FFmpeg, Fontconfig, CA certificates, and curl for healthchecks
RUN apt-get update && apt-get install -y --no-install-recommends \
    ffmpeg \
    fontconfig \
    libfontconfig1 \
    libfreetype6 \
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
