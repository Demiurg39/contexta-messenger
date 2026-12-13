# syntax=docker/dockerfile:1

FROM docker.io/library/rust:1-bookworm AS builder

WORKDIR /app

ENV SQLX_OFFLINE=true

# Copy workspace manifests, offline SQLx query metadata, and workspace crates
COPY Cargo.toml Cargo.lock ./
COPY .sqlx ./.sqlx
COPY crates ./crates

# Build server and demo seeder binaries using pure-Rust TLS (rustls) and offline SQLx metadata
RUN cargo build --release --locked -p contexta-server --bin contexta-server --bin seed_demo

FROM docker.io/library/debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /app --shell /usr/sbin/nologin contexta \
    && mkdir -p /app/data/storage \
    && chown -R contexta:contexta /app

WORKDIR /app

COPY --from=builder /app/target/release/contexta-server /usr/local/bin/contexta-server
COPY --from=builder /app/target/release/seed_demo /usr/local/bin/seed_demo

USER contexta

ENV BIND_ADDR=0.0.0.0:8080 \
    STORAGE_DIR=/app/data/storage \
    RUST_LOG=contexta_server=info,contexta::sms=info,tower_http=info

EXPOSE 8080

HEALTHCHECK --interval=10s --timeout=5s --retries=5 \
    CMD curl -fsS http://127.0.0.1:8080/health || exit 1

ENTRYPOINT ["/usr/local/bin/contexta-server"]
