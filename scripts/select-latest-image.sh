#!/usr/bin/env bash
set -euo pipefail

: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required}"
: "${DOCKERHUB_USERNAME:?DOCKERHUB_USERNAME is required}"
: "${GITHUB_OUTPUT:?GITHUB_OUTPUT is required}"

if [[ "${DOCKERHUB_LOGIN:-}" != 'success' || "${GHCR_LOGIN:-}" != 'success' ]]; then
  printf 'Latest tag selection requires successful login to both registries.\n' >&2
  exit 1
fi

inspect_digest() {
  local image="$1"
  local inspection_output

  if inspection_output="$(docker buildx imagetools inspect \
    --format '{{.Manifest.Digest}}' "$image" 2>&1)"; then
    if [[ "$inspection_output" =~ ^sha256:[a-f0-9]{64}$ ]]; then
      printf '%s' "$inspection_output"
      return 0
    fi
  # Only the exact missing-reference diagnostic permits fallback.
  elif [[ "$inspection_output" == "ERROR: ${image}: not found" ]]; then
    return 0
  fi

  printf 'Failed to inspect %s: %s\n' "$image" "$inspection_output" >&2
  return 2
}

release_tags="$(gh release list \
  --repo "$GITHUB_REPOSITORY" \
  --limit 1000 \
  --json tagName,isDraft,isPrerelease \
  --jq '[.[] | select(.isDraft == false and .isPrerelease == false) | .tagName | select(test("^v[0-9]+\\.[0-9]+\\.[0-9]+$"))] | sort_by(sub("^v"; "") | split(".") | map(tonumber)) | reverse | .[]')"

selected_tag=
while IFS= read -r release_tag; do
  [[ -n "$release_tag" ]] || continue
  version="${release_tag#v}"
  ghcr_image="ghcr.io/${GITHUB_REPOSITORY}:${version}"
  dockerhub_image="docker.io/${DOCKERHUB_USERNAME}/feedback:${version}"

  ghcr_digest="$(inspect_digest "$ghcr_image")"
  dockerhub_digest="$(inspect_digest "$dockerhub_image")"
  if [[ -z "$ghcr_digest" || -z "$dockerhub_digest" ]]; then
    printf 'An image for %s is missing; checking the next stable release.\n' "$release_tag"
    continue
  fi

  if [[ "$ghcr_digest" != "$dockerhub_digest" ]]; then
    printf 'Registry digest mismatch for %s: GHCR has %s; Docker Hub has %s.\n' \
      "$release_tag" "$ghcr_digest" "$dockerhub_digest" >&2
    exit 1
  fi

  selected_tag="$release_tag"
  {
    printf 'latest_tag=%s\n' "$release_tag"
    printf 'version=%s\n' "$version"
    printf 'digest=%s\n' "$ghcr_digest"
  } >> "$GITHUB_OUTPUT"
  break
done <<< "$release_tags"

if [[ -z "$selected_tag" ]]; then
  printf 'No stable release has matching image digests in both registries.\n' >&2
  exit 1
fi

printf 'Selected %s as the newest stable release published to both registries.\n' "$selected_tag"
