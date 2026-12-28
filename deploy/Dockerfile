# Multi-stage Linux build for mumina-server (single-port QUIC SFU + SQLite AEAD store)
FROM rust:1.100-slim-bookworm AS builder

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
# Every workspace member manifest must be present for Cargo to resolve the workspace.
COPY apps/desktop ./apps/desktop
COPY apps/android ./apps/android

RUN cargo build --release -p mumina-server

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates ffmpeg \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --home-dir /var/lib/mumina --create-home --shell /usr/sbin/nologin mumina

COPY --from=builder /src/target/release/mumina-server /usr/local/bin/mumina-server

USER mumina
WORKDIR /var/lib/mumina
VOLUME ["/var/lib/mumina"]
EXPOSE 7474/udp

ENTRYPOINT ["/usr/local/bin/mumina-server"]
CMD ["run", "--config", "/var/lib/mumina/mumina-server.toml"]
