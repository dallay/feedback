# Show available project recipes by default.
default:
    @just --list

# Install pnpm dependencies and configure Lefthook Git hooks.
setup:
    pnpm install --frozen-lockfile
    pnpm run hooks:install

# Run the application, queue worker, and Vite development server.
dev:
    pnpm run dev

# Run individual development processes.
dev-server:
    pnpm run dev:server

dev-queue:
    pnpm run dev:queue

dev-vite:
    pnpm run dev:vite

# Serve the sample feedback widget page.
demo:
    pnpm run demo

# Format and check Rust code.
format:
    cargo fmt --all

format-check:
    cargo fmt --all -- --check

rust-check:
    cargo check --all-targets

clippy:
    cargo clippy --all-targets -- -D warnings

# Run frontend checks, tests, and type checking.
frontend-check:
    pnpm run check

types:
    pnpm run types:check

test: test-backend test-frontend

test-backend:
    mkdir -p storage/app
    DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite

test-frontend:
    pnpm test

build:
    pnpm run build