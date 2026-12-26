# syntax=docker/dockerfile:1
# Multi-stage build for the pure-Rust Astonia 3 server (embedded SQLite, zero MariaDB)
# Uses BuildKit cache mounts so dependency crates & libsqlite3-sys are compiled once.
FROM rust:1-bookworm AS builder

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY astonia_proto ./astonia_proto
COPY astonia_server ./astonia_server
COPY astonia_client/Cargo.toml ./astonia_client/Cargo.toml
COPY xtask/Cargo.toml ./xtask/Cargo.toml
RUN mkdir -p astonia_client/src xtask/src && \
    touch astonia_client/src/lib.rs astonia_client/src/main.rs xtask/src/main.rs

ARG BUILD_PROFILE=release
RUN --mount=type=cache,id=astonia-cargo-reg,target=/usr/local/cargo/registry \
    --mount=type=cache,id=astonia-cargo-git,target=/usr/local/cargo/git \
    --mount=type=cache,id=astonia-server-target,target=/src/target \
    cargo build --profile "${BUILD_PROFILE}" -p astonia_server --locked && \
    OUT_DIR=$([ "${BUILD_PROFILE}" = "dev" ] && echo debug || echo "${BUILD_PROFILE}") && \
    mkdir -p /out && cp "/src/target/${OUT_DIR}/astonia_server" /out/astonia_server

FROM debian:bookworm-slim

RUN addgroup --system astonia && \
    adduser --system --ingroup astonia --no-create-home astonia

WORKDIR /app
COPY --from=builder /out/astonia_server /usr/local/bin/astonia_server
COPY --chown=astonia:astonia data/quests /app/data/quests
COPY --chown=astonia:astonia data/zones /app/data/zones

RUN mkdir -p /data && chown -R astonia:astonia /data /app
VOLUME ["/data"]
EXPOSE 5556

USER astonia

ENTRYPOINT ["/usr/local/bin/astonia_server"]
CMD ["--port", "5556", "--db", "/data/astonia.db", "--map", "/app/data/zones/1/zone.toml", "--quests", "/app/data/quests"]
