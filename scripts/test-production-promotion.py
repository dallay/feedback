"""Offline release promotion tests; no GitHub credentials or registry writes."""

import base64
import importlib.util
from pathlib import Path
import re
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
    def test_real_production_compose_preserves_everything_but_the_image_pin(self):
        real = (Path(__file__).resolve().parents[1] / promotion.COMPOSE).read_text()
        changed, before, after = promotion.plan(real, "999.0.0", NEXT)
        self.assertEqual(changed, real.replace(before, after, 1))
        self.assertEqual(len([line for line in changed.splitlines() if after in line]), 1)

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
            if "/releases/tags/" in endpoint:
                return {"tag_name": latest, "draft": False, "prerelease": False}
            if endpoint.endswith("/git/ref/heads/main"):
                return {"object": {"sha": main}}
            if "/pulls?" in endpoint:
                return [{"state": "closed"}] if duplicate and "state=all" in endpoint else []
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
            if latest != "v0.10.0":
                with self.assertRaises(ValueError):
                    promotion.propose("0.10.0", NEXT)
            elif not valid or main != BASE:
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


class RetirementTests(unittest.TestCase):
    def make_pr(self, num, version, *, actor=promotion.BOT_ID, sha=BASE):
        return {
            "number": num, "state": "open", "draft": False, "body": "Existing evidence",
            "user": {"id": actor}, "base": {"ref": "main"},
            "head": {"ref": f"automation/promote-v{version}", "sha": sha,
                     "repo": {"full_name": promotion.REPO}},
        }

    def scenario(self, *, status="success", old_changed=False, extra_file=False, fast_merge=False):
        older = self.make_pr(62, "0.3.0")
        new = self.make_pr(99, "0.4.0", sha=CHILD)
        if fast_merge:
            new.update(state="closed", merged=True)
        human = self.make_pr(60, "0.2.0", actor=999)
        newer = self.make_pr(100, "0.5.0")
        pulls = {pr["number"]: pr for pr in (older, new, human, newer)}
        writes = []
        prefix = f"repos/{promotion.REPO}"
        def fake_api(endpoint, payload=None, method="POST"):
            if payload is not None:
                writes.append((endpoint, payload, method))
                return {}
            if "/pulls?" in endpoint:
                return [pr for pr in pulls.values()
                        if pr["state"] == ("closed" if "state=closed" in endpoint else "open")]
            if "/files?" in endpoint:
                num = int(endpoint.split("/pulls/")[1].split("/")[0])
                version = pulls[num]["head"]["ref"].split("-v")[1]
                updated = SOURCE.replace("0.9.0", "0.1.0")
                pin = updated.splitlines()[1]
                file = {"filename": promotion.COMPOSE, "status": "modified",
                        "additions": 1, "deletions": 1,
                        "patch": f"@@ -1,2 +1,2 @@\n-{pin}\n+{pin.replace('0.1.0', version).replace(DIGEST, NEXT)}"}
                return [file, {"filename": "other"}] if num == 62 and extra_file else [file]
            if "/actions/workflows/" in endpoint:
                return {"workflow_runs": [{"head_sha": CHILD, "conclusion": status}]}
            if "/pulls/" in endpoint:
                num = int(endpoint.rsplit("/", 1)[1])
                return self.make_pr(62, "0.3.0", sha="c" * 40) if num == 62 and old_changed else pulls[num]
            raise AssertionError(endpoint)
        with patch.object(promotion, "api", side_effect=fake_api):
            promotion.retire("automation/promote-v0.4.0", CHILD)
        return writes, prefix

    def test_only_older_bot_candidate_is_closed_after_green_ci(self):
        writes, prefix = self.scenario()
        self.assertEqual(len(writes), 1)
        endpoint, payload, method = writes[0]
        self.assertEqual((endpoint, method, payload["state"]), (f"{prefix}/pulls/62", "PATCH", "closed"))
        self.assertIn("Superseded by #99", payload["body"])
        self.assertIn("Existing evidence", payload["body"])

    def test_superseded_candidate_is_retired_even_after_a_fast_human_merge(self):
        writes, _ = self.scenario(fast_merge=True)
        self.assertEqual(len(writes), 1)
        self.assertEqual(writes[0][1]["state"], "closed")

    def test_pending_ci_extra_changes_and_concurrent_push_preserve_candidate(self):
        for options in ({"status": None}, {"status": "failure"}, {"old_changed": True}, {"extra_file": True}):
            with self.subTest(options=options):
                self.assertEqual(self.scenario(**options)[0], [])


REPO_ROOT = Path(__file__).resolve().parents[1]
RUNBOOK = "deploy/production/README.md"
SERVICE_KEY = re.compile(r"^([A-Za-z0-9_.-]+):(?:\s*(?:#.*)?)?$")
APPLICATION_ALIAS = re.compile(r"\*application(?=$|[\s,\]#])")


def application_services(compose_text):
    """Return service names under `services:` that inherit the `&application` anchor."""
    services = []
    in_services = False
    service_indent = None
    current_service = None
    in_merge_list = False
    merge_indent = None

    for raw_line in compose_text.splitlines():
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        indent = len(raw_line) - len(raw_line.lstrip(" "))

        if not in_services:
            if indent == 0 and stripped.startswith("services:"):
                in_services = True
            continue

        if indent == 0:
            break

        if service_indent is None:
            service_indent = indent

        if indent == service_indent:
            match = SERVICE_KEY.match(stripped)
            current_service = match[1] if match else None
            in_merge_list = False
            merge_indent = None
            continue

        if current_service is None or current_service in services:
            continue

        if in_merge_list:
            if indent > merge_indent and stripped.startswith("-"):
                if APPLICATION_ALIAS.search(stripped):
                    services.append(current_service)
                continue
            in_merge_list = False
            merge_indent = None

        if stripped.startswith("<<:"):
            value = stripped[3:].split("#", 1)[0].strip()
            if not value:
                in_merge_list = True
                merge_indent = indent
            elif APPLICATION_ALIAS.search(value):
                services.append(current_service)

    return services


def undocumented_application_services(compose_text, runbook_text):
    """Return `&application` services missing as standalone names in the runbook."""
    return [
        service
        for service in application_services(compose_text)
        if not re.search(rf"(?<![A-Za-z0-9_-]){re.escape(service)}(?![A-Za-z0-9_-])", runbook_text)
    ]


class RunbookContractTests(unittest.TestCase):
    def test_production_runbook_documents_all_application_services(self):
        compose_text = (REPO_ROOT / promotion.COMPOSE).read_text(encoding="utf-8")
        runbook_text = (REPO_ROOT / RUNBOOK).read_text(encoding="utf-8")
        services = application_services(compose_text)
        self.assertTrue({"web", "worker", "scheduler"}.issubset(services))
        self.assertNotIn("db", services)
        self.assertEqual(undocumented_application_services(compose_text, runbook_text), [])

    def test_undocumented_mock_application_service_fails_runbook_contract(self):
        compose_text = (REPO_ROOT / promotion.COMPOSE).read_text(encoding="utf-8")
        runbook_text = (REPO_ROOT / RUNBOOK).read_text(encoding="utf-8")
        mock_compose = compose_text.replace(
            "\n    db:\n",
            "\n    auditor:\n        <<: *application\n        command: [audit:work]\n    db:\n",
            1,
        )
        self.assertIn("auditor", application_services(mock_compose))
        self.assertEqual(undocumented_application_services(mock_compose, runbook_text), ["auditor"])


if __name__ == "__main__":
    unittest.main()
