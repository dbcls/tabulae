ARG RUST_VERSION=1.100.1
ARG APP_NAME=tabulae

FROM docker.io/library/rust:${RUST_VERSION}-trixie AS build

WORKDIR /app

COPY ./Cargo.lock ./Cargo.toml ./
# Cache the native dependencies independently of application source changes.
RUN mkdir src && touch src/main.rs && cargo build --locked --release -p duckdb -p reqwest

COPY --from=oven/bun:1.5.0 /usr/local/bin/bun /usr/local/bin/

COPY ./src ./src
COPY ./build.rs ./
COPY ./frontend ./frontend
RUN cargo build --locked --release --features frontend

FROM docker.io/library/debian:trixie-slim
ARG APP_NAME
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=build /app/target/release/${APP_NAME} /usr/local/bin

WORKDIR /work
ENTRYPOINT ["tabulae"]
