"""Summarize the pinned cargo-mutants outcome format without masking gaps."""

import argparse
import json
from pathlib import Path


COUNTS = (
    ("total_mutants", "Completed mutants"),
    ("caught", "Caught by tests"),
    ("missed", "Survived"),
    ("timeout", "Timed out"),
    ("unviable", "Could not compile"),
)


def complete_counts(outcome):
    if not isinstance(outcome, dict) or not outcome.get("end_time"):
        return False
    if not all(type(outcome.get(key)) is int and outcome[key] >= 0 for key, _ in COUNTS):
        return False
    return outcome["total_mutants"] == sum(outcome[key] for key, _ in COUNTS[1:])


def report(outcome, code, elapsed):
    valid = complete_counts(outcome)
    if code == 4:
        verdict = "Baseline failed; no mutation result."
    elif code == 3:
        verdict = "Timed out; see the report for affected mutants."
    elif code not in (0, 2):
        verdict = "The mutation runner failed; see the job log."
    elif not valid:
        verdict = "Report is missing or incomplete; no testing claim."
    elif outcome["timeout"]:
        verdict = "Timed out; see the report for affected mutants."
    elif outcome["missed"]:
        verdict = "Survivors require review; this pilot is advisory."
    elif not outcome["caught"]:
        verdict = "No viable mutants tested; this is not a pass."
    else:
        verdict = "All viable mutants tested were caught."
    lines = [
        "### Feedback mutation pilot (advisory)",
        "",
        "- Scope: feedback statuses and duplicate groups (full two-file baseline)",
        f"- Wall time: {elapsed} seconds",
        f"- Result: **{verdict}**",
    ]
    if valid:
        lines.extend(["", "| Outcome | Count |", "| --- | ---: |"])
        lines.extend(f"| {label} | {outcome[key]} |" for key, label in COUNTS)
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("code", type=int)
    parser.add_argument("elapsed", type=int)
    args = parser.parse_args()
    try:
        outcome = json.loads(Path("mutants.out/outcomes.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        outcome = None
    print(report(outcome, args.code, args.elapsed))
    if args.code in (0, 2) and not complete_counts(outcome):
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
