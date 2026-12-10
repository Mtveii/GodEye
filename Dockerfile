FROM rust:1.100 AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libfontconfig1 fonts-dejavu-core \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/godeye /usr/local/bin/godeye
WORKDIR /app
COPY src/sources.yaml ./src/sources.yaml
ENV SOURCES_PATH=/app/src/sources.yaml
ENV RUST_LOG=info
ENTRYPOINT ["godeye"]
