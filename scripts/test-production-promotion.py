"""Offline release promotion tests; no GitHub credentials or registry writes."""

import base64
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("promotion", Path(__file__).with_name("propose-production-promotion.py"))
promotion = importlib.util.module_from_spec(spec)
spec.loader.exec_module(promotion)
BASE = "a" * 40
CHILD = "b" * 40
DIGEST = "sha256:" + "1" * 64
NEXT = "sha256:" + "2" * 64
BRANCH = "refs/heads/automation/promote-v0.10.0"
SOURCE = f"x-application: &application\n  image: ghcr.io/dallay/feedback:0.9.0@{DIGEST}\nservices:\n  db:\n    image: postgres:18\n"


class PromotionTests(unittest.TestCase):
    def test_numeric_version_and_one_line_change(self):
        changed, before, after = promotion.plan(SOURCE, "0.10.0", NEXT)
        self.assertEqual(changed, SOURCE.replace(before, after))
        self.assertEqual((before, after), ("0.9.0@" + DIGEST, "0.10.0@" + NEXT))

    def test_downgrade_and_identical_image_are_noops(self):
        self.assertIsNone(promotion.plan(SOURCE, "0.2.0", NEXT))
        self.assertIsNone(promotion.plan(SOURCE, "0.9.0", DIGEST))

    def test_invalid_or_retargeted_version_and_ambiguous_pin_fail(self):
        for args in [(SOURCE, "0.9.0", NEXT), (SOURCE, "latest", NEXT), (SOURCE, "٠.١.٢", NEXT),
                     (SOURCE, "1٠.0.0", NEXT),
                     (SOURCE, "0.10.0", "latest"),
                     (SOURCE * 2, "0.10.0", NEXT), ("#\n" + SOURCE, "0.10.0", NEXT)]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                promotion.plan(*args)

    def simulate(self, *, latest="v0.10.0", duplicate=False, branch=None, valid=True, main=BASE):
        writes = []
        def mock_api(endpoint, payload=None):
            if payload is not None:
                writes.append((endpoint, payload))
            if endpoint.endswith("/releases/latest"):
                return {"tag_name": latest}
            if endpoint.endswith("/git/ref/heads/main"):
                return {"object": {"sha": main}}
            if "/pulls?" in endpoint:
                return [{"state": "closed"}] if duplicate else []
            if "/git/matching-refs/" in endpoint:
                return [{"ref": BRANCH, "object": {"sha": branch}}] if branch else []
            if endpoint == "graphql":
                return {"data": {"createCommitOnBranch": {"commit": {"signature": {"isValid": valid}}}}}
            if endpoint.endswith("/pulls"):
                return {"html_url": "https://example.invalid/pr"}
            if endpoint.endswith("/git/refs"):
                return {}
            raise AssertionError(endpoint)
        with patch.object(promotion.Path, "read_bytes", return_value=SOURCE.encode()), \
             patch.object(promotion.subprocess, "check_output", return_value=BASE), \
             patch.object(promotion, "api", side_effect=mock_api):
            if not valid or main != BASE:
                with self.assertRaises(RuntimeError):
                    promotion.propose("0.10.0", NEXT)
            else:
                promotion.propose("0.10.0", NEXT)
        return writes

    def test_creates_signed_compose_only_commit_and_pr(self):
        ref, commit, pr = self.simulate()
        self.assertEqual(ref[1], {"ref": BRANCH, "sha": BASE})
        data = commit[1]["variables"]["input"]
        self.assertEqual(data["expectedHeadOid"], BASE)
        self.assertEqual(data["branch"]["branchName"], BRANCH.removeprefix("refs/heads/"))
        self.assertEqual(len(data["fileChanges"]["additions"]), 1)
        file = data["fileChanges"]["additions"][0]
        self.assertEqual(file["path"], promotion.COMPOSE)
        self.assertEqual(base64.b64decode(file["contents"]).decode(), promotion.plan(SOURCE, "0.10.0", NEXT)[0])
        self.assertEqual(pr[1]["base"], "main")

    def test_stale_release_existing_pr_or_main_race_do_not_write(self):
        self.assertEqual(self.simulate(latest="v0.11.0"), [])
        self.assertEqual(self.simulate(duplicate=True), [])
        self.assertEqual(self.simulate(main=CHILD), [])

    def test_retry_after_ref_creation_and_unsigned_commit(self):
        writes = self.simulate(branch=BASE)
        self.assertEqual([x[0] for x in writes], ["graphql", "repos/dallay/feedback/pulls"])
        self.assertEqual([x[0] for x in self.simulate(valid=False)], ["repos/dallay/feedback/git/refs", "graphql"])


if __name__ == "__main__":
    unittest.main()
