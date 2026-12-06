# Multi-stage Linux build for mumina-server (single-port QUIC SFU + SQLite AEAD store)
FROM rust:1.90-slim-bookworm AS builder

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/desktop/src-tauri ./apps/desktop/src-tauri

RUN cargo build --release -p mumina-server

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --home-dir /var/lib/mumina --create-home --shell /usr/sbin/nologin mumina

COPY --from=builder /src/target/release/mumina-server /usr/local/bin/mumina-server

USER mumina
WORKDIR /var/lib/mumina
VOLUME ["/var/lib/mumina"]
EXPOSE 7474/udp

ENTRYPOINT ["/usr/local/bin/mumina-server"]
CMD ["run", "--config", "/var/lib/mumina/mumina-server.toml"]
