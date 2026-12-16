"""Regression cases for advisory mutation report classification."""

import unittest
from runpy import run_path

report = run_path("scripts/feedback-mutation-report.py")["report"]
COMPLETED = "2026-12-16T07:25:00Z"


class FeedbackMutationReportTest(unittest.TestCase):
    def test_completed_run_keeps_all_outcomes_separate(self):
        outcome = {"end_time": COMPLETED, "total_mutants": 6, "caught": 3, "missed": 2, "timeout": 0, "unviable": 1}
        result = report(outcome, 2, 42)
        self.assertIn("Survivors require review", result)
        self.assertIn("| Survived | 2 |", result)
        self.assertIn("| Could not compile | 1 |", result)
        self.assertIn("42 seconds", result)

    def test_empty_or_all_unviable_is_not_a_pass(self):
        for total in (0, 3):
            with self.subTest(total=total):
                outcome = {"end_time": COMPLETED, "total_mutants": total, "caught": 0, "missed": 0, "timeout": 0, "unviable": total}
                self.assertIn("No viable mutants tested", report(outcome, 0, 1))

    def test_timeout_and_incomplete_baseline_are_distinct(self):
        timed_out = {"end_time": COMPLETED, "total_mutants": 1, "caught": 0, "missed": 0, "timeout": 1, "unviable": 0}
        self.assertIn("Timed out", report(timed_out, 3, 20))
        self.assertIn("Baseline failed", report(None, 4, 10))

    def test_success_without_outcomes_cannot_claim_good_coverage(self):
        self.assertIn("Report is missing", report(None, 0, 0))


    def test_partial_outcomes_are_not_a_success(self):
        partial = {"end_time": None, "total_mutants": 1, "caught": 1, "missed": 0, "timeout": 0, "unviable": 0}
        self.assertIn("Report is missing or incomplete", report(partial, 0, 0))


if __name__ == "__main__":
    unittest.main()
