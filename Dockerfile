# syntax=docker/dockerfile:1
# Multi-stage Ubuntu 24.04 container image for Mulk (amd64 & arm64)
#
# Targets:
#   docker build --target toolchain -t mulk-toolchain:latest .
#   docker build --target runtime   -t mulk-runtime:latest .
#   docker build                    -t mulk-runtime:latest .

ARG UBUNTU_VERSION=24.04

FROM ubuntu:${UBUNTU_VERSION} AS builder
ENV DEBIAN_FRONTEND=noninteractive
ENV PATH="/root/.cargo/bin:${PATH}"

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    clang \
    lld \
    build-essential \
    pkg-config \
    libsqlite3-dev \
    libcurl4-openssl-dev \
    && rm -rf /var/lib/apt/lists/* \
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
       | sh -s -- -y --profile minimal --default-toolchain stable

WORKDIR /src
COPY stage0 ./stage0
COPY std ./std
COPY compiler ./compiler

RUN cargo build --manifest-path stage0/Cargo.toml --release --workspace \
    && mkdir -p /opt/mulk/bin /opt/mulk/share/mulk \
    && cp stage0/target/release/mulk /opt/mulk/bin/mulk \
    && cp stage0/target/release/mulk-lsp /opt/mulk/bin/mulk-lsp \
    && chmod 755 /opt/mulk/bin/mulk /opt/mulk/bin/mulk-lsp \
    && cp -R std /opt/mulk/share/mulk/std \
    && cp -R compiler /opt/mulk/share/mulk/compiler

# ------------------------------------------------------------------------------
# Developer & CI toolchain image (includes clang + Mulk C runtime headers)
# ------------------------------------------------------------------------------
FROM ubuntu:${UBUNTU_VERSION} AS toolchain
ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    clang \
    lld \
    libc6-dev \
    libsqlite3-0 \
    libsqlite3-dev \
    libcurl4 \
    pkg-config \
    git \
    && rm -rf /var/lib/apt/lists/* \
    && (id -u mulk >/dev/null 2>&1 || useradd --system --create-home --shell /bin/bash mulk)

COPY --from=builder /opt/mulk/bin/mulk /usr/local/bin/mulk
COPY --from=builder /opt/mulk/bin/mulk-lsp /usr/local/bin/mulk-lsp
COPY --from=builder /opt/mulk/share/mulk/std /usr/local/share/mulk/std
COPY --from=builder /opt/mulk/share/mulk/compiler /usr/local/share/mulk/compiler

ENV MULK_HOME=/usr/local
# No MULK_HTTP_PORT here: it makes every program with routes serve forever, so `mulk run`,
# `mulk test` and `mulk ci` would never return. Use `mulk serve` (port 8080) to start a server.
ENV MULK_HTTP_HOST=0.0.0.0

WORKDIR /workspace
EXPOSE 8080
CMD ["mulk", "--help"]

# ------------------------------------------------------------------------------
# Minimal runtime base image (non-root user, Ubuntu 24.04)
# ------------------------------------------------------------------------------
FROM ubuntu:${UBUNTU_VERSION} AS runtime
ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libsqlite3-0 \
    libcurl4 \
    && rm -rf /var/lib/apt/lists/* \
    && (id -u mulk >/dev/null 2>&1 || useradd --system --create-home --shell /usr/sbin/nologin mulk)

COPY --from=builder /opt/mulk/bin/mulk /usr/local/bin/mulk
COPY --from=builder /opt/mulk/share/mulk/std /usr/local/share/mulk/std

ENV MULK_HOME=/usr/local
ENV MULK_HTTP_HOST=0.0.0.0
ENV MULK_HTTP_PORT=8080

USER mulk
WORKDIR /app
EXPOSE 8080
STOPSIGNAL SIGTERM
CMD ["mulk", "--help"]
