"""Guard production invitation flag and personal-workspace documentation against drift.

Compares `WORKSPACE_INVITATIONS_ENABLED` in `deploy/production/docker-compose.yml`
against the documented production status across runbooks, architecture docs, and ADRs,
and blocks known stale contradiction phrases.

Usage:
    python3 scripts/check-invitation-docs-drift.py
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
REQUIRED_FILES = (
    COMPOSE_REL,
    PROD_README_REL,
    LIFECYCLE_REL,
    TENANCY_REL,
    PERSONAL_WS_REL,
    ADR_0002_REL,
    ADR_README_REL,
    ROOT_README_REL,
)

_IDENT_RE = re.compile(r"[A-Za-z_]\w*", re.ASCII)
_ANCHOR_MERGE_RE = re.compile(r"^<<\s*:\s*\*([\w-]+)$", re.ASCII)
_ENV_ANCHOR_DEF_RE = re.compile(r"^environment\s*:\s*&([\w-]+)$", re.ASCII)
_SERVICES_HEADER_RE = re.compile(r"^services\s*:$")
_SERVICE_HEADER_RE = re.compile(r"^([\w-]+)\s*:$", re.ASCII)
_SERVICE_ENV_HEADER_RE = re.compile(r"^environment\s*:(?:\s*&[\w-]+)?$", re.ASCII)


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


def _line_indent(raw_line: str) -> int:
    return len(raw_line) - len(raw_line.lstrip(" "))


def _is_ignorable_yaml_line(stripped: str) -> bool:
    return not stripped or stripped.startswith("#")


def _parse_env_entry(
    content: str,
    anchors: dict[str, dict[str, str]],
    env: dict[str, str],
) -> None:
    """Parse one line inside a Compose `environment:` block into `env`."""
    merge_match = _ANCHOR_MERGE_RE.match(content)
    if merge_match:
        for k, v in anchors.get(merge_match.group(1), {}).items():
            env.setdefault(k, v)
        return

    if content.startswith("-"):
        key, sep, value = content[1:].lstrip().partition("=")
    else:
        key, sep, value = content.partition(":")

    key = key.strip()
    if sep and _IDENT_RE.fullmatch(key):
        env[key] = value.strip()


def _read_env_block(
    lines: list[str],
    start_idx: int,
    block_indent: int,
    anchors: dict[str, dict[str, str]],
) -> tuple[dict[str, str], int]:
    """Read an indented `environment:` block starting at `start_idx`."""
    env: dict[str, str] = {}
    idx = start_idx
    while idx < len(lines):
        raw_line = lines[idx]
        stripped = raw_line.strip()
        if _is_ignorable_yaml_line(stripped):
            idx += 1
            continue
        if _line_indent(raw_line) <= block_indent:
            break
        _parse_env_entry(_strip_yaml_comment(stripped), anchors, env)
        idx += 1
    return env, idx


def _collect_env_anchors(lines: list[str]) -> dict[str, dict[str, str]]:
    """Collect anchored environment mappings (e.g. `environment: &application_env`)."""
    anchors: dict[str, dict[str, str]] = {}
    idx = 0
    while idx < len(lines):
        raw_line = lines[idx]
        stripped = raw_line.strip()
        if not _is_ignorable_yaml_line(stripped):
            anchor_match = _ENV_ANCHOR_DEF_RE.match(_strip_yaml_comment(stripped))
            if anchor_match:
                env, idx = _read_env_block(lines, idx + 1, _line_indent(raw_line), anchors)
                anchors[anchor_match.group(1)] = env
                continue
        idx += 1
    return anchors


def _find_services_block(lines: list[str]) -> tuple[int, int] | None:
    """Return `(next_line_idx, services_indent)` for the `services:` header."""
    for idx, raw_line in enumerate(lines):
        stripped = raw_line.strip()
        if not _is_ignorable_yaml_line(stripped) and _SERVICES_HEADER_RE.match(_strip_yaml_comment(stripped)):
            return idx + 1, _line_indent(raw_line)
    return None


def _maybe_read_service_env(
    lines: list[str],
    idx: int,
    indent: int,
    content: str,
    anchors: dict[str, dict[str, str]],
) -> tuple[dict[str, str], int]:
    """Read a service's `environment:` block when `content` opens one."""
    if _SERVICE_ENV_HEADER_RE.match(content):
        return _read_env_block(lines, idx + 1, indent, anchors)
    return {}, idx + 1


def _collect_service_envs(
    lines: list[str],
    anchors: dict[str, dict[str, str]],
) -> dict[str, dict[str, str]]:
    """Extract `environment:` mappings per service under `services:`."""
    service_envs: dict[str, dict[str, str]] = {}
    services_block = _find_services_block(lines)
    if services_block is None:
        return service_envs

    idx, services_indent = services_block
    current_service: str | None = None
    service_indent = -1

    while idx < len(lines):
        raw_line = lines[idx]
        stripped = raw_line.strip()
        if _is_ignorable_yaml_line(stripped):
            idx += 1
            continue
        indent = _line_indent(raw_line)
        if indent <= services_indent:
            break
        content = _strip_yaml_comment(stripped)

        if current_service is not None and indent > service_indent:
            env, idx = _maybe_read_service_env(lines, idx, indent, content, anchors)
            service_envs[current_service].update(env)
            continue

        svc_match = _SERVICE_HEADER_RE.match(content)
        if svc_match:
            current_service = svc_match.group(1)
            service_indent = indent
            service_envs.setdefault(current_service, {})
        idx += 1

    return service_envs


def parse_compose_invitation_flags(compose_text: str) -> dict[str, bool | None]:
    """Extract WORKSPACE_INVITATIONS_ENABLED for required services from Compose YAML.

    Uses only the Python standard library and supports mapping syntax, sequence
    (`- KEY=VALUE`) syntax, and YAML anchor merges (`&anchor` / `<<: *anchor`)
    for `environment:` blocks.
    """
    lines = compose_text.splitlines()
    anchors = _collect_env_anchors(lines)
    service_envs = _collect_service_envs(lines, anchors)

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


def _load_required_files(root: Path) -> tuple[dict[Path, str], list[str]]:
    texts: dict[Path, str] = {}
    missing: list[str] = []
    for rel in REQUIRED_FILES:
        full = root / rel
        if not full.is_file():
            missing.append(f"{rel}: required file is missing")
        else:
            texts[rel] = full.read_text(encoding="utf-8")
    return texts, missing


def _check_compose_flags(flags: dict[str, bool | None]) -> list[str]:
    violations: list[str] = []
    for svc in REQUIRED_SERVICES:
        if flags[svc] is None:
            violations.append(
                f"{COMPOSE_REL}: service `{svc}` must explicitly set WORKSPACE_INVITATIONS_ENABLED to 'true' or 'false'"
            )
    if flags["web"] is not None and flags["worker"] is not None and flags["web"] != flags["worker"]:
        violations.append(
            f"{COMPOSE_REL}: services `web` ({flags['web']}) and `worker` ({flags['worker']}) disagree on WORKSPACE_INVITATIONS_ENABLED"
        )
    return violations


def _check_stale_and_references(texts: dict[Path, str]) -> list[str]:
    violations: list[str] = []
    for rel, pattern, reason in ALWAYS_FORBIDDEN_PATTERNS:
        if re.search(pattern, texts[rel], re.IGNORECASE | re.DOTALL):
            violations.append(f"{rel}: stale contradiction detected ({reason})")

    for rel in (PROD_README_REL, LIFECYCLE_REL, TENANCY_REL):
        if "personal-workspace.md" not in texts[rel]:
            violations.append(f"{rel}: must reference docs/personal-workspace.md as the canonical onboarding spec")
    return violations


def _check_enabled_docs(texts: dict[Path, str]) -> list[str]:
    violations: list[str] = []
    for rel, pattern in PROD_ENABLED_DECLARATIONS.items():
        if not re.search(pattern, texts[rel], re.IGNORECASE | re.DOTALL):
            violations.append(
                f"{rel}: does not document that WORKSPACE_INVITATIONS_ENABLED is active in production"
            )
    if not re.search(r"^\*\*Estado:\*\*\s*Accepted\b", texts[ADR_0002_REL], re.MULTILINE):
        violations.append(
            f"{ADR_0002_REL}: expected `**Estado:** Accepted` while tenancy and invitations are active in production"
        )
    if not re.search(r"0002-workspace-tenant-boundary\.md.*\|\s*Accepted\s*\|", texts[ADR_README_REL]):
        violations.append(
            f"{ADR_README_REL}: expected ADR-0002 status `Accepted` while tenancy and invitations are active in production"
        )
    return violations


def _check_disabled_docs(texts: dict[Path, str]) -> list[str]:
    violations: list[str] = []
    for rel, pattern in PROD_ENABLED_DECLARATIONS.items():
        if re.search(pattern, texts[rel], re.IGNORECASE | re.DOTALL):
            violations.append(
                f"{rel}: claims WORKSPACE_INVITATIONS_ENABLED is active in production, but {COMPOSE_REL} sets it to 'false'"
            )
    return violations


def check_repo(root: Path) -> list[str]:
    """Return a list of documentation-drift violations for the repository at `root`."""
    texts, missing = _load_required_files(root)
    if missing:
        return missing

    flags = parse_compose_invitation_flags(texts[COMPOSE_REL])
    violations = [
        *_check_compose_flags(flags),
        *_check_stale_and_references(texts),
    ]

    if flags["web"] is True and flags["worker"] is True:
        violations.extend(_check_enabled_docs(texts))
    elif flags["web"] is False and flags["worker"] is False:
        violations.extend(_check_disabled_docs(texts))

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
    if argv == ["--self-test"]:
        self_test()
        return 0
    if argv:
        print("usage: check-invitation-docs-drift.py [--self-test]", file=sys.stderr)
        return 2

    root = Path(__file__).resolve().parent.parent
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
