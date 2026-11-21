# syntax=docker/dockerfile:1

FROM rust:1.88-slim AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM ghcr.io/charmbracelet/vhs:latest

RUN apt-get update && apt-get install -y --no-install-recommends \
    python3 \
    git \
    ripgrep \
    fd-find \
    bat \
    && rm -rf /var/lib/apt/lists/* \
    && ln -sf "$(command -v fdfind)" /usr/local/bin/fd \
    && ln -sf "$(command -v batcat)" /usr/local/bin/bat

COPY --from=builder /src/target/release/herdr-omni-launcher /usr/local/bin/herdr-omni-launcher
COPY scripts/demo/mock-herdr.py /demo/mock-herdr.py
COPY scripts/demo/setup-demo.sh /demo/setup-demo.sh
COPY scripts/demo/demo.tape /demo/demo.tape
RUN chmod +x /demo/mock-herdr.py /demo/setup-demo.sh

ENTRYPOINT ["/demo/setup-demo.sh"]
