# syntax=docker/dockerfile:1
# Laravel Rust app: a release binary plus the Vite build. Build context: the repository root
# (the page imports the vendored Vitral client from vendor/vitral-client).

ARG RUST_VERSION=1
ARG NODE_VERSION=24
ARG DEBIAN=bookworm

FROM node:${NODE_VERSION}-${DEBIAN}-slim AS assets
WORKDIR /src/app
COPY app/package.json app/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY vendor/vitral-client /src/vendor/vitral-client
COPY app/ ./
RUN npm run build

# Laravel Rust needs Rust 1.99 or newer; `rust:1` is the latest stable 1.x.
FROM rust:${RUST_VERSION}-${DEBIAN} AS build
WORKDIR /src/app
COPY app/ ./
# .cargo/config.toml puts intermediate artifacts in a shared cache dir; keep them in target/ here.
ENV CARGO_BUILD_BUILD_DIR=/src/app/target
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/app/target \
    cargo build --release --locked \
    && cp target/release/laravel-vitral-starter /usr/local/bin/laravel-vitral-starter

FROM debian:${DEBIAN}-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=build /usr/local/bin/laravel-vitral-starter ./laravel-vitral-starter
COPY --from=assets /src/app/public ./public
COPY app/resources/views ./resources/views
COPY docker/app-entrypoint.sh /usr/local/bin/app-entrypoint
# Compose runs the app as the host user (APP_UID), so storage/ must be writable by any uid.
RUN mkdir -p storage/app storage/logs && chmod -R 0777 storage \
    && chmod 0755 /usr/local/bin/app-entrypoint

USER 10001:10001
ENV APP_ENV=production \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000 \
    LOG_CHANNEL=stderr
EXPOSE 8000

ENTRYPOINT ["/usr/local/bin/app-entrypoint"]
