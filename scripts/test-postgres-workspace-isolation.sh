#!/usr/bin/env bash
# Start a dedicated PostgreSQL cluster; override every database endpoint.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
name="feedback-rls-rehearsal-$$"
test_password="synthetic-rehearsal-only"
database=feedback_rls_rehearsal
image="${FEEDBACK_REHEARSAL_POSTGRES_IMAGE:-postgres:17-alpine}"

container="$(docker run -d --rm --name "$name" -p 127.0.0.1::5432 \
    -e "POSTGRES_PASSWORD=$test_password" -e "POSTGRES_DB=$database" "$image")"
trap 'docker rm -f "$container" >/dev/null 2>&1 || true' EXIT
port="$(docker port "$container" 5432/tcp)"
port="${port##*:}"
for ((attempt=0; attempt<30; attempt++)); do
    if docker exec "$container" pg_isready -h 127.0.0.1 -U postgres -d "$database" >/dev/null; then
        break
    fi
    sleep 1
done
docker exec "$container" pg_isready -h 127.0.0.1 -U postgres -d "$database"
docker exec "$container" postgres --version

url="postgres://postgres:$test_password@127.0.0.1:$port/$database"
# Process overrides also take precedence over values loaded from .env.
APP_ENV=testing DB_CONNECTION=postgres DATABASE_URL="$url" \
    DB_WRITE_URL="$url" DB_READ_HOSTS="$url" cargo run --locked --quiet -- migrate
for fixture in scripts/postgres-rehearsal/[0-9][0-9]-*.sql; do
    docker exec -i "$container" psql -X -v ON_ERROR_STOP=1 -U postgres -d "$database" < "$fixture"
done
