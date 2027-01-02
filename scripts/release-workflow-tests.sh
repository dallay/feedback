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

if [[ "$1" == api && "$2" == repos/dallay/feedback/* ]]; then
  sha="$(printf '%040d' 1)"
  case "$2" in
    */releases/tags/v1.1.0)
      printf '%s\n' '{"tag_name":"v1.1.0","draft":false,"prerelease":false}'
      ;;
    */commits/v1.1.0) printf '%s\n' "$sha" ;;
    */actions/runs/99)
      case "$MOCK_DOCKER_MODE" in
        retry-dispatch-*)
          event=workflow_dispatch
          branch=main
          title="Release v1.1.0"
          if [[ "$MOCK_DOCKER_MODE" == retry-dispatch-wrong-tag ]]; then title="Release v1.2.0"; fi
          if [[ "$MOCK_DOCKER_MODE" == retry-dispatch-wrong-branch ]]; then branch="feature"; fi
          if [[ "$MOCK_DOCKER_MODE" == retry-dispatch-wrong-event ]]; then event=push; fi
          printf '{"path":".github/workflows/release.yml","event":"%s","head_repository":{"full_name":"dallay/feedback"},"head_branch":"%s","display_title":"%s","head_sha":"%040d","run_attempt":1}\n' "$event" "$branch" "$title" 7
          ;;
        *)
      printf '{"path":".github/workflows/release.yml","event":"release","head_repository":{"full_name":"dallay/feedback"},"head_sha":"%s","run_attempt":1}\n' "$sha"
          ;;
      esac
      ;;
    */actions/runs/99/jobs\?filter=all\&per_page=100)
      result=success
      if [[ "$MOCK_DOCKER_MODE" == failed-smoke ]]; then result=failure; fi
      published=success
      if [[ "$MOCK_DOCKER_MODE" == retry-dispatch-unpublished ]]; then published=skipped; fi
      if [[ "$MOCK_DOCKER_MODE" == retry-dispatch-native-* ]]; then
        arm=success
        assembly=success
        if [[ "$MOCK_DOCKER_MODE" == retry-dispatch-native-failed-arm ]]; then arm=failure; fi
        if [[ "$MOCK_DOCKER_MODE" == retry-dispatch-native-missing-index ]]; then assembly=skipped; fi
        printf '{"total_count":5,"jobs":[{"name":"Verify release tag and CI","conclusion":"success","id":1},{"name":"Build and smoke-test release image (amd64)","conclusion":"success","id":2},{"name":"Build and smoke-test release image (arm64)","conclusion":"%s","id":3},{"name":"Validate and assemble both native images","conclusion":"%s","id":4},{"name":"Publish image to GHCR and Docker Hub","conclusion":"success","id":5}]}\n' "$arm" "$assembly"
        exit 0
      fi
      printf '{"total_count":4,"jobs":[{"name":"Verify release tag and CI","conclusion":"success","run_attempt":1,"id":1},{"name":"Build and smoke-test release image","conclusion":"success","run_attempt":1,"id":2},{"name":"Build and smoke-test release image","conclusion":"%s","run_attempt":2,"id":3},{"name":"Publish image to GHCR and Docker Hub","conclusion":"%s","run_attempt":2,"id":4}]}\n' "$result" "$published"
      ;;
    *) exit 1 ;;
  esac
  exit 0
fi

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

if [[ "${MOCK_DOCKER_MODE:-}" == retry-* || "${MOCK_DOCKER_MODE:-}" == failed-smoke ]]; then
  case "$1 $2" in
    'buildx imagetools')
      if [[ "$4" == --raw ]]; then
        printf '{"manifests":[{"digest":"sha256:%064d","platform":{"os":"linux","architecture":"amd64"}},{"digest":"sha256:%064d","platform":{"os":"linux","architecture":"arm64"}}]}\n' 3 4
      else
        version_digest=2
        if [[ "$MOCK_DOCKER_MODE" == retry-moved ]]; then
          if [[ -f "$RETRY_SEEN" ]]; then version_digest=5; fi
          : > "$RETRY_SEEN"
        fi
        printf 'sha256:%064d\n' "$version_digest"
      fi
      ;;
    'pull --platform') : ;;
    'image inspect')
      if [[ "$4" == *image.revision* ]]; then
        revision=1
        if [[ "$MOCK_DOCKER_MODE" == retry-wrong-revision ]]; then revision=9; fi
        printf '%040d\n' "$revision"
      else
        printf '%s\n' '1.1.0'
      fi
      ;;
    *) exit 1 ;;
  esac
  exit 0
fi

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

run_promotion_retry() {
  : > "$tmp_dir/output"
  rm -f "$tmp_dir/retry-seen"
  MOCK_DOCKER_MODE="$1" RELEASE_TAG=v1.1.0 RELEASE_RUN_ID=99 \
    RETRY_SEEN="$tmp_dir/retry-seen" GITHUB_OUTPUT="$tmp_dir/output" \
    bash "$script_dir/verify-published-promotion-image.sh"
}

assert_success 'retry verifies existing GHCR digest and both architectures without a build' run_promotion_retry retry-valid
assert_output_contains 'version=1.1.0'
assert_output_contains "$(printf 'digest=sha256:%064d' 2)"
assert_failure 'retry rejects an image from a different commit' run_promotion_retry retry-wrong-revision
[[ ! -s "$tmp_dir/output" ]]
assert_failure 'retry rejects a moved tag during inspection' run_promotion_retry retry-moved
[[ ! -s "$tmp_dir/output" ]]
assert_failure 'retry rejects a release without a passing smoke test' run_promotion_retry failed-smoke
[[ ! -s "$tmp_dir/output" ]]

assert_success 'retry binds a successful main dispatch to the requested tag and image, not the main SHA' run_promotion_retry retry-dispatch-valid
assert_output_contains 'version=1.1.0'
assert_failure 'retry rejects a dispatch for another tag' run_promotion_retry retry-dispatch-wrong-tag
assert_failure 'retry rejects a dispatch from a different branch' run_promotion_retry retry-dispatch-wrong-branch
assert_failure 'retry rejects a different trigger even on main' run_promotion_retry retry-dispatch-wrong-event
assert_failure 'retry rejects a dispatch that did not publish' run_promotion_retry retry-dispatch-unpublished
assert_success 'retry accepts both native smoke tests and a verified index' run_promotion_retry retry-dispatch-native-success
assert_output_contains 'version=1.1.0'
assert_failure 'retry rejects failed native ARM64 smoke' run_promotion_retry retry-dispatch-native-failed-arm
assert_failure 'retry rejects a missing native index' run_promotion_retry retry-dispatch-native-missing-index

repo_root="$(cd "$script_dir/.." && pwd)"
release_please_workflow="$repo_root/.github/workflows/release-please.yml"

check_release_please_token_contract() {
  local workflow_file="${1:-$release_please_workflow}"
  ruby -ryaml -e '
    workflow = YAML.safe_load_file(ARGV[0], permitted_classes: [], aliases: false)
    abort("Expected workflow mapping") unless workflow.is_a?(Hash)

    jobs = workflow["jobs"]
    release_job = jobs.is_a?(Hash) ? jobs["release-please"] : nil
    steps = release_job.is_a?(Hash) ? release_job["steps"] : nil
    abort("Expected release-please job steps array") unless steps.is_a?(Array)

    token_idx = steps.index { |s| s.is_a?(Hash) && s["id"] == "app-token" }
    release_idx = steps.index { |s| s.is_a?(Hash) && s["id"] == "release" }
    abort("Missing app-token step") if token_idx.nil?
    abort("Missing release step") if release_idx.nil?
    abort("Expected app-token step before release step") unless token_idx < release_idx

    token_step = steps[token_idx]
    release_step = steps[release_idx]

    unless token_step["uses"].to_s.start_with?("actions/create-github-app-token@")
      abort("Unexpected token action: #{token_step["uses"].inspect}")
    end

    expected_token_with = {
      "client-id" => "${{ secrets.APP_ID }}",
      "private-key" => "${{ secrets.APP_PRIVATE_KEY }}",
      "permission-contents" => "write",
      "permission-issues" => "write",
      "permission-pull-requests" => "write"
    }
    actual_token_with = token_step["with"]
    unless actual_token_with == expected_token_with
      abort("Unexpected app-token inputs: expected #{expected_token_with.inspect}, got #{actual_token_with.inspect}")
    end

    unless release_step["uses"].to_s.start_with?("googleapis/release-please-action@")
      abort("Unexpected release action: #{release_step["uses"].inspect}")
    end

    expected_release_token = "${{ steps.app-token.outputs.token }}"
    actual_release_token = release_step.dig("with", "token")
    unless actual_release_token == expected_release_token
      abort("Unexpected release token handoff: expected #{expected_release_token.inspect}, got #{actual_release_token.inspect}")
    end
  ' "$workflow_file"
}

assert_success 'release-please workflow scopes GitHub App token to exact three permissions and preserves handoff' \
  check_release_please_token_contract

ruby -e 'File.write(ARGV[1], File.read(ARGV[0]).sub(/^.*permission-issues: write\n/, ""))' \
  "$release_please_workflow" "$tmp_dir/release-please-missing-perm.yml"
assert_failure 'release-please contract rejects missing permission-issues input' \
  check_release_please_token_contract "$tmp_dir/release-please-missing-perm.yml"

ruby -e 'File.write(ARGV[1], File.read(ARGV[0]).sub(/(permission-pull-requests: write\n)/, "\\1                  permission-packages: write\n"))' \
  "$release_please_workflow" "$tmp_dir/release-please-extra-perm.yml"
assert_failure 'release-please contract rejects unexpected extra permission input' \
  check_release_please_token_contract "$tmp_dir/release-please-extra-perm.yml"

ruby -e 'File.write(ARGV[1], File.read(ARGV[0]).sub("steps.app-token.outputs.token", "github.token"))' \
  "$release_please_workflow" "$tmp_dir/release-please-bad-handoff.yml"
assert_failure 'release-please contract rejects changed Release Please token handoff' \
  check_release_please_token_contract "$tmp_dir/release-please-bad-handoff.yml"

release_workflow="$repo_root/.github/workflows/release.yml"

check_release_attestation_contract() {
  local workflow_file="${1:-$release_workflow}"
  ruby -ryaml -e '
    workflow = YAML.safe_load_file(ARGV[0], permitted_classes: [], aliases: false)
    abort("Expected workflow mapping") unless workflow.is_a?(Hash)

    jobs = workflow["jobs"]
    abort("Expected jobs mapping") unless jobs.is_a?(Hash)

    expected_names = {
      "verify-release" => "Verify release tag and CI",
      "image-smoke" => "Build and smoke-test release image (${{ matrix.arch }})",
      "assemble-images" => "Validate and assemble both native images",
      "publish-images" => "Publish image to GHCR and Docker Hub"
    }
    expected_names.each do |job_id, display_name|
      actual_name = jobs.dig(job_id, "name")
      unless actual_name == display_name
        abort("Expected #{job_id} display name #{display_name.inspect}, got #{actual_name.inspect}")
      end
    end

    publish_job = jobs["publish-images"]
    expected_publish_perms = { "contents" => "read", "packages" => "write" }
    unless publish_job["permissions"] == expected_publish_perms
      abort("Unexpected publish-images permissions: #{publish_job["permissions"].inspect}")
    end

    attest_job = jobs["attest-images"]
    abort("Missing attest-images job") unless attest_job.is_a?(Hash)

    unless attest_job["needs"] == ["verify-release", "publish-images"]
      abort("Unexpected attest-images needs: #{attest_job["needs"].inspect}")
    end

    attest_if = attest_job["if"].to_s
    %w[workflow_dispatch refs/heads/main needs.publish-images.result].each do |token|
      abort("Expected attest-images if to check #{token}: #{attest_if.inspect}") unless attest_if.include?(token)
    end

    expected_attest_perms = {
      "contents" => "read",
      "id-token" => "write",
      "attestations" => "write"
    }
    unless attest_job["permissions"] == expected_attest_perms
      abort("Unexpected attest-images permissions: #{attest_job["permissions"].inspect}")
    end

    if attest_job.inspect.include?("DOCKERHUB_TOKEN")
      abort("attest-images must not reference DOCKERHUB_TOKEN")
    end

    steps = attest_job["steps"]
    abort("Expected attest-images steps array") unless steps.is_a?(Array)

    steps.each do |step|
      if step["if"].to_s.include?("secrets.")
        abort("Step if must not directly reference secrets: #{step["if"].inspect}")
      end
    end

    attest_steps = steps.select { |s| s.is_a?(Hash) && s["uses"].to_s.start_with?("actions/attest-build-provenance@") }
    abort("Expected 2 attest-build-provenance steps, got #{attest_steps.length}") unless attest_steps.length == 2

    sha_pattern = /\Aactions\/attest-build-provenance@[0-9a-f]{40}\z/
    attest_steps.each do |step|
      unless sha_pattern.match?(step["uses"].to_s)
        abort("Expected 40-char SHA pin on #{step["uses"].inspect}")
      end
      digest = step.dig("with", "subject-digest")
      unless digest == "${{ needs.publish-images.outputs.digest }}"
        abort("Unexpected subject-digest: #{digest.inspect}")
      end
    end

    ghcr_step = attest_steps.find { |s| s.dig("with", "subject-name") == "ghcr.io/${{ github.repository }}" }
    abort("Missing GHCR attestation step") if ghcr_step.nil?

    dockerhub_step = attest_steps.find { |s| s.dig("with", "subject-name") == "docker.io/${{ secrets.DOCKERHUB_USERNAME }}/feedback" }
    abort("Missing Docker Hub attestation step") if dockerhub_step.nil?
    abort("Docker Hub attestation step must be gated when DOCKERHUB_USERNAME is configured") if dockerhub_step["if"].to_s.empty?

    %w[update-latest propose-production-promotion].each do |downstream|
      job = jobs[downstream]
      abort("Missing #{downstream} job") unless job.is_a?(Hash)
      needs = Array(job["needs"])
      abort("#{downstream} must depend on attest-images") unless needs.include?("attest-images")
      unless job["if"].to_s.include?("needs.attest-images.result == '\''success'\''")
        abort("#{downstream} must require attest-images to succeed: #{job["if"].inspect}")
      end
    end

    summary_job = jobs["release-summary"]
    abort("release-summary must depend on attest-images") unless Array(summary_job["needs"]).include?("attest-images")
    summary_env = summary_job["steps"].first["env"]
    unless summary_env["ATTEST_RESULT"] == "${{ needs.attest-images.result }}"
      abort("release-summary must expose ATTEST_RESULT from needs.attest-images.result")
    end
  ' "$workflow_file"
}

assert_success 'release workflow isolates post-publish attestation with least privilege and gates promotion' \
  check_release_attestation_contract

ruby -e 'File.write(ARGV[1], File.read(ARGV[0]).sub(/(attestations: write\n)/, "\\1            packages: write\n"))' \
  "$release_workflow" "$tmp_dir/release-attest-extra-perm.yml"
assert_failure 'release attestation contract rejects packages: write on attest-images' \
  check_release_attestation_contract "$tmp_dir/release-attest-extra-perm.yml"

ruby -e 'File.write(ARGV[1], File.read(ARGV[0]).sub(/(packages: write\n)/, "\\1            id-token: write\n"))' \
  "$release_workflow" "$tmp_dir/release-publish-extra-perm.yml"
assert_failure 'release attestation contract rejects id-token: write on publish-images' \
  check_release_attestation_contract "$tmp_dir/release-publish-extra-perm.yml"

ruby -e 'File.write(ARGV[1], File.read(ARGV[0]).sub(/actions\/attest-build-provenance@[0-9a-f]{40}/, "actions/attest-build-provenance@v4"))' \
  "$release_workflow" "$tmp_dir/release-unpinned-attest.yml"
assert_failure 'release attestation contract rejects unpinned attest-build-provenance action' \
  check_release_attestation_contract "$tmp_dir/release-unpinned-attest.yml"
