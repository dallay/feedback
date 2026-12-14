# syntax=docker/dockerfile:1

FROM node:24-bookworm AS frontend-build

WORKDIR /app

COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN --mount=type=cache,target=/pnpm/store corepack enable \
    && CI=true pnpm install --frozen-lockfile --store-dir=/pnpm/store

COPY resources ./resources
COPY public ./public
COPY vite.config.ts tsconfig.json ./
RUN pnpm run build

FROM rust:1.100-bookworm AS rust-build

WORKDIR /app

COPY . .
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install --no-install-recommends -y ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=rust-build /app/target/release/feedback /usr/local/bin/feedback
COPY --from=rust-build /app/public ./public
COPY --from=rust-build /app/resources/views ./resources/views
COPY --from=frontend-build /app/public/build ./public/build

RUN mkdir -p \
        /app/storage/app \
        /app/storage/framework/cache/data \
        /app/storage/framework/sessions \
        /app/storage/framework/views \
        /app/storage/logs \
    && chown -R 10001:10001 /app/storage

ARG BUILD_VERSION=dev
ARG BUILD_REVISION=unknown

LABEL org.opencontainers.image.title="Margindrop" \
    org.opencontainers.image.description="Self-hosted feedback inbox" \
    org.opencontainers.image.source="https://github.com/dallay/feedback" \
    org.opencontainers.image.version="${BUILD_VERSION}" \
    org.opencontainers.image.revision="${BUILD_REVISION}"

ENV APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000

EXPOSE 8000

USER 10001:10001

ENTRYPOINT ["/usr/local/bin/feedback"]