#!/usr/bin/env bash
# Verify a published image without running it, building it, or changing registry tags.
set -euo pipefail

fail() {
    printf 'Cannot propose promotion: %s\n' "$1" >&2
    exit 1
}

repo="${GITHUB_REPOSITORY:?}"
tag="${RELEASE_TAG:?}"
run_id="${RELEASE_RUN_ID:?}"
[[ "$repo" == 'dallay/feedback' ]] || fail "not the canonical repository"
[[ "$tag" =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ && ${#tag} -le 41 ]] || fail "expected a stable vX.Y.Z tag"
[[ "$run_id" =~ ^[0-9]+$ ]] || fail "invalid release workflow run ID"
version="${tag#v}"
prefix="repos/$repo"

release="$(gh api "$prefix/releases/tags/$tag")"
jq -e --arg tag "$tag" '.tag_name == $tag and (.draft or .prerelease | not)' <<<"$release" >/dev/null || fail "release is not published and stable"
sha="$(gh api "$prefix/commits/$tag" --jq .sha)"
[[ "$sha" =~ ^[a-f0-9]{40}$ ]] || fail "could not resolve release commit"
run="$(gh api "$prefix/actions/runs/$run_id")"
jq -e --arg repo "$repo" --arg sha "$sha" --arg tag "$tag" '
  .path == ".github/workflows/release.yml"
  and .head_repository.full_name == $repo
  and ((.event == "release" and .head_sha == $sha)
    or (.event == "workflow_dispatch" and .head_branch == "main" and .display_title == ("Release " + $tag)))
' <<<"$run" >/dev/null || fail "run is not the trusted release workflow for this tag"
event="$(jq -er .event <<<"$run")"
gh api "$prefix/actions/runs/$run_id/jobs?filter=all&per_page=100" | jq -e --arg event "$event" '
  if .total_count != (.jobs | length) then error("Incomplete release jobs") else
    [.jobs | group_by(.name)[] | max_by([.run_attempt // 0, .id])
     | select(.conclusion == "success") | .name] as $success
    | ($success | index("Verify release tag and CI") != null)
      and (($success | index("Build and smoke-test release image") != null)
        or (($success | index("Build and smoke-test release image (amd64)") != null)
          and ($success | index("Build and smoke-test release image (arm64)") != null)
          and ($success | index("Validate and assemble both native images") != null)))
      and ($event != "workflow_dispatch" or ($success | index("Publish image to GHCR and Docker Hub") != null))
  end
' >/dev/null || fail "release CI, image smoke or required publication did not pass"

image="ghcr.io/$repo"
digest="$(docker buildx imagetools inspect --format '{{.Manifest.Digest}}' "$image:$version")"
[[ "$digest" =~ ^sha256:[a-f0-9]{64}$ ]] || fail "invalid GHCR digest"
index="$(docker buildx imagetools inspect --raw "$image@$digest")"

for arch in amd64 arm64; do
    child="$(jq -er --arg arch "$arch" '
      [.manifests[] | select(.platform.os == "linux" and .platform.architecture == $arch) | .digest]
      | if length == 1 then .[0] else error("Expected one image per architecture") end
    ' <<<"$index")"
    [[ "$child" =~ ^sha256:[a-f0-9]{64}$ ]] || fail "invalid linux/$arch manifest"
    ref="$image@$child"
    docker pull --platform "linux/$arch" "$ref"
    revision="$(docker image inspect --format '{{ index .Config.Labels "org.opencontainers.image.revision" }}' "$ref")"
    image_version="$(docker image inspect --format '{{ index .Config.Labels "org.opencontainers.image.version" }}' "$ref")"
    [[ "$revision" == "$sha" ]] || fail "linux/$arch revision does not match the release commit"
    [[ "$image_version" == "$version" ]] || fail "linux/$arch version label does not match the release"
done

[[ "$(docker buildx imagetools inspect --format '{{.Manifest.Digest}}' "$image:$version")" == "$digest" ]] \
    || fail "the GHCR tag moved during verification"
printf 'version=%s\ndigest=%s\n' "$version" "$digest" >> "${GITHUB_OUTPUT:?}"
printf 'Verified %s:%s@%s for commit %s.\n' "$image" "$version" "$digest" "$sha"
