"""Guard feedback entry points and the framework-free core."""

from pathlib import Path
import re
import sys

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


def depends_on_infrastructure(source):
    code = NON_CODE.sub(" ", source)
    return bool(FORBIDDEN_CORE_PATH.search(code)) or any(
        FORBIDDEN_GROUP_MEMBER.search(group) for group in USE_STATEMENT.findall(code)
    )


if sys.argv[1:] == ["--self-test"]:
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
    sys.exit(0)


ROOT = Path(__file__).resolve().parents[1]
src = ROOT / "src"
use_case = src / "feedback/application/submit_feedback.rs"
widget = (src / "http/handlers/widget.rs").read_text()
submit = widget.split("pub async fn submit(", 1)[1].split("\npub async fn preflight(", 1)[0]
violations = []

if not use_case.is_file():
    violations.append("feedback intake needs an application use case")
if not re.search(r"\bsubmit_feedback\s*\(", submit):
    violations.append("widget submit must call the application use case")
if re.search(r"\b(?:postgres_workspace|db)::|\bcreate!|active_project_webhook_id", submit):
    violations.append("widget submit must not implement persistence or webhook delivery")

handler = (src / "http/handlers/feedback.rs").read_text()
change = handler.split("pub(crate) async fn update_status(", 1)[1].split("\nasync fn annotation_store(", 1)[0]
if not (src / "feedback/application/change_status.rs").is_file() or not re.search(
    r"\bchange_status\s*\(", change
):
    violations.append("feedback status must delegate to the application use case")
if re.search(r"\bdb::|\bcreate!|\bupdate!|\.transaction|\.dispatch\s*\(", change):
    violations.append("feedback status controller must not implement persistence")

for controller, next_controller, use_case in (
    ("show", "link_duplicate", "load_feedback_detail"),
    ("link_duplicate", "unlink_duplicate", "group_duplicate"),
    ("unlink_duplicate", "store_note", "ungroup_duplicate"),
    ("store_note", "store_reply", "add_private_note"),
    ("store_reply", "update_issue_link", "schedule_reply"),
    ("update_issue_link", "update_status", "set_issue_link"),
):
    body = handler.split(f"pub(crate) async fn {controller}(", 1)[1].split(
        f"\npub(crate) async fn {next_controller}(", 1
    )[0]
    if not re.search(rf"\b{use_case}\s*\(", body):
        violations.append(f"{controller} must delegate to the application use case")
    if re.search(r"\bdb::|\bcreate!|\bupdate!|::(?:query|first_where)\s*\(|\.transaction|\.dispatch\s*\(", body):
        violations.append(f"{controller} must not implement persistence")

dashboard = (src / "http/handlers/dashboard.rs").read_text()
if not re.search(r"\bload_dashboard\s*\(", dashboard):
    violations.append("dashboard must delegate to the application use case")
if re.search(r"\b(?:db|dashboard_metrics)::|::query\s*\(|\.(?:transaction|paginate)\s*\(", dashboard):
    violations.append("dashboard controller must not implement database reads")

projects = (src / "http/handlers/projects.rs").read_text()
for endpoint, next_endpoint, port in (
    ("index", "store", "list"),
    ("show", "store_origin", "load_project_detail"),
):
    body = projects.split(f"pub(crate) async fn {endpoint}(", 1)[1].split(
        f"\npub(crate) async fn {next_endpoint}(", 1
    )[0]
    if not re.search(rf"\b{port}\s*\(", body):
        violations.append(f"project {endpoint} must delegate its reads")
    if re.search(r"::(?:query|first_where)\s*\(|\.transaction|\binbox_page\s*\(", body):
        violations.append(f"project {endpoint} must not implement database reads")

for endpoint, next_endpoint, use_case in (
    ("store", "update_appearance", "create_project"),
    ("update_appearance", "show", "save_widget_appearance"),
    ("store_origin", "destroy_origin", "allow_origin"),
    ("destroy_origin", "origin_write_id", "revoke_origin"),
):
    body = projects.split(f"pub(crate) async fn {endpoint}(", 1)[1]
    if next_endpoint == "origin_write_id":
        body = body.split("\nfn origin_write_id(", 1)[0]
    else:
        body = body.split(f"\npub(crate) async fn {next_endpoint}(", 1)[0]
    if not re.search(rf"\b{use_case}\s*\(", body):
        violations.append(f"project {endpoint} must delegate its writes")
    if re.search(r"::(?:query|first_where)\s*\(|\.transaction|\.delete\s*\(|\bcreate!|\bupdate!", body):
        violations.append(f"project {endpoint} must not implement database writes")

core_paths = (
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
for relative in core_paths:
    location = src / relative
    if not location.exists():
        violations.append(f"missing architecture boundary: {relative}")
        continue
    for path in sorted(location.rglob("*.rs")) if location.is_dir() else [location]:
        if depends_on_infrastructure(path.read_text()):
            violations.append(f"{path.relative_to(ROOT)} depends on infrastructure")

if violations:
    sys.exit("\n".join(violations))
print("Feedback architecture boundaries verified.")
