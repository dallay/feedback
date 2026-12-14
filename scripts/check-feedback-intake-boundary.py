"""Keep the HTTP intake handler out of the feedback write transaction."""

from pathlib import Path
import re
import sys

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

for folder in ("feedback/domain", "feedback/application"):
    for path in sorted((src / folder).rglob("*.rs")):
        if re.search(r"\blaravel::|\bsqlx::|\binfrastructure::|\bcrate::models\b", path.read_text()):
            violations.append(f"{path.relative_to(ROOT)} depends on infrastructure")

if violations:
    sys.exit("\n".join(violations))
print("Feedback intake boundary verified.")
