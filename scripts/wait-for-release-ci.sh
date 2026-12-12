#!/usr/bin/env bash
set -euo pipefail

release_sha="${1:?Usage: wait-for-release-ci.sh <commit-sha>}"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required}"

max_attempts="${CI_WAIT_ATTEMPTS:-270}"
wait_interval_seconds="${CI_WAIT_INTERVAL_SECONDS:-10}"

if [[ ! "$max_attempts" =~ ^[1-9][0-9]*$ ]]; then
  printf 'CI_WAIT_ATTEMPTS must be a positive integer.\n' >&2
  exit 2
fi
if [[ ! "$wait_interval_seconds" =~ ^[0-9]+$ ]]; then
  printf 'CI_WAIT_INTERVAL_SECONDS must be a non-negative integer.\n' >&2
  exit 2
fi

for ((attempt = 1; attempt <= max_attempts; attempt++)); do
  ci_runs="$(gh run list \
    --repo "$GITHUB_REPOSITORY" \
    --workflow ci.yml \
    --branch main \
    --commit "$release_sha" \
    --event push \
    --json conclusion,event,headSha,headBranch,status \
    --limit 100)"

  if jq --exit-status --arg sha "$release_sha" \
    'any(.[]; .headSha == $sha and .headBranch == "main" and .event == "push" and .status == "completed" and .conclusion == "success")' \
    <<< "$ci_runs" >/dev/null; then
    printf 'Found successful CI for release commit %s.\n' "$release_sha"
    exit 0
  fi

  if jq --exit-status --arg sha "$release_sha" \
    'any(.[]; .headSha == $sha and .headBranch == "main" and .event == "push" and (.status == "queued" or .status == "in_progress" or .status == "waiting" or .status == "requested" or .status == "pending"))' \
    <<< "$ci_runs" >/dev/null; then
    printf 'CI for %s is still running (attempt %s/%s).\n' "$release_sha" "$attempt" "$max_attempts"
  elif jq --exit-status 'length == 0' <<< "$ci_runs" >/dev/null; then
    printf 'No CI run is visible yet for %s (attempt %s/%s).\n' "$release_sha" "$attempt" "$max_attempts"
  else
    printf 'CI for release commit %s completed without a successful push run on main.\n' "$release_sha" >&2
    exit 1
  fi

  if ((attempt < max_attempts)); then
    sleep "$wait_interval_seconds"
  fi
done

printf 'Timed out waiting for successful CI for release commit %s.\n' "$release_sha" >&2
exit 1
