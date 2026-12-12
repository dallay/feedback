#!/usr/bin/env bash
set -euo pipefail

# Keep startup hooks from changing PATH when the helpers run in child shells.
unset BASH_ENV

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT
mkdir -p "$tmp_dir/bin"

cat > "$tmp_dir/bin/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail

if [[ "$1" == 'release' && "$2" == 'list' ]]; then
  printf '%s\n' 'v1.1.0' 'v1.0.0'
  if [[ "${MOCK_DOCKER_MODE:-}" == 'listing-error' ]]; then
    exit 1
  fi
  exit 0
fi

if [[ "$1" == 'run' && "$2" == 'list' ]]; then
  call_count=0
  if [[ -f "$GH_CALLS_FILE" ]]; then
    call_count="$(<"$GH_CALLS_FILE")"
  fi
  call_count=$((call_count + 1))
  printf '%s\n' "$call_count" > "$GH_CALLS_FILE"

  case "$MOCK_GH_MODE" in
    success-after-wait)
      if ((call_count == 1)); then
        printf '%s\n' '[{"headSha":"release-sha","headBranch":"main","event":"push","status":"in_progress","conclusion":null}]'
      else
        printf '%s\n' '[{"headSha":"release-sha","headBranch":"main","event":"push","status":"completed","conclusion":"success"}]'
      fi
      ;;
    failed)
      printf '%s\n' '[{"headSha":"release-sha","headBranch":"main","event":"push","status":"completed","conclusion":"failure"}]'
      ;;
    pull-request-only)
      printf '%s\n' '[{"headSha":"release-sha","headBranch":"main","event":"pull_request","status":"completed","conclusion":"success"}]'
      ;;
    queued)
      printf '%s\n' '[{"headSha":"release-sha","headBranch":"main","event":"push","status":"queued","conclusion":null}]'
      ;;
    *)
      printf 'Unknown mock GH mode: %s\n' "$MOCK_GH_MODE" >&2
      exit 1
      ;;
  esac
  exit 0
fi

printf 'Unexpected gh invocation: %s\n' "$*" >&2
exit 1
GH

cat > "$tmp_dir/bin/docker" <<'DOCKER'
#!/usr/bin/env bash
set -euo pipefail

reference="${@: -1}"
case "$MOCK_DOCKER_MODE:$reference" in
  transient-error:ghcr.io/dallay/feedback:1.1.0)
    printf 'unexpected status from HEAD request: 503 Service Unavailable\n' >&2
    exit 1
    ;;
  missing-image:docker.io/acme/feedback:1.1.0|missing-and-error:ghcr.io/dallay/feedback:1.1.0)
    printf 'ERROR: %s: not found\n' "$reference" >&2
    exit 1
    ;;
  unrelated-404:ghcr.io/dallay/feedback:1.1.0|missing-and-error:docker.io/acme/feedback:1.1.0)
    printf 'ERROR: failed to authorize: token endpoint returned 404 Not Found\n' >&2
    exit 1
    ;;
  malformed-digest:ghcr.io/dallay/feedback:1.1.0)
    printf '%s\n' 'invalid digest'
    ;;
  mismatched-digest:docker.io/acme/feedback:1.1.0)
    printf 'sha256:%064d\n' 3
    ;;
  *:ghcr.io/dallay/feedback:1.1.0|*:docker.io/acme/feedback:1.1.0)
    printf 'sha256:%064d\n' 2
    ;;
  *:ghcr.io/dallay/feedback:1.0.0|*:docker.io/acme/feedback:1.0.0)
    printf 'sha256:%064d\n' 1
    ;;
  *)
    printf 'Unexpected image reference: %s\n' "$reference" >&2
    exit 1
    ;;
esac
DOCKER

chmod +x "$tmp_dir/bin/gh" "$tmp_dir/bin/docker"
export PATH="$tmp_dir/bin:$PATH"
export GITHUB_REPOSITORY=dallay/feedback
export DOCKERHUB_USERNAME=acme
export DOCKERHUB_LOGIN=success
export GHCR_LOGIN=success
export GH_CALLS_FILE="$tmp_dir/gh-calls"
export CI_WAIT_ATTEMPTS=2
export CI_WAIT_INTERVAL_SECONDS=0

assert_success() {
  local description="$1"
  shift
  if "$@"; then
    printf 'PASS: %s\n' "$description"
  else
    printf 'FAIL: %s\n' "$description" >&2
    exit 1
  fi
}

assert_failure() {
  local description="$1"
  shift
  if "$@"; then
    printf 'FAIL: %s unexpectedly succeeded\n' "$description" >&2
    exit 1
  else
    printf 'PASS: %s\n' "$description"
  fi
}

assert_output_contains() {
  local expected="$1"
  local actual
  actual="$(<"$tmp_dir/output")"
  if [[ "$actual" != *"$expected"* ]]; then
    printf 'Expected output to contain %s, received:\n%s\n' "$expected" "$actual" >&2
    exit 1
  fi
}

run_ci_check() {
  MOCK_GH_MODE="$1" bash "$script_dir/wait-for-release-ci.sh" release-sha
}

run_publication_check() {
  local value="$1"
  : > "$tmp_dir/output"
  RELEASE_PUBLICATION_ENABLED="$value" GITHUB_OUTPUT="$tmp_dir/output" \
    bash "$script_dir/release-publication-enabled.sh"
}

run_latest_selection() {
  local mode="$1"
  : > "$tmp_dir/output"
  MOCK_DOCKER_MODE="$mode" GITHUB_OUTPUT="$tmp_dir/output" \
    bash "$script_dir/select-latest-image.sh"
}

rm -f "$GH_CALLS_FILE"
assert_success 'waits for successful push CI for the exact release SHA' run_ci_check success-after-wait
[[ "$(<"$GH_CALLS_FILE")" == '2' ]]

rm -f "$GH_CALLS_FILE"
assert_failure 'rejects failed CI for the release SHA' run_ci_check failed

rm -f "$GH_CALLS_FILE"
assert_failure 'does not accept a pull-request CI run for the release SHA' run_ci_check pull-request-only

rm -f "$GH_CALLS_FILE"
assert_failure 'times out while CI remains queued' run_ci_check queued

assert_success 'enables publication for the exact lowercase true value' run_publication_check true
assert_output_contains 'enabled=true'

assert_success 'does not enable publication for uppercase TRUE' run_publication_check TRUE
assert_output_contains 'enabled=false'

assert_success 'selects the newest matching image digest' run_latest_selection matching
assert_output_contains 'latest_tag=v1.1.0'
assert_output_contains "$(printf 'digest=sha256:%064d' 2)"

assert_success 'falls back only when the newest release image is confirmed missing' run_latest_selection missing-image
assert_output_contains 'latest_tag=v1.0.0'
assert_output_contains "$(printf 'digest=sha256:%064d' 1)"

assert_failure 'fails closed on a transient registry inspection error' run_latest_selection transient-error
[[ ! -s "$tmp_dir/output" ]]

assert_failure 'fails closed when registries publish different digests' run_latest_selection mismatched-digest
[[ ! -s "$tmp_dir/output" ]]

assert_failure 'fails closed on an unrelated HTTP 404' run_latest_selection unrelated-404
[[ ! -s "$tmp_dir/output" ]]

assert_failure 'fails closed when one image is missing and the other inspection fails' run_latest_selection missing-and-error
[[ ! -s "$tmp_dir/output" ]]

assert_failure 'fails closed on malformed digest output' run_latest_selection malformed-digest
[[ ! -s "$tmp_dir/output" ]]

assert_failure 'fails closed if listing releases returns an error' run_latest_selection listing-error
[[ ! -s "$tmp_dir/output" ]]

GHCR_LOGIN=failure assert_failure 'fails closed if a registry login failed' run_latest_selection matching
[[ ! -s "$tmp_dir/output" ]]
