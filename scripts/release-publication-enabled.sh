#!/usr/bin/env bash
set -euo pipefail

: "${GITHUB_OUTPUT:?GITHUB_OUTPUT is required}"

if [[ "${RELEASE_PUBLICATION_ENABLED:-}" == 'true' ]]; then
  printf 'enabled=true\n' >> "$GITHUB_OUTPUT"
else
  printf 'enabled=false\n' >> "$GITHUB_OUTPUT"
fi