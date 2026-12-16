"""Guard feedback entry points and the framework-free core.

Run with no arguments to check this repository, with a directory to check another tree, or with
`--self-test` to prove the lexical check itself. Use `--strict` with a directory to require all
application handlers and core modules:

    python3 scripts/check-feedback-boundaries.py [root] [--strict]
    python3 scripts/check-feedback-boundaries.py --self-test
"""

from pathlib import Path
import re
import sys

# Convention: docs/architecture/hexagonal-feedback.md
CONVENTION = "Convention: docs/architecture/hexagonal-feedback.md"

# Strip comments and string literals before matching paths. Rust syntax is still
# checked by Cargo; this is a small lexical dependency check, not a Rust parser.
NON_CODE = re.compile(
    r'(?:br|r)(?P<hashes>#{0,255})".*?"(?P=hashes)'
    r'|"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/',
    re.DOTALL,
)
FORBIDDEN_CORE_PATH = re.compile(
    r"\b(?:laravel|sqlx|infrastructure|laravel_adapter)\s*::"
    r"|::\s*(?:infrastructure|laravel_adapter)\b"
    r"|\bcrate\s*::\s*models\b"
)
USE_STATEMENT = re.compile(r"\buse\s+([^;]*);")
FORBIDDEN_GROUP_MEMBER = re.compile(r"[{,]\s*(?:infrastructure|laravel_adapter)\b")

# The capability modules the framework-free core holds: folders and flat modules.
CORE_PATHS = (
    "feedback/domain",
    "feedback/application",
    "projects/application",
    "projects/domain",
    "beta_waitlist/application.rs",
    "webhooks/application.rs",
    "webhooks/domain.rs",
    "workspace_invitations/application.rs",
    "workspace_invitations/domain.rs",
    "workspace_provisioning/application.rs",
    "workspace_provisioning/domain.rs",
)

HANDLER_PATHS = (
    "http/handlers/widget.rs",
    "http/handlers/feedback.rs",
    "http/handlers/dashboard.rs",
    "http/handlers/projects.rs",
)


def depends_on_infrastructure(source):
    code = NON_CODE.sub(" ", source)
    return bool(FORBIDDEN_CORE_PATH.search(code)) or any(
        FORBIDDEN_GROUP_MEMBER.search(group) for group in USE_STATEMENT.findall(code)
    )


def self_test():
    fixtures = {
        "use std::sync::Arc;": False,
        "use super::domain::{InvitationToken, InviteAddress};": False,
        "use super::{domain, laravel_adapter as wire};": True,
        "use super :: laravel_adapter;": True,
        "use crate :: models::User;": True,
        '/// infrastructure and laravel_adapter, including laravel_adapter::Thing': False,
        '/* infrastructure::Thing */ fn f() {}': False,
        'let note = "laravel_adapter::Thing"; let infrastructure = 1;': False,
        'let note = r#"super::{domain, infrastructure}"#;': False,
        "use crate::feedback::{domain, infrastructure as persistence};": True,
    }
    for source, expected in fixtures.items():
        if depends_on_infrastructure(source) != expected:
            sys.exit(f"architecture checker fixture failed: {source}")
    print("Feedback architecture boundary fixtures verified.")


def function_body(text, opening, closing=None):
    """Slice one function body, from its signature up to the next marker."""
    body = text.split(opening, 1)[1]
    return body if closing is None else body.split(closing, 1)[0]


PERSISTENCE = re.compile(
    r"\bdb::|\bcreate!|\bupdate!|::(?:query|first_where)\s*\(|\.transaction|\.dispatch\s*\("
)
READ_QUERY = re.compile(r"::(?:query|first_where)\s*\(|\.transaction|\binbox_page\s*\(")
WRITE_QUERY = re.compile(
    r"::(?:query|first_where)\s*\(|\.transaction|\.delete\s*\(|\bcreate!|\bupdate!"
)


def widget_intake_violations(src):
    """Widget submit must hand the work to the application use case."""
    handler = src / "http/handlers/widget.rs"
    if not handler.is_file():
        return []

    violations = []
    submit = function_body(handler.read_text(), "pub async fn submit(", "\npub async fn preflight(")
    if not (src / "feedback/application/submit_feedback.rs").is_file():
        violations.append("feedback intake needs an application use case")
    if not re.search(r"\bsubmit_feedback\s*\(", submit):
        violations.append("widget submit must call the application use case")
    if re.search(r"\b(?:postgres_workspace|db)::|\bcreate!|active_project_webhook_id", submit):
        violations.append("widget submit must not implement persistence or webhook delivery")
    return violations


CONTROLLERS = (
    ("show", "link_duplicate", "load_feedback_detail"),
    ("link_duplicate", "unlink_duplicate", "group_duplicate"),
    ("unlink_duplicate", "store_note", "ungroup_duplicate"),
    ("store_note", "store_reply", "add_private_note"),
    ("store_reply", "update_issue_link", "schedule_reply"),
    ("update_issue_link", "update_status", "set_issue_link"),
)


def feedback_handler_violations(src):
    """Feedback controllers delegate to application use cases, never persist on their own."""
    handler = src / "http/handlers/feedback.rs"
    if not handler.is_file():
        return []

    violations = []
    text = handler.read_text()

    change = function_body(text, "pub(crate) async fn update_status(", "\nasync fn annotation_store(")
    if not (src / "feedback/application/change_status.rs").is_file() or not re.search(
        r"\bchange_status\s*\(", change
    ):
        violations.append("feedback status must delegate to the application use case")
    if PERSISTENCE.search(change):
        violations.append("feedback status controller must not implement persistence")

    for controller, next_controller, use_case in CONTROLLERS:
        body = function_body(
            text,
            f"pub(crate) async fn {controller}(",
            f"\npub(crate) async fn {next_controller}(",
        )
        if not re.search(rf"\b{use_case}\s*\(", body):
            violations.append(f"{controller} must delegate to the application use case")
        if PERSISTENCE.search(body):
            violations.append(f"{controller} must not implement persistence")

    return violations


def dashboard_violations(src):
    """The dashboard reads through its application use case."""
    handler = src / "http/handlers/dashboard.rs"
    if not handler.is_file():
        return []

    violations = []
    text = handler.read_text()
    if not re.search(r"\bload_dashboard\s*\(", text):
        violations.append("dashboard must delegate to the application use case")
    if re.search(r"\b(?:db|dashboard_metrics)::|::query\s*\(|\.(?:transaction|paginate)\s*\(", text):
        violations.append("dashboard controller must not implement database reads")
    return violations


PROJECT_READS = (
    ("index", "store", "list"),
    ("show", "store_origin", "load_project_detail"),
)

PROJECT_WRITES = (
    ("store", "update_appearance", "create_project"),
    ("update_appearance", "show", "save_widget_appearance"),
    ("store_origin", "destroy_origin", "allow_origin"),
    ("destroy_origin", "origin_write_id", "revoke_origin"),
)


def project_violations(src):
    """Project reads and writes go through the application ports."""
    handler = src / "http/handlers/projects.rs"
    if not handler.is_file():
        return []

    violations = []
    text = handler.read_text()

    for endpoint, next_endpoint, port in PROJECT_READS:
        body = function_body(
            text,
            f"pub(crate) async fn {endpoint}(",
            f"\npub(crate) async fn {next_endpoint}(",
        )
        if not re.search(rf"\b{port}\s*\(", body):
            violations.append(f"project {endpoint} must delegate its reads")
        if READ_QUERY.search(body):
            violations.append(f"project {endpoint} must not implement database reads")

    for endpoint, next_endpoint, use_case in PROJECT_WRITES:
        closing = "\nfn origin_write_id(" if next_endpoint == "origin_write_id" else None
        body = function_body(text, f"pub(crate) async fn {endpoint}(", closing)
        if closing is None:
            body = body.split(f"\npub(crate) async fn {next_endpoint}(", 1)[0]
        if not re.search(rf"\b{use_case}\s*\(", body):
            violations.append(f"project {endpoint} must delegate its writes")
        if WRITE_QUERY.search(body):
            violations.append(f"project {endpoint} must not implement database writes")

    return violations


def core_violations(root, src, require_every_module):
    """The framework-free core must not depend on infrastructure."""
    violations = []
    paths = set(CORE_PATHS)
    for name in ("domain.rs", "application.rs"):
        paths.update(path.relative_to(src).as_posix() for path in src.glob(f"*/{name}") if path.is_file())

    for relative in sorted(paths):
        location = src / relative
        if not location.exists():
            if require_every_module:
                violations.append(f"missing architecture boundary: {relative}")
            continue
        paths = sorted(location.rglob("*.rs")) if location.is_dir() else [location]
        for path in paths:
            if depends_on_infrastructure(path.read_text()):
                relative = path.relative_to(root).as_posix()
                violations.append(f"{relative} depends on infrastructure")
    return violations


def main():
    arguments = sys.argv[1:]
    if arguments == ["--self-test"]:
        self_test()
        return

    require_complete_tree = not arguments or "--strict" in arguments
    root_arguments = [argument for argument in arguments if argument != "--strict"]
    if len(root_arguments) > 1:
        sys.exit("usage: check-feedback-boundaries.py [root] [--strict]")
    root = Path(root_arguments[0]).resolve() if root_arguments else Path(__file__).resolve().parents[1]
    src = root / "src"
    missing_handlers = (
        [f"missing architecture boundary: {path}" for path in HANDLER_PATHS if not (src / path).is_file()]
        if require_complete_tree
        else []
    )
    violations = [
        *missing_handlers,
        *widget_intake_violations(src),
        *feedback_handler_violations(src),
        *dashboard_violations(src),
        *project_violations(src),
        *core_violations(root, src, require_every_module=require_complete_tree),
    ]

    if violations:
        sys.exit("\n".join(f"{violation}. {CONVENTION}" for violation in violations))
    print("Feedback architecture boundaries verified.")


if __name__ == "__main__":
    main()
