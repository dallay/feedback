#!/usr/bin/env bash
set -euo pipefail

: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required}"
: "${DOCKERHUB_USERNAME:?DOCKERHUB_USERNAME is required}"
: "${GITHUB_OUTPUT:?GITHUB_OUTPUT is required}"

inspect_digest() {
  local image="$1"
  local inspection_output

  if inspection_output="$(docker buildx imagetools inspect \
    --format '{{.Manifest.Digest}}' "$image" 2>&1)"; then
    printf '%s' "$inspection_output"
    return 0
  fi

  local lowercase_output
  lowercase_output="$(printf '%s' "$inspection_output" | tr '[:upper:]' '[:lower:]')"
  if [[ "$lowercase_output" =~ (^|[^0-9])404([^0-9]|$)|manifest_unknown|manifest[[:space:]]unknown ]]; then
    return 1
  fi

  printf 'Failed to inspect %s: %s\n' "$image" "$inspection_output" >&2
  return 2
}

release_tags=()
while IFS= read -r release_tag; do
  release_tags+=("$release_tag")
done < <(gh release list \
  --repo "$GITHUB_REPOSITORY" \
  --limit 1000 \
  --json tagName,isDraft,isPrerelease \
  --jq '[.[] | select(.isDraft == false and .isPrerelease == false) | .tagName | select(test("^v[0-9]+\\.[0-9]+\\.[0-9]+$"))] | sort_by(sub("^v"; "") | split(".") | map(tonumber)) | reverse | .[]')

selected_tag=
for release_tag in "${release_tags[@]}"; do
  version="${release_tag#v}"
  ghcr_image="ghcr.io/${GITHUB_REPOSITORY}:${version}"
  dockerhub_image="${DOCKERHUB_USERNAME}/feedback:${version}"

  if ghcr_digest="$(inspect_digest "$ghcr_image")"; then
    :
  else
    inspect_status=$?
    if ((inspect_status == 1)); then
      printf 'No GHCR image found for %s; checking the next stable release.\n' "$release_tag"
      continue
    fi
    exit "$inspect_status"
  fi

  if dockerhub_digest="$(inspect_digest "$dockerhub_image")"; then
    :
  else
    inspect_status=$?
    if ((inspect_status == 1)); then
      printf 'No Docker Hub image found for %s; checking the next stable release.\n' "$release_tag"
      continue
    fi
    exit "$inspect_status"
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
done

if [[ -z "$selected_tag" ]]; then
  printf 'No stable release has matching image digests in both registries.\n' >&2
  exit 1
fi

printf 'Selected %s as the newest stable release published to both registries.\n' "$selected_tag"