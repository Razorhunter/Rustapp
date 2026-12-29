FROM node:22-alpine AS assets
WORKDIR /ui
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

FROM rust:1-bookworm AS build

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY migrations migrations
COPY src src
COPY tests tests
COPY web/views web/views
COPY web/js web/js

RUN cargo test --locked && \
    cargo build --locked --release --bin app

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=build /app/target/release/app /usr/local/bin/app
COPY --from=assets /ui/public web/public
COPY web/js web/js

USER 10001

EXPOSE 8000
CMD ["/usr/local/bin/app"]
