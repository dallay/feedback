#!/usr/bin/env bash
# Run only the two approved business-rule modules; no database or network services.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
files=(src/feedback/domain/status.rs src/feedback/domain/duplicate.rs)
flags=(
    --file "${files[0]}" --file "${files[1]}"
    --timeout 20 --cargo-arg=--locked --cargo-arg=--lib
    --cargo-test-arg=feedback::domain::
)
# The local default lets cargo-mutants make an isolated copy. Only a disposable CI checkout mutates in place.
if [[ "${GITHUB_ACTIONS:-}" == true ]]; then
    flags+=(--in-place)
fi

start=$SECONDS
result=0
cargo mutants "${flags[@]}" || result=$?
python3 scripts/feedback-mutation-report.py "$result" "$((SECONDS - start))" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
# Survivors are deliberately advisory. Timeouts, baseline failures and tool errors remain visible failures.
case "$result" in
    0) ;;
    2) echo '::warning::Surviving mutations require investigation. See the mutation report.' ;;
    *) exit "$result" ;;
esac
