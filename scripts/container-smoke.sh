#!/usr/bin/env bash
set -euo pipefail

image="${1:-feedback:local}"
container="feedback-smoke-${$}"

cleanup() {
    docker rm --force "$container" >/dev/null 2>&1 || true
}

trap cleanup EXIT

runtime_user="$(docker image inspect "$image" --format '{{.Config.User}}')"
if [[ "$runtime_user" != '10001:10001' ]]; then
    printf 'Expected runtime user 10001:10001, got %s\n' "$runtime_user" >&2
    exit 1
fi

image_env="$(docker image inspect "$image" --format '{{range .Config.Env}}{{println .}}{{end}}')"
for secret_name in APP_KEY DATABASE_URL RESEND_API_KEY; do
    if [[ "$image_env" == *"${secret_name}="* ]]; then
        printf 'Image configuration must not define %s.\n' "$secret_name" >&2
        exit 1
    fi
done

docker run --rm --entrypoint /bin/sh "$image" \
    -c 'test ! -e /app/.env && test -s /app/public/build/manifest.json && test -s /app/resources/views/app.html && test -s /app/public/brand/margindrop-app-og-v1.png'

docker run --detach \
    --name "$container" \
    --publish 127.0.0.1::8000 \
    --env APP_KEY=base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA= \
    --env APP_URL=http://localhost \
    --env DB_CONNECTION=sqlite \
    --env 'DATABASE_URL=sqlite://storage/app/container-smoke.sqlite?mode=rwc' \
    --env SESSION_DRIVER=memory \
    --env CACHE_STORE=memory \
    --env QUEUE_CONNECTION=sync \
    --env MAIL_MAILER=log \
    --env BROADCAST_CONNECTION=log \
    --env OTEL_SDK_DISABLED=true \
    --env INERTIA_SSR=false \
    "$image" >/dev/null

host_port="$(docker inspect --format '{{(index (index .NetworkSettings.Ports "8000/tcp") 0).HostPort}}' "$container")"
base_url="http://127.0.0.1:${host_port}"
for (( attempt = 1; attempt <= 60; attempt++ )); do
    up_status="$(curl --silent --max-time 2 --output /dev/null --write-out '%{http_code}' "${base_url}/up" || true)"
    login_response="$(curl --silent --max-time 2 \
        --header 'Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8' \
        --header 'Host: localhost' \
        --write-out '\n%{http_code}' "${base_url}/login" || true)"
    login_status="${login_response##*$'\n'}"
    login_body="${login_response%$'\n'*}"
    if [[ "$up_status" == '200' && "$login_status" == '200' ]]; then
        printf 'Container smoke test passed for %s; GET /up and /login returned HTTP 200.\n' "$image"
        exit 0
    fi

    sleep 2
done

docker logs "$container" >&2
printf 'Container smoke test failed: /up returned HTTP %s; /login returned HTTP %s.\n' \
    "${up_status:-no response}" "${login_status:-no response}" >&2
if [[ -n "$login_body" ]]; then
    printf 'Login response message: ' >&2
    login_body_excerpt="$(printf '%s' "$login_body" \
        | tr '\n' ' ' \
        | sed -E 's#<style[^>]*>.*</style>##; s#<[^>]+># #g; s/&[^;]+;/ /g' \
        | tr -s '[:space:]' ' ' \
        | cut -c1-500)"
    printf '%s' "$login_body_excerpt" >&2
    printf '\n' >&2
fi
exit 1