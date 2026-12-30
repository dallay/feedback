# syntax=docker/dockerfile:1@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183

FROM node:24-bookworm@sha256:2eff7bfe375e165896a9398f15ec98647a1882909c9fb31fca16dd3e1dfe3624 AS frontend-build

WORKDIR /app

COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN --mount=type=cache,target=/pnpm/store corepack enable \
    && CI=true pnpm install --frozen-lockfile --store-dir=/pnpm/store

COPY resources ./resources
COPY public ./public
COPY vite.config.ts tsconfig.json ./
RUN pnpm run build

FROM rust:1.100-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS rust-build

ARG TARGETARCH

WORKDIR /app

COPY . .
RUN --mount=type=cache,id=cargo-registry-${TARGETARCH},target=/usr/local/cargo/registry \
    --mount=type=cache,id=cargo-git-${TARGETARCH},target=/usr/local/cargo/git \
    --mount=type=cache,id=cargo-target-${TARGETARCH},target=/app/target \
    cargo build --release --locked \
    && mkdir -p /out \
    && cp /app/target/release/feedback /out/feedback

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e AS runtime

# Bootstrap HTTPS with the CA bundle from the digest-pinned Debian-based build stage.
COPY --from=frontend-build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt

RUN rm -f /etc/apt/sources.list.d/debian.sources \
    && printf '%s\n' \
        'deb [check-valid-until=no] https://snapshot.debian.org/archive/debian/20261214T000000Z/ bookworm main' \
        'deb [check-valid-until=no] https://snapshot.debian.org/archive/debian/20261214T000000Z/ bookworm-updates main' \
        'deb [check-valid-until=no] https://snapshot.debian.org/archive/debian-security/20261214T000000Z/ bookworm-security main' \
        > /etc/apt/sources.list \
    && apt-get update \
    && apt-get install --no-install-recommends -y ca-certificates=20250419~deb12u2 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=rust-build /out/feedback /usr/local/bin/feedback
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