# The image of Grooverr (ADR-0018). `docker build --tag grooverr .`

FROM node:26-trixie-slim AS web
RUN npm install --global pnpm@12.31.0
WORKDIR /web
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY web .
RUN pnpm run build

FROM debian:trixie-slim AS build
# The code of DeadSync links with `libdbus-1` and `libxcb`. The program does not need them.
RUN apt-get update \
    && apt-get install --yes --no-install-recommends \
        ca-certificates gcc git libc6-dev libdbus-1-3 libxcb1-dev lld rustup
# It leaves out libraries that nothing uses. Rust has it as the default on amd64, but not on arm64.
ENV RUSTFLAGS="-Clink-arg=-fuse-ld=lld"
WORKDIR /build
# Cargo gets the version of Rust that this file asks for.
COPY rust-toolchain.toml ./
RUN cargo --version
COPY Cargo.lock ./
COPY tools/fetch-deadsync.sh tools/
RUN tools/fetch-deadsync.sh
COPY . .
# The program contains the page (ADR-0015).
COPY --from=web /web/dist web/dist
# The version of a release. `/ping` shows it.
ARG GROOVERR_VERSION=0.0.0
RUN GROOVERR_VERSION=$GROOVERR_VERSION cargo build --locked --release --package grooverr

FROM debian:trixie-slim
# `curl` is for the health check, and the certificates are for downloads.
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
LABEL org.opencontainers.image.source=https://github.com/odsod/grooverr
COPY --from=build /build/target/release/grooverr /usr/local/bin/grooverr
# This crate has another license, which asks for its notice (ADR-0043).
COPY crates/movement-rating/LICENSE /usr/share/licenses/movement-rating/LICENSE
ENV GROOVERR_CONFIG_DIR=/config GROOVERR_DATA_DIR=/data
# A new volume gets the rights from here, so that each `--user` can write in it. The database itself is private.
RUN install --directory --mode=1777 /config && install --directory --owner=1000 --group=1000 /data
USER 1000:1000
EXPOSE 9481
HEALTHCHECK --interval=30s --timeout=10s --start-period=2m --start-interval=1s \
    CMD curl --fail --silent --show-error "http://localhost:${GROOVERR_PORT:-9481}/ping"
CMD ["grooverr"]
