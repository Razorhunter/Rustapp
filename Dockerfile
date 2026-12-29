FROM rust:1-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY migrations migrations
COPY src src
COPY tests tests
RUN cargo test --locked && cargo build --locked --release

FROM debian:bookworm-slim
COPY --from=build /app/target/release/vantara-kit /usr/local/bin/
USER 10001
CMD ["vantara-kit"]
