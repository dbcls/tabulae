ARG RUST_VERSION=1.100.1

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

ARG APP_NAME=tabulae
RUN strip --strip-unneeded -o /tabulae target/release/${APP_NAME}

FROM gcr.io/distroless/cc-debian13
COPY --from=build /tabulae /usr/local/bin/tabulae

WORKDIR /work
ENTRYPOINT ["/usr/local/bin/tabulae"]
