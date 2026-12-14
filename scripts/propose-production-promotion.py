#!/usr/bin/env python3
"""Propose the verified release image without writing to main or calling Dokploy."""

import base64
import json
import os
from pathlib import Path
import re
import subprocess

REPO = "dallay/feedback"
COMPOSE = "deploy/production/docker-compose.yml"
VERSION = r"(?a:(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))"
DIGEST = r"sha256:[0-9a-f]{64}"
PROMOTION_BRANCH = re.compile(rf"automation/promote-v({VERSION})")
BOT_ID = 172063952
PIN = re.compile(rf"^([ ]+image: ghcr\.io/{REPO}:)({VERSION})@({DIGEST})$", re.MULTILINE)
COMMIT = """
mutation($input: CreateCommitOnBranchInput!) {
  createCommitOnBranch(input: $input) { commit { oid signature { isValid } } }
}
"""


def api(endpoint, payload=None, method="POST"):
    command = ["gh", "api", endpoint]
    if payload is not None:
        command += ["--method", method, "--input", "-"]
    env = None
    if "/actions/" in endpoint and (read_token := os.environ.get("ACTIONS_READ_TOKEN")):
        env = {**os.environ, "GH_TOKEN": read_token}
    result = subprocess.run(
        command, input=json.dumps(payload) if payload is not None else None,
        capture_output=True, text=True, check=False, env=env,
    )
    if result.returncode:
        # Keep authorization details and response bodies out of the workflow log.
        raise RuntimeError(f"GitHub API request failed for {endpoint}")
    return json.loads(result.stdout)


def plan(content, version, digest):
    if not re.fullmatch(VERSION, version) or len(version) > 40 or not re.fullmatch(DIGEST, digest):
        raise ValueError("Expected stable version and immutable SHA-256 digest")
    pins = list(PIN.finditer(content))
    if len(pins) != 1 or not content.startswith("x-application: &application\n" + pins[0][0] + "\n"):
        raise ValueError("Expected one shared application image pin")
    pin = pins[0]
    if version_key(version) < version_key(pin[2]):
        return None
    if version == pin[2]:
        if digest != pin[3]:
            raise ValueError("Existing version has a different digest; investigate before proceeding")
        return None
    ref = f"{version}@{digest}"
    return content[:pin.start(2)] + ref + content[pin.end(3):], f"{pin[2]}@{pin[3]}", ref



def version_key(version):
    return tuple(map(int, version.split(".")))


def open_bot_promotions():
    pulls = api(f"repos/{REPO}/pulls?state=open&base=main&per_page=100")
    if len(pulls) == 100:
        raise RuntimeError("Too many open PRs to safely classify promotion candidates")
    for pr in pulls:
        if version := bot_version(pr):
            yield version, pr


def bot_version(pr, *, allow_merged=False):
    active = pr.get("state") == "open" or (allow_merged and pr.get("merged") is True)
    if (not active or pr.get("draft")
            or pr.get("user", {}).get("id") != BOT_ID
            or pr.get("base", {}).get("ref") != "main"
            or (pr.get("head", {}).get("repo") or {}).get("full_name") != REPO):
        return None
    match = PROMOTION_BRANCH.fullmatch(pr["head"]["ref"])
    return match[1] if match else None


def candidate_pin(pr, version):
    files = api(f"repos/{REPO}/pulls/{pr['number']}/files?per_page=2")
    if len(files) != 1:
        return None
    file = files[0]
    if (file["filename"], file["status"], file["additions"], file["deletions"]) != (COMPOSE, "modified", 1, 1):
        return None
    lines = file.get("patch", "").splitlines()
    def pins(sign):
        return [match for line in lines if line.startswith(sign)
                if (match := PIN.fullmatch(line[1:])) is not None]
    removed, added = pins("-"), pins("+")
    if len(removed) != 1 or len(added) != 1:
        return None
    before, after = removed[0], added[0]
    if (after[2] == version and before[1] == after[1]
            and version_key(after[2]) > version_key(before[2])):
        return after[3]
    return None


def passed_ci(pr):
    sha = pr["head"]["sha"]
    runs = api(f"repos/{REPO}/actions/workflows/ci.yml/runs?event=pull_request&head_sha={sha}&per_page=1")
    return any(run["head_sha"] == sha and run["conclusion"] == "success"
               for run in runs["workflow_runs"])


def retire(branch, sha):
    match = PROMOTION_BRANCH.fullmatch(branch)
    if not match or not re.fullmatch(r"[a-f0-9]{40}", sha):
        return
    version = match[1]
    candidates = list(open_bot_promotions())
    prefix = f"repos/{REPO}"
    current = next((pr for v, pr in candidates if v == version and pr["head"]["sha"] == sha), None)
    if current is None:
        same_branch = api(f"{prefix}/pulls?state=closed&base=main&head=dallay:{branch}&per_page=2")
        if len(same_branch) == 1:
            current = api(f"{prefix}/pulls/{same_branch[0]['number']}")
    if (not current or bot_version(current, allow_merged=True) != version
            or current["head"]["sha"] != sha or not candidate_pin(current, version)
            or not passed_ci(current)):
        return
    for old_version, old in candidates:
        if version_key(old_version) >= version_key(version) or not candidate_pin(old, old_version):
            continue
        fresh = api(f"{prefix}/pulls/{old['number']}")
        active = api(f"{prefix}/pulls/{current['number']}")
        if (bot_version(fresh) != old_version or fresh["head"]["sha"] != old["head"]["sha"]
                or bot_version(active, allow_merged=True) != version or active["head"]["sha"] != sha):
            continue
        body = (fresh.get("body") or "").rstrip()
        body += (f"\n\nSuperseded by #{current['number']}: the newer published image "
                 "has a passing promotion CI run. No deployment was performed.\n")
        api(f"{prefix}/pulls/{old['number']}", {"state": "closed", "body": body}, method="PATCH")
        print(f"Closed superseded promotion #{old['number']} in favor of #{current['number']}.")

def propose(version, digest):
    current = Path(COMPOSE).read_bytes().decode("utf-8")
    change = plan(current, version, digest)
    if change is None:
        print("No production upgrade needed.")
        return
    updated, previous, requested = change
    prefix = f"repos/{REPO}"
    release = api(f"{prefix}/releases/tags/v{version}")
    if release["tag_name"] != f"v{version}" or release["draft"] or release["prerelease"]:
        raise ValueError("Promotion requires a published stable release")
    if any(version_key(v) > version_key(version) and passed_ci(pr)
           for v, pr in open_bot_promotions() if candidate_pin(pr, v)):
        print("A newer promotion already passed CI; leaving it as the candidate.")
        return
    base = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if api(f"{prefix}/git/ref/heads/main")["object"]["sha"] != base:
        raise RuntimeError("main advanced during preparation; rerun against current main")
    branch = f"automation/promote-v{version}"
    ref = f"refs/heads/{branch}"
    if api(f"{prefix}/pulls?state=all&base=main&head=dallay:{branch}"):
        print("This release already has a promotion PR; leaving it alone.")
        return
    # Creating the ref and commit separately allows a safe retry if only ref creation completed.
    refs = api(f"{prefix}/git/matching-refs/heads/{branch}")
    head = next((entry["object"]["sha"] for entry in refs if entry["ref"] == ref), None)
    if head is None:
        api(f"{prefix}/git/refs", {"ref": ref, "sha": base})
        head = base
    title = f"chore(deploy): promote Margindrop v{version}"
    if head == base:
        result = api("graphql", {"query": COMMIT, "variables": {"input": {
            "branch": {"repositoryNameWithOwner": REPO, "branchName": branch},
            "expectedHeadOid": base,
            "message": {"headline": title},
            "fileChanges": {"additions": [{"path": COMPOSE, "contents": base64.b64encode(updated.encode()).decode()}]},
        }}})
        signature = result["data"]["createCommitOnBranch"]["commit"]["signature"]
        if not signature or not signature["isValid"]:
            raise RuntimeError("GitHub did not verify the promotion commit signature")
    else:
        existing = api(f"{prefix}/commits/{head}")
        if (not existing["commit"]["verification"]["verified"]
                or [p["sha"] for p in existing["parents"]] != [base]
                or [f["filename"] for f in existing["files"]] != [COMPOSE]):
            raise RuntimeError("Promotion branch already has different changes; no override")
        file = api(f"{prefix}/contents/{COMPOSE}?ref={head}")
        if base64.b64decode(file["content"]).decode("utf-8") != updated:
            raise RuntimeError("Promotion branch does not match the published digest")
    body = f"""## Before
Production pins `ghcr.io/{REPO}:{previous}`.

## After
Production Compose pins `ghcr.io/{REPO}:{requested}` for both web and worker.

The release workflow verified the stable tag, its CI, image smoke test and published registry digest.
This PR does not deploy. After human merge and successful main CI, the private Fénix poller applies the
Compose file. Preserve PostgreSQL, verify web/worker health, and use the prior pin to roll back only if
the database schema remains compatible.
"""
    pr = api(f"{prefix}/pulls", {"title": title, "head": branch, "base": "main", "body": body})
    print(f"Promotion PR: {pr['html_url']}")


if __name__ == "__main__":
    if os.environ.get("GITHUB_REPOSITORY") != REPO:
        raise SystemExit("Production promotions are restricted to the canonical repository")
    if "CI_BRANCH" in os.environ:
        retire(os.environ["CI_BRANCH"], os.environ["CI_HEAD"])
    else:
        propose(os.environ["VERSION"], os.environ["DIGEST"])
