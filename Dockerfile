# Multi-stage Dockerfile para Render (Desafira Rust + FFmpeg)
FROM rust:1.85-slim-bookworm AS builder

WORKDIR /app
RUN apt-get update && apt-get install -y pkg-config build-essential && rm -rf /var/lib/apt/lists/*

COPY backend-rust/Cargo.toml backend-rust/Cargo.lock* ./backend-rust/
COPY backend-rust/src ./backend-rust/src
COPY backend-rust/scripts ./backend-rust/scripts

WORKDIR /app/backend-rust
RUN cargo build --release

FROM debian:bookworm-slim AS runtime
WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends \
    ffmpeg ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/backend-rust/target/release/instatikyou-server /usr/local/bin/desafira-server
COPY backend-rust/scripts ./backend-rust/scripts
COPY backend/app/static ./backend/app/static
COPY backend/storage/assets ./backend/storage/assets

ENV HOST=0.0.0.0
ENV PORT=8000
ENV PROJECT_NAME=Desafira
ENV FFMPEG_PATH=ffmpeg

EXPOSE 8000
CMD ["desafira-server"]
