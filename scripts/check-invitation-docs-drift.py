"""Guard production invitation flag and personal-workspace documentation against drift.

Compares `WORKSPACE_INVITATIONS_ENABLED` in `deploy/production/docker-compose.yml`
against the documented production status across runbooks, architecture docs, and ADRs,
and blocks known stale contradiction phrases.

Usage:
    python3 scripts/check-invitation-docs-drift.py [root]
    python3 scripts/check-invitation-docs-drift.py --self-test
"""

from pathlib import Path
import re
import sys
import tempfile

COMPOSE_REL = Path("deploy/production/docker-compose.yml")
PROD_README_REL = Path("deploy/production/README.md")
LIFECYCLE_REL = Path("docs/workspace-lifecycle.md")
TENANCY_REL = Path("docs/workspace-tenancy.md")
PERSONAL_WS_REL = Path("docs/personal-workspace.md")
ADR_0002_REL = Path("docs/adr/0002-workspace-tenant-boundary.md")
ADR_README_REL = Path("docs/adr/README.md")
ROOT_README_REL = Path("README.md")

REQUIRED_SERVICES = ("web", "worker")


def _strip_yaml_comment(raw: str) -> str:
    """Strip an unquoted trailing YAML comment."""
    in_single = False
    in_double = False
    for idx, ch in enumerate(raw):
        if ch == "'" and not in_double:
            in_single = not in_single
        elif ch == '"' and not in_single:
            in_double = not in_double
        elif ch == "#" and not in_single and not in_double:
            if idx == 0 or raw[idx - 1].isspace():
                return raw[:idx].rstrip()
    return raw.rstrip()


def _parse_bool_literal(raw: str):
    """Parse a YAML boolean or quoted boolean string ('true'/'false')."""
    cleaned = _strip_yaml_comment(raw).strip()
    if len(cleaned) >= 2 and cleaned[0] == cleaned[-1] and cleaned[0] in ("'", '"'):
        cleaned = cleaned[1:-1].strip()
    lowered = cleaned.lower()
    if lowered == "true":
        return True
    if lowered == "false":
        return False
    return None


def parse_compose_invitation_flags(compose_text: str) -> dict[str, bool | None]:
    """Extract WORKSPACE_INVITATIONS_ENABLED for required services from Compose YAML.

    Uses only the Python standard library and supports mapping syntax, sequence
    (`- KEY=VALUE`) syntax, and YAML anchor merges (`&anchor` / `<<: *anchor`)
    for `environment:` blocks.
    """
    lines = compose_text.splitlines()
    anchors: dict[str, dict[str, str]] = {}
    service_envs: dict[str, dict[str, str]] = {}

    def read_env_block(start_idx: int, block_indent: int) -> tuple[dict[str, str], int]:
        env: dict[str, str] = {}
        idx = start_idx
        while idx < len(lines):
            raw_line = lines[idx]
            stripped = raw_line.strip()
            if not stripped or stripped.startswith("#"):
                idx += 1
                continue
            indent = len(raw_line) - len(raw_line.lstrip(" "))
            if indent <= block_indent:
                break
            content = _strip_yaml_comment(stripped)
            merge_match = re.match(r"^<<\s*:\s*\*([A-Za-z0-9_-]+)$", content)
            if merge_match:
                anchor_name = merge_match.group(1)
                for k, v in anchors.get(anchor_name, {}).items():
                    env.setdefault(k, v)
                idx += 1
                continue
            seq_match = re.match(r"^-\s*([A-Za-z_][A-Za-z0-9_]*)\s*=(.*)$", content)
            if seq_match:
                env[seq_match.group(1)] = seq_match.group(2).strip()
                idx += 1
                continue
            map_match = re.match(r"^([A-Za-z_][A-Za-z0-9_]*)\s*:\s*(.*)$", content)
            if map_match:
                env[map_match.group(1)] = map_match.group(2).strip()
            idx += 1
        return env, idx

    # First pass: collect anchored environment mappings (e.g. `environment: &application_env`).
    idx = 0
    while idx < len(lines):
        raw_line = lines[idx]
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#"):
            idx += 1
            continue
        indent = len(raw_line) - len(raw_line.lstrip(" "))
        anchor_match = re.match(r"^environment\s*:\s*&([A-Za-z0-9_-]+)\s*$", _strip_yaml_comment(stripped))
        if anchor_match:
            env, next_idx = read_env_block(idx + 1, indent)
            anchors[anchor_match.group(1)] = env
            idx = next_idx
            continue
        idx += 1

    # Second pass: read `services:` -> `<service>:` -> `environment:`.
    in_services = False
    services_indent = -1
    current_service = None
    service_indent = -1

    idx = 0
    while idx < len(lines):
        raw_line = lines[idx]
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#"):
            idx += 1
            continue
        indent = len(raw_line) - len(raw_line.lstrip(" "))
        content = _strip_yaml_comment(stripped)

        if not in_services:
            if re.match(r"^services\s*:\s*$", content):
                in_services = True
                services_indent = indent
            idx += 1
            continue

        if indent <= services_indent:
            break

        if current_service is None or indent == service_indent:
            svc_match = re.match(r"^([A-Za-z0-9_-]+)\s*:\s*$", content)
            if svc_match:
                current_service = svc_match.group(1)
                service_indent = indent
                service_envs.setdefault(current_service, {})
                idx += 1
                continue

        if current_service is not None and indent > service_indent:
            if re.match(r"^environment\s*:(?:\s*&[A-Za-z0-9_-]+)?\s*$", content):
                env, next_idx = read_env_block(idx + 1, indent)
                service_envs[current_service].update(env)
                idx = next_idx
                continue

        idx += 1

    result: dict[str, bool | None] = {}
    for svc in REQUIRED_SERVICES:
        raw_val = service_envs.get(svc, {}).get("WORKSPACE_INVITATIONS_ENABLED")
        result[svc] = _parse_bool_literal(raw_val) if raw_val is not None else None
    return result


# Stale contradiction phrases that must never reappear regardless of flag value.
ALWAYS_FORBIDDEN_PATTERNS: tuple[tuple[Path, str, str], ...] = (
    (
        PROD_README_REL,
        r"\bnot\s+(?:open\s+public\s+registration\s+or\s+)?provision\s+a\s+workspace\s+for\s+the\s+recipient\b",
        "claims invitation enrollment does not provision a workspace for the recipient",
    ),
    (
        LIFECYCLE_REL,
        r"\bautomatic\s+personal\s+workspace\s+provisioning\s+is\s+being\s+delivered\s+separately\b",
        "claims automatic personal workspace provisioning is separate future work",
    ),
    (
        TENANCY_REL,
        r"\bkeep\s+the\s+production\s+flag\s+false\b",
        "instructs operators to keep the production invitation flag false",
    ),
    (
        TENANCY_REL,
        r"\bkeep\s+it\s+off\s+on\s+both\s+web\s+and\s+worker\b",
        "instructs operators to keep the invitation flag off on web and worker",
    ),
    (
        ADR_0002_REL,
        r"\bo\s+las\s+invitaciones\s+est[eé]n\s+habilitad[oa]s\s+en\s+producci[oó]n\b",
        "warns not to interpret the ADR as confirmation that invitations are enabled in production",
    ),
    (
        ROOT_README_REL,
        r"\bdesign\s+proposal;\s*it\s+does\s+not\s+confirm\s+the\s+production\s+rollout\s+is\s+complete\b",
        "describes docs/workspace-tenancy.md as an unconfirmed design proposal",
    ),
)

# Patterns asserting production invitations are currently enabled.
PROD_ENABLED_DECLARATIONS: dict[Path, str] = {
    PROD_README_REL: r"Production\s+Compose\b.*?enables\s+`?WORKSPACE_INVITATIONS_ENABLED:\s*'true'`?\s+on\s+both\s+`?web`?\s+and\s+`?worker`?",
    TENANCY_REL: r"production\s+Compose\b.*?enables\s+`?WORKSPACE_INVITATIONS_ENABLED:\s*'true'`?\s+on\s+both\s+`?web`?\s+and\s+`?worker`?",
    ADR_0002_REL: r"invitaciones\s+est[aá]n\s+activas\s+en\s+producci[oó]n",
    ROOT_README_REL: r"workspace\s+tenancy\s+and\s+invitations\s+are\s+active\s+in\s+production",
}


def check_repo(root: Path) -> list[str]:
    """Return a list of documentation-drift violations for the repository at `root`."""
    violations: list[str] = []

    required_files = (
        COMPOSE_REL,
        PROD_README_REL,
        LIFECYCLE_REL,
        TENANCY_REL,
        PERSONAL_WS_REL,
        ADR_0002_REL,
        ADR_README_REL,
        ROOT_README_REL,
    )
    texts: dict[Path, str] = {}
    for rel in required_files:
        full = root / rel
        if not full.is_file():
            violations.append(f"{rel}: required file is missing")
        else:
            texts[rel] = full.read_text(encoding="utf-8")

    if violations:
        return violations

    flags = parse_compose_invitation_flags(texts[COMPOSE_REL])
    for svc in REQUIRED_SERVICES:
        if flags[svc] is None:
            violations.append(
                f"{COMPOSE_REL}: service `{svc}` must explicitly set WORKSPACE_INVITATIONS_ENABLED to 'true' or 'false'"
            )
    if flags["web"] is not None and flags["worker"] is not None and flags["web"] != flags["worker"]:
        violations.append(
            f"{COMPOSE_REL}: services `web` ({flags['web']}) and `worker` ({flags['worker']}) disagree on WORKSPACE_INVITATIONS_ENABLED"
        )

    # Check always-forbidden stale contradiction phrases.
    for rel, pattern, reason in ALWAYS_FORBIDDEN_PATTERNS:
        if re.search(pattern, texts[rel], re.IGNORECASE | re.DOTALL):
            violations.append(f"{rel}: stale contradiction detected ({reason})")

    # Canonical personal-workspace spec must be referenced from runbook, lifecycle, and tenancy docs.
    for rel in (PROD_README_REL, LIFECYCLE_REL, TENANCY_REL):
        if "personal-workspace.md" not in texts[rel]:
            violations.append(f"{rel}: must reference docs/personal-workspace.md as the canonical onboarding spec")

    if flags["web"] is True and flags["worker"] is True:
        for rel, pattern in PROD_ENABLED_DECLARATIONS.items():
            if not re.search(pattern, texts[rel], re.IGNORECASE | re.DOTALL):
                violations.append(
                    f"{rel}: does not document that WORKSPACE_INVITATIONS_ENABLED is active in production"
                )
        if not re.search(r"^\*\*Estado:\*\*\s*Accepted\b", texts[ADR_0002_REL], re.MULTILINE):
            violations.append(f"{ADR_0002_REL}: expected `**Estado:** Accepted` while tenancy and invitations are active in production")
        if not re.search(r"0002-workspace-tenant-boundary\.md.*\|\s*Accepted\s*\|", texts[ADR_README_REL]):
            violations.append(f"{ADR_README_REL}: expected ADR-0002 status `Accepted` while tenancy and invitations are active in production")

    elif flags["web"] is False and flags["worker"] is False:
        for rel, pattern in PROD_ENABLED_DECLARATIONS.items():
            if re.search(pattern, texts[rel], re.IGNORECASE | re.DOTALL):
                violations.append(
                    f"{rel}: claims WORKSPACE_INVITATIONS_ENABLED is active in production, but {COMPOSE_REL} sets it to 'false'"
                )

    return violations


def _write_tree(root: Path, files: dict[Path, str]) -> None:
    for rel, content in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")


def _base_synced_fixture(flag: str = "true") -> dict[Path, str]:
    enabled = flag == "true"
    if enabled:
        prod_readme = (
            "Production Compose (`deploy/production/docker-compose.yml`) enables\n"
            "`WORKSPACE_INVITATIONS_ENABLED: 'true'` on both `web` and `worker`.\n"
            "See [personal workspace onboarding](../../docs/personal-workspace.md).\n"
        )
        tenancy = (
            "### Current production status\n"
            "Production Compose (`deploy/production/docker-compose.yml`) enables\n"
            "`WORKSPACE_INVITATIONS_ENABLED: 'true'` on both `web` and `worker`.\n"
            "See [personal workspace onboarding](personal-workspace.md).\n"
        )
        adr_0002 = (
            "# ADR-0002\n"
            "**Estado:** Accepted\n"
            "La tenencia y las invitaciones están activas en producción.\n"
        )
        adr_readme = "| [ADR-0002](0002-workspace-tenant-boundary.md) | Resumen | Accepted |\n"
        root_readme = (
            "- [Workspace tenancy](docs/workspace-tenancy.md): workspace tenancy and invitations are active in production.\n"
        )
    else:
        prod_readme = (
            "Production Compose (`deploy/production/docker-compose.yml`) keeps\n"
            "`WORKSPACE_INVITATIONS_ENABLED: 'false'` on both `web` and `worker`.\n"
            "See [personal workspace onboarding](../../docs/personal-workspace.md).\n"
        )
        tenancy = (
            "### Current production status\n"
            "Production Compose (`deploy/production/docker-compose.yml`) keeps\n"
            "`WORKSPACE_INVITATIONS_ENABLED: 'false'` on both `web` and `worker`.\n"
            "See [personal workspace onboarding](personal-workspace.md).\n"
        )
        adr_0002 = (
            "# ADR-0002\n"
            "**Estado:** Accepted\n"
            "Las invitaciones están suspendidas temporalmente en producción.\n"
        )
        adr_readme = "| [ADR-0002](0002-workspace-tenant-boundary.md) | Resumen | Accepted |\n"
        root_readme = (
            "- [Workspace tenancy](docs/workspace-tenancy.md): tenant architecture; invitations are currently paused in production.\n"
        )

    compose = (
        "x-application: &application\n"
        "    environment: &application_env\n"
        "        APP_ENV: production\n"
        "services:\n"
        "    web:\n"
        "        <<: *application\n"
        "        environment:\n"
        "            <<: *application_env\n"
        f"            WORKSPACE_INVITATIONS_ENABLED: '{flag}'\n"
        "    worker:\n"
        "        <<: *application\n"
        "        environment:\n"
        "            <<: *application_env\n"
        f"            WORKSPACE_INVITATIONS_ENABLED: '{flag}'\n"
    )
    lifecycle = "See [personal workspace onboarding](personal-workspace.md).\n"
    personal = "# Personal workspace onboarding\n"
    return {
        COMPOSE_REL: compose,
        PROD_README_REL: prod_readme,
        LIFECYCLE_REL: lifecycle,
        TENANCY_REL: tenancy,
        PERSONAL_WS_REL: personal,
        ADR_0002_REL: adr_0002,
        ADR_README_REL: adr_readme,
        ROOT_README_REL: root_readme,
    }


def self_test() -> None:
    # 1. Parser handles anchor merges and sequence syntax.
    anchor_compose = (
        "x-application: &application\n"
        "    environment: &application_env\n"
        "        WORKSPACE_INVITATIONS_ENABLED: 'true' # enabled globally\n"
        "services:\n"
        "    web:\n"
        "        environment:\n"
        "            <<: *application_env\n"
        "    worker:\n"
        "        environment:\n"
        "            - WORKSPACE_INVITATIONS_ENABLED=true\n"
    )
    parsed = parse_compose_invitation_flags(anchor_compose)
    if parsed != {"web": True, "worker": True}:
        sys.exit(f"self-test failed: unexpected parsed flags {parsed}")

    # 2. Synchronized true and false fixtures pass.
    for flag in ("true", "false"):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            _write_tree(root, _base_synced_fixture(flag))
            violations = check_repo(root)
            if violations:
                sys.exit(f"self-test failed: synced {flag} fixture had violations: {violations}")

    # 3. Conflicting Compose flag (false) against enabled docs fails.
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        files = _base_synced_fixture("true")
        files[COMPOSE_REL] = files[COMPOSE_REL].replace("'true'", "'false'")
        _write_tree(root, files)
        violations = check_repo(root)
        if not violations:
            sys.exit("self-test failed: Compose flag flip to false did not trigger violations")

    # 4. Disagreement between web and worker fails.
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        files = _base_synced_fixture("true")
        files[COMPOSE_REL] = files[COMPOSE_REL].replace("'true'", "'false'", 1)
        _write_tree(root, files)
        violations = check_repo(root)
        if not any("disagree" in v for v in violations):
            sys.exit(f"self-test failed: web/worker mismatch not detected: {violations}")

    # 5. Each stale negation phrase fails.
    stale_cases = (
        (PROD_README_REL, "\nIt does not open public registration or provision a workspace for the recipient.\n"),
        (LIFECYCLE_REL, "\nAutomatic personal workspace provisioning is being delivered separately.\n"),
        (TENANCY_REL, "\nKeep the production flag false.\n"),
        (TENANCY_REL, "\nKeep it off on both web and worker during rollout.\n"),
        (ADR_0002_REL, "\nNo se debe interpretar como confirmación de que RLS o las invitaciones estén habilitados en producción.\n"),
        (ROOT_README_REL, "\ndesign proposal; it does not confirm the production rollout is complete.\n"),
    )
    for rel, stale_snippet in stale_cases:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = _base_synced_fixture("true")
            files[rel] = files[rel] + stale_snippet
            _write_tree(root, files)
            violations = check_repo(root)
            if not any(str(rel) in v for v in violations):
                sys.exit(f"self-test failed: stale phrase in {rel} was not detected")

    # 6. Stale Proposed status in ADR-0002 and ADR index fails.
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        files = _base_synced_fixture("true")
        files[ADR_0002_REL] = files[ADR_0002_REL].replace("Accepted", "Proposed")
        files[ADR_README_REL] = files[ADR_README_REL].replace("Accepted", "Proposed")
        _write_tree(root, files)
        violations = check_repo(root)
        if not (
            any(str(ADR_0002_REL) in v for v in violations)
            and any(str(ADR_README_REL) in v for v in violations)
        ):
            sys.exit(f"self-test failed: stale Proposed ADR status not detected: {violations}")

    print("Invitation and workspace documentation drift checker fixtures verified.")


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        self_test()
        return 0

    args = [arg for arg in argv if not arg.startswith("--")]
    root = Path(args[0]) if args else Path(__file__).resolve().parent.parent
    violations = check_repo(root)
    if violations:
        print("Invitation and workspace documentation drift check failed:", file=sys.stderr)
        for violation in violations:
            print(f"  - {violation}", file=sys.stderr)
        return 1

    print("Invitation and workspace documentation matches deploy/production/docker-compose.yml.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
