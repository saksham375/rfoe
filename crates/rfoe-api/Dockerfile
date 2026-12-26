# syntax=docker.io/docker/dockerfile:1
# Multi-stage build for rfoe-api.
#
# Stage 1: Build the Rust binary (needs protoc for tonic-build)
# Stage 2: Run the binary in a minimal image

# ---------------------------------------------------------------
# Build stage
# ---------------------------------------------------------------
FROM rust:1.85-slim AS builder

WORKDIR /app

# Install protoc (required by tonic-build) and build essentials
RUN apt-get update && apt-get install -y \
    protobuf-compiler \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy dependency manifests first for better layer caching
WORKDIR /app/rfoe
COPY crates/rfoe-engine/Cargo.toml ./crates/rfoe-engine/Cargo.toml
COPY crates/rfoe-api/Cargo.toml ./crates/rfoe-api/Cargo.toml
COPY Cargo.toml ./Cargo.toml

# Create empty source files to pre-compile dependencies
RUN mkdir -p crates/rfoe-engine/src crates/rfoe-api/src
RUN echo "fn main() {}" > crates/rfoe-engine/src/lib.rs
RUN echo "fn main() {}" > crates/rfoe-api/src/main.rs
RUN cargo build --release 2>/dev/null || true

# Copy actual source code
COPY crates/rfoe-engine/ ./crates/rfoe-engine/
COPY crates/rfoe-api/ ./crates/rfoe-api/

# Build the release binary
RUN touch crates/rfoe-api/src/main.rs && cargo build --release -p rfoe-api

# ---------------------------------------------------------------
# Run stage
# ---------------------------------------------------------------
FROM debian:bookworm-slim AS runner

WORKDIR /app

# Install ca-certificates for TLS (needed by otel exporter, reqwest)
RUN apt-get update && apt-get install -y ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/rfoe/target/release/rfoe-api /app/rfoe-api

EXPOSE 8080 50051

ENV DATABASE_URL=postgres://rfoe:rfoe@postgres:5432/rfoe
ENV REDIS_URL=redis://redis:6379

CMD ["./rfoe-api"]
