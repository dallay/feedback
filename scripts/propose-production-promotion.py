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
VERSION = r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)"
DIGEST = r"sha256:[0-9a-f]{64}"
PIN = re.compile(rf"^(  image: ghcr\.io/{REPO}:)({VERSION})@({DIGEST})$", re.MULTILINE)
COMMIT = """
mutation($input: CreateCommitOnBranchInput!) {
  createCommitOnBranch(input: $input) { commit { oid signature { isValid } } }
}
"""


def api(endpoint, payload=None):
    command = ["gh", "api", endpoint]
    if payload is not None:
        command += ["--method", "POST", "--input", "-"]
    result = subprocess.run(
        command, input=json.dumps(payload) if payload is not None else None,
        capture_output=True, text=True, check=False,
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
    version_tuple = lambda value: tuple(map(int, value.split(".")))
    if version_tuple(version) < version_tuple(pin[2]):
        return None
    if version == pin[2]:
        if digest != pin[3]:
            raise ValueError("Existing version has a different digest; investigate before proceeding")
        return None
    ref = f"{version}@{digest}"
    return content[:pin.start(2)] + ref + content[pin.end(3):], f"{pin[2]}@{pin[3]}", ref


def propose(version, digest):
    current = Path(COMPOSE).read_bytes().decode("utf-8")
    change = plan(current, version, digest)
    if change is None:
        print("No production upgrade needed.")
        return
    updated, previous, requested = change
    prefix = f"repos/{REPO}"
    if api(f"{prefix}/releases/latest")["tag_name"] != f"v{version}":
        print("Not the current stable release; no promotion proposed.")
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
    propose(os.environ["VERSION"], os.environ["DIGEST"])
