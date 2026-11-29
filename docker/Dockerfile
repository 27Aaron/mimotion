# syntax=docker/dockerfile:1

ARG NODE_VERSION=22
ARG RUST_VERSION=1.96
ARG ALPINE_VERSION=3

FROM --platform=$BUILDPLATFORM node:${NODE_VERSION}-slim AS frontend
WORKDIR /src
COPY package.json package-lock.json ./
COPY frontend/package.json ./frontend/package.json
RUN --mount=type=cache,target=/root/.npm \
    npm ci --ignore-scripts --no-audit --no-fund
COPY . .
RUN npm run build:frontend

FROM --platform=$BUILDPLATFORM rust:${RUST_VERSION}-bookworm AS tools
# Prebuilt releases. `cargo install` compiles both tools and is most of a cold tools stage.
ARG CARGO_CHEF_VERSION=0.1.78
ARG CARGO_ZIGBUILD_VERSION=0.24.1
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl xz-utils python3-minimal python3-pip \
 && rm -rf /var/lib/apt/lists/* \
 && pip3 install --break-system-packages ziglang==0.14.1 \
 && arch="$(dpkg --print-architecture)" \
 && case "$arch" in \
      amd64) \
        chef_sha=70ef940ef90d04d122f0176fdb8d6c39069191b484a1eaa29b327370c2e1c3c0; \
        zig_sha=32581c8e13f27a807bb244aaaac870522f5b51263c766cf77b1a99771ce9fa5c; \
        triple=x86_64-unknown-linux-gnu ;; \
      arm64) \
        chef_sha=a47e13fba89c2895f5a5c3d0844acd2a5fd416eceb3a6f9dfb26e28155099f4e; \
        zig_sha=70bb4c9cc71a6d16211b9079996e3cd588671053312adeff4d043499ed887601; \
        triple=aarch64-unknown-linux-gnu ;; \
      *) echo "unsupported build architecture: ${arch}" >&2; exit 1 ;; \
    esac \
 && curl -fsSL -o /tmp/cargo-chef.tar.xz "https://github.com/LukeMathWalker/cargo-chef/releases/download/v${CARGO_CHEF_VERSION}/cargo-chef-${triple}.tar.xz" \
 && printf '%s  %s\n' "$chef_sha" /tmp/cargo-chef.tar.xz | sha256sum -c - \
 && tar -xJf /tmp/cargo-chef.tar.xz -C /tmp \
 && install -m 755 "/tmp/cargo-chef-${triple}/cargo-chef" /usr/local/cargo/bin/cargo-chef \
 && curl -fsSL -o /tmp/cargo-zigbuild.tar.xz "https://github.com/rust-cross/cargo-zigbuild/releases/download/v${CARGO_ZIGBUILD_VERSION}/cargo-zigbuild-${triple}.tar.xz" \
 && printf '%s  %s\n' "$zig_sha" /tmp/cargo-zigbuild.tar.xz | sha256sum -c - \
 && tar -xJf /tmp/cargo-zigbuild.tar.xz -C /tmp \
 && install -m 755 "/tmp/cargo-zigbuild-${triple}/cargo-zigbuild" /usr/local/cargo/bin/cargo-zigbuild \
 && rm -rf /tmp/cargo-chef.tar.xz /tmp/cargo-zigbuild.tar.xz "/tmp/cargo-chef-${triple}" "/tmp/cargo-zigbuild-${triple}" \
 && rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl

FROM tools AS planner
WORKDIR /src/backend
COPY backend/Cargo.toml backend/Cargo.lock backend/build.rs ./
RUN cargo chef prepare --recipe-path recipe.json

FROM tools AS backend
WORKDIR /src/backend
ARG TARGETPLATFORM
RUN case "${TARGETPLATFORM}" in \
        linux/amd64) echo x86_64-unknown-linux-musl > /triple ;; \
        linux/arm64) echo aarch64-unknown-linux-musl > /triple ;; \
        *) echo "unsupported platform: ${TARGETPLATFORM}" >&2; exit 1 ;; \
    esac
COPY --from=planner /src/backend/recipe.json ./
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    cargo chef cook --release --zigbuild --target "$(cat /triple)" --recipe-path recipe.json
COPY backend/Cargo.toml backend/Cargo.lock backend/build.rs ./
COPY backend/migrations ./migrations
COPY backend/src ./src
COPY --from=frontend /src/frontend/dist /src/frontend/dist
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    cargo zigbuild --release --locked --target "$(cat /triple)"

FROM alpine:${ALPINE_VERSION} AS runtime
RUN apk add --no-cache su-exec
COPY --from=backend /src/backend/target/*/release/mimotion /usr/local/bin/mimotion
COPY --from=backend /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --chmod=755 docker/entrypoint.sh /usr/local/bin/entrypoint.sh
ENV MIMOTION_HOST=0.0.0.0 \
    PORT=3000 \
    DATABASE_URL=/var/lib/mimotion/mimotion.db \
    DATA_DIR=/var/lib/mimotion
WORKDIR /var/lib/mimotion
EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
