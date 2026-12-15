#!/bin/sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
env_file="$script_dir/.env"

if [ -e "$env_file" ]; then
  printf 'Refusing to overwrite %s\n' "$env_file" >&2
  exit 1
fi

if ! command -v openssl >/dev/null 2>&1; then
  printf 'OpenSSL is required to generate local secrets.\n' >&2
  exit 1
fi

umask 077
app_key=$(openssl rand -base64 32 | tr -d '\n')
db_password=$(openssl rand -hex 32)

printf 'APP_KEY=base64:%s\nDB_PASSWORD=%s\nAPP_URL=http://localhost:8000\n' \
  "$app_key" "$db_password" > "$env_file"

printf 'Created %s. Keep this file private and do not commit it.\n' "$env_file"