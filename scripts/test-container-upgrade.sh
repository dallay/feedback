#!/usr/bin/env bash
# Upgrade two synthetic tenants using new containers and a private, disposable PostgreSQL instance.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
candidate="${1:?Usage: test-container-upgrade.sh LOCAL_CANDIDATE_IMAGE BASE_COMMIT}"
base="${2:?Set BASE_COMMIT to the commit containing the prior production image pin}"
compose=deploy/production/docker-compose.yml

# Read only the pinned image references, never render or launch the production Compose stack.
app_pin() {
    sed -nE 's|^    image: (ghcr\.io/dallay/feedback:[0-9]+\.[0-9]+\.[0-9]+@sha256:[0-9a-f]{64})$|\1|p'
}
baseline="$(git show "$base:$compose" | app_pin)"
proposed="$(app_pin < "$compose")"
postgres="$(sed -nE 's|^        image: (postgres:18-alpine@sha256:[0-9a-f]{64})$|\1|p' "$compose")"
if [[ ! "$baseline" =~ ^ghcr\.io/dallay/feedback:[0-9]+\.[0-9]+\.[0-9]+@sha256:[0-9a-f]{64}$ ||
      ! "$proposed" =~ ^ghcr\.io/dallay/feedback:[0-9]+\.[0-9]+\.[0-9]+@sha256:[0-9a-f]{64}$ ||
      ! "$postgres" =~ ^postgres:18-alpine@sha256:[0-9a-f]{64}$ ]]; then
    echo 'Expected exactly one immutable baseline, candidate and PostgreSQL image pin.' >&2
    exit 1
fi

if [[ "$baseline" != "$proposed" ]]; then
    docker pull "$proposed"
    candidate="$proposed"
fi
docker image inspect "$candidate" >/dev/null
docker pull "$baseline"
docker pull "$postgres"
probe=python:3.13-alpine@sha256:3937bd7695668541723d8a034107e9a54b3b709dea5d2b6921a5bff06949171b
docker pull "$probe"
printf 'Upgrade rehearsal: %s → %s\n' "$baseline" "$candidate"

suffix="$(openssl rand -hex 8)"
network="margindrop-upgrade-$suffix"
db="$network-db"
server="$network-app"
database=margindrop_upgrade_rehearsal
password="$(openssl rand -hex 24)"
url="postgres://postgres:$password@db:5432/$database"
key="base64:$(openssl rand -base64 32)"
cleanup() {
    docker rm --force --volumes "$server" "$db" >/dev/null 2>&1 || true
    docker network rm "$network" >/dev/null 2>&1 || true
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
docker network create --internal "$network" >/dev/null
docker run -d --name "$db" --network "$network" --network-alias db \
    -e "POSTGRES_PASSWORD=$password" -e "POSTGRES_DB=$database" "$postgres" >/dev/null
for ((attempt=0; attempt<30; attempt++)); do
    if docker exec "$db" pg_isready -h 127.0.0.1 -U postgres -d "$database" >/dev/null; then
        break
    fi
    sleep 1
done
docker exec "$db" pg_isready -h 127.0.0.1 -U postgres -d "$database"
runtime=(
    --network "$network"
    -e APP_ENV=production -e APP_DEBUG=false -e "APP_KEY=$key"
    -e DB_CONNECTION=postgres -e "DATABASE_URL=$url"
    -e SESSION_DRIVER=database -e CACHE_STORE=database -e QUEUE_CONNECTION=database
    -e MAIL_MAILER=log -e BROADCAST_CONNECTION=log -e OTEL_SDK_DISABLED=true -e INERTIA_SSR=false
)

migrate() {
    local image="$1"
    docker run --rm "${runtime[@]}" "$image" migrate --force
}

verify() {
    local image="$1"
    docker run -d --name "$server" --network-alias app.test "${runtime[@]}" \
        -e APP_URL=http://app.test:8000 "$image" >/dev/null
    if ! docker run -i --rm --network "$network" "$probe" python3 - \
        < scripts/upgrade-rehearsal/check-http.py; then
        docker logs --tail 30 "$server" >&2
        return 1
    fi
    docker rm --force --volumes "$server" >/dev/null
}

echo 'Before: migrate the released image, seed two tenants, and verify both accounts.'
migrate "$baseline"
docker exec -i "$db" psql -X -v ON_ERROR_STOP=1 -U postgres -d "$database" < scripts/upgrade-rehearsal/fixtures.sql
verify "$baseline"

echo 'After: apply candidate migrations to the same database, then sign in again without provisioning or seeding.'
migrate "$candidate"
verify "$candidate"
