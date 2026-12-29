FROM rust:1-bookworm AS build

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY migrations migrations
COPY src src
COPY tests tests

RUN cargo test --locked && \
    cargo build --locked --release --bin app

FROM debian:bookworm-slim

COPY --from=build /app/target/release/app /usr/local/bin/app

USER 10001

CMD ["/usr/local/bin/app"]