use laravel::db::{self, Builder, FromRow, col, values};

use super::application::{Command, LifecycleStore, Outcome};
use super::domain::{Change, Denial, MembershipState, RETENTION_SECONDS, Role, expires_at};

const PURGE_BATCH: u64 = 100;
const ARCHIVED_DETAIL: &str = "Workspace archived.";

pub(crate) struct LaravelLifecycle;

#[derive(FromRow)]
struct LockedWorkspace {
    id: u64,
    archived_at: Option<i64>,
    archived_by: Option<u64>,
}

#[derive(FromRow)]
pub(crate) struct Person {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) role: String,
}

#[derive(FromRow)]
pub(crate) struct ArchivedWorkspace {
    pub(crate) name: String,
    pub(crate) slug: String,
    archived_at: i64,
}

impl ArchivedWorkspace {
    pub(crate) const fn expires_at(&self) -> i64 {
        expires_at(self.archived_at)
    }
}

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

fn locked() -> Builder {
    db::table("workspaces")
        .select(["id", "archived_at", "archived_by"])
        .lock_for_update()
}

fn memberships(id: u64) -> Builder {
    db::table("workspace_memberships").filter(col("workspace_id").eq(id))
}

async fn role(id: u64, user: u64) -> laravel::Result<Option<Role>> {
    Ok(memberships(id)
        .filter(col("user_id").eq(user))
        .value::<String>("role")
        .await?
        .as_deref()
        .and_then(Role::from_storage))
}

pub(crate) async fn people(id: u64, actor: u64) -> laravel::Result<Vec<Person>> {
    db::transaction(async move |_| {
        if !crate::services::workspace_activity::lock_active(id).await? || role(id, actor).await? != Some(Role::Owner) {
            return Ok(Vec::new());
        }
        memberships(id)
            .join("users", col("users.id").eq(col("workspace_memberships.user_id")))
            .select([
                col("users.id").alias("id"),
                col("users.name").alias("name"),
                col("workspace_memberships.role").alias("role"),
            ])
            .order_by(col("users.name").asc())
            .order_by(col("users.id").asc())
            .get()
            .await
    })
    .await
}

impl LifecycleStore for LaravelLifecycle {
    type Error = laravel::Error;

    async fn execute(&self, user: u64, slug: &str, action: Command<'_>) -> laravel::Result<Result<Outcome, Denial>> {
        let result = db::transaction(async move |_| {
            let Some(workspace) = locked().filter(col("slug").eq(slug)).first::<LockedWorkspace>().await? else {
                return Ok(Err(Denial::NotFound));
            };
            let id = workspace.id;
            if workspace.archived_at.is_some() {
                return Ok(Err(Denial::NotFound));
            }
            let Some(actor_role) = role(id, user).await? else {
                return Ok(Err(Denial::NotFound));
            };
            let target_role = match action {
                Command::RemoveMember(target) | Command::TransferOwnership(target) => role(id, target).await?,
                _ => None,
            };
            let state = MembershipState {
                actor_id: user,
                actor_role,
                target_role,
                members: memberships(id).count().await?,
                owners: memberships(id).filter(col("role").eq("owner")).count().await?,
            };
            let change = match state.decide(action) {
                Ok(change) => change,
                Err(denial) => return Ok(Err(denial)),
            };
            let time = laravel::now().timestamp();
            match change {
                Change::Rename(name) => {
                    db::table("workspaces")
                        .filter(col("id").eq(id))
                        .update(values! {name: name, updated_at: time})
                        .await?;
                }
                Change::Remove(target) => {
                    remove(id, target).await?;
                    if target == user {
                        return Ok(Ok((Outcome::Left, Vec::new())));
                    }
                }
                Change::Transfer(target) => {
                    memberships(id)
                        .filter(col("user_id").eq(target))
                        .update(values! {role: "owner", updated_at: time})
                        .await?;
                    memberships(id)
                        .filter(col("user_id").eq(user))
                        .update(values! {role: "member", updated_at: time})
                        .await?;
                }
                Change::Archive => {
                    db::table("workspaces")
                        .filter(col("id").eq(id))
                        .update(values! {archived_at: now(), archived_by: user, updated_at: time})
                        .await?;
                    remove(id, user).await?;
                    revoke_pending(id).await?;
                    return Ok(Ok((Outcome::Left, Vec::new())));
                }
                Change::Delete => {
                    remove(id, user).await?;
                    let attachments = erase(id).await?;
                    return Ok(Ok((Outcome::Left, attachments)));
                }
            }
            Ok(Ok((Outcome::Updated, Vec::new())))
        })
        .await?;
        match result {
            Ok((outcome, attachments)) => {
                if !attachments.is_empty() {
                    crate::feedback::infrastructure::attachment_storage::delete_objects_best_effort(&attachments).await;
                }
                Ok(Ok(outcome))
            }
            Err(denial) => Ok(Err(denial)),
        }
    }
}

async fn remove(id: u64, user: u64) -> laravel::Result<()> {
    memberships(id).filter(col("user_id").eq(user)).delete().await?;
    Ok(())
}

async fn revoke_pending(id: u64) -> laravel::Result<()> {
    let time = laravel::now().timestamp();
    db::table("workspace_invitations")
        .filter(col("workspace_id").eq(id))
        .filter(col("accepted_at").is_null() & col("revoked_at").is_null())
        .update(values! {revoked_at: time, updated_at: time})
        .await?;
    db::table("webhook_deliveries")
        .filter(col("workspace_id").eq(id) & col("delivery_status").eq("queued"))
        .update(values! {delivery_status: "failed", failure_detail: ARCHIVED_DETAIL, delivery_started_at: Option::<laravel::time::Timestamp>::None, updated_at: time})
        .await?;
    db::table("feedback_replies")
        .filter(col("workspace_id").eq(id) & col("status").eq("queued"))
        .update(values! {status: "failed", failure_detail: ARCHIVED_DETAIL, delivery_started_at: Option::<laravel::time::Timestamp>::None, updated_at: time})
        .await?;
    Ok(())
}

pub(crate) async fn archived_for(user: u64) -> laravel::Result<Vec<ArchivedWorkspace>> {
    db::table("workspaces")
        .select(["name", "slug", "archived_at"])
        .filter(col("archived_by").eq(user) & col("archived_at").gt(now().saturating_sub(RETENTION_SECONDS)))
        .order_by(col("archived_at").desc())
        .get()
        .await
}

pub(crate) async fn restore(user: u64, slug: &str) -> laravel::Result<bool> {
    db::transaction(async move |_| {
        let Some(workspace) = locked().filter(col("slug").eq(slug)).first::<LockedWorkspace>().await? else {
            return Ok(false);
        };
        if !workspace.archived_at.is_some_and(|at| expires_at(at) > now())
            || workspace.archived_by != Some(user)
            || memberships(workspace.id).exists().await?
        {
            return Ok(false);
        }
        let time = laravel::now().timestamp();
        db::table("workspaces")
            .filter(col("id").eq(workspace.id))
            .update(values! {archived_at: Option::<i64>::None, archived_by: Option::<u64>::None, updated_at: time})
            .await?;
        db::table("workspace_memberships")
            .insert(
                values! {workspace_id: workspace.id, user_id: user, role: "owner", created_at: time, updated_at: time},
            )
            .await?;
        Ok(true)
    })
    .await
}

fn conflicts_with_project(label: &str, workspace_id: u64) -> db::Condition {
    let parent = col("projects.workspace_id");
    let child = col(label);
    child.clone().is_not_null()
        & (parent.clone().eq(workspace_id) | child.clone().eq(workspace_id))
        & (parent.clone().is_null() | child.ne(parent))
}

/// Historical NULL labels inherit the project. Non-NULL labels that disagree
/// with a cascade parent block deletion in either direction.
async fn conflicting_labels(id: u64) -> laravel::Result<bool> {
    for (table, project_fk, label) in [
        (
            "project_origins",
            "project_origins.project_id",
            "project_origins.workspace_id",
        ),
        ("feedbacks", "feedbacks.project_id", "feedbacks.workspace_id"),
        (
            "project_webhooks",
            "project_webhooks.project_id",
            "project_webhooks.workspace_id",
        ),
        (
            "webhook_deliveries",
            "webhook_deliveries.project_id",
            "webhook_deliveries.workspace_id",
        ),
    ] {
        if db::table(table)
            .join("projects", col(project_fk).eq(col("projects.id")))
            .filter(conflicts_with_project(label, id))
            .exists()
            .await?
        {
            return Ok(true);
        }
    }
    for (table, feedback_fk, label) in [
        (
            "feedback_attachments",
            "feedback_attachments.feedback_id",
            "feedback_attachments.workspace_id",
        ),
        (
            "feedback_notes",
            "feedback_notes.feedback_id",
            "feedback_notes.workspace_id",
        ),
        (
            "feedback_status_events",
            "feedback_status_events.feedback_id",
            "feedback_status_events.workspace_id",
        ),
        (
            "feedback_replies",
            "feedback_replies.feedback_id",
            "feedback_replies.workspace_id",
        ),
        (
            "webhook_deliveries",
            "webhook_deliveries.feedback_id",
            "webhook_deliveries.workspace_id",
        ),
    ] {
        if db::table(table)
            .join("feedbacks", col(feedback_fk).eq(col("feedbacks.id")))
            .join("projects", col("feedbacks.project_id").eq(col("projects.id")))
            .filter(conflicts_with_project(label, id))
            .exists()
            .await?
        {
            return Ok(true);
        }
    }
    db::table("webhook_deliveries")
        .join(
            "project_webhooks",
            col("webhook_deliveries.project_webhook_id").eq(col("project_webhooks.id")),
        )
        .join("projects", col("project_webhooks.project_id").eq(col("projects.id")))
        .filter(conflicts_with_project("webhook_deliveries.workspace_id", id))
        .exists()
        .await
}

#[derive(FromRow)]
struct WorkspaceAttachmentRow {
    disk: String,
    storage_key: String,
}

async fn workspace_attachments(id: u64) -> laravel::Result<Vec<(String, String)>> {
    let rows = db::table("feedback_attachments")
        .join(
            "feedbacks",
            col("feedback_attachments.feedback_id").eq(col("feedbacks.id")),
        )
        .join("projects", col("feedbacks.project_id").eq(col("projects.id")))
        .select([
            col("feedback_attachments.disk").alias("disk"),
            col("feedback_attachments.storage_key").alias("storage_key"),
        ])
        .filter(col("projects.workspace_id").eq(id))
        .get::<WorkspaceAttachmentRow>()
        .await?;
    Ok(rows.into_iter().map(|row| (row.disk, row.storage_key)).collect())
}

async fn erase(id: u64) -> laravel::Result<Vec<(String, String)>> {
    if memberships(id).exists().await? || conflicting_labels(id).await? {
        return Err(laravel::abort(409));
    }
    let attachments = workspace_attachments(id).await?;
    // Project FKs remove project-scoped feedback and its children. The workspace FKs
    // then remove invitations and any residual metadata. A conflicting FK rolls back
    // the whole purge rather than leaving a partially erased tenant.
    db::table("projects")
        .filter(col("workspace_id").eq(id))
        .delete()
        .await?;
    db::table("workspaces").filter(col("id").eq(id)).delete().await?;
    Ok(attachments)
}

pub(crate) async fn purge_expired() -> laravel::Result<u64> {
    let cutoff = now().saturating_sub(RETENTION_SECONDS);
    let expired = db::table("workspaces")
        .select(["id"])
        .filter(col("archived_at").le(cutoff))
        .order_by(col("archived_at").asc())
        .order_by(col("id").asc())
        .limit(PURGE_BATCH)
        .pluck::<u64>("id")
        .await?;
    let mut count = 0;
    for id in expired {
        let deleted = db::transaction(async move |_| {
            let workspace = locked().filter(col("id").eq(id)).first::<LockedWorkspace>().await?;
            if !workspace.is_some_and(|workspace| workspace.archived_at.is_some_and(|at| at <= cutoff))
                || memberships(id).exists().await?
            {
                return Ok(None);
            }
            let attachments = erase(id).await?;
            Ok(Some(attachments))
        })
        .await?;
        if let Some(attachments) = deleted {
            if !attachments.is_empty() {
                crate::feedback::infrastructure::attachment_storage::delete_objects_best_effort(&attachments).await;
            }
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use laravel::db::{self, col, values};
    use laravel::time::ToSpan;

    #[tokio::test]
    async fn sweep_keeps_recent_archives_and_removes_expired_empty_workspaces() -> laravel::Result<()> {
        let app = crate::testing::create();
        app.freeze_time();
        app.scope(async || {
            let at = super::now();
            let recent = db::table("workspaces")
                .insert_get_id(values! {name: "Recent", slug: "recent-archive", archived_at: at}, "id")
                .await?;
            let old = db::table("workspaces")
                .insert_get_id(
                    values! {name: "Old", slug: "old-archive", archived_at: at - super::RETENTION_SECONDS},
                    "id",
                )
                .await?;
            let project = db::table("projects")
                .insert_get_id(values! {name: "Expired archive project", workspace_id: old}, "id")
                .await?;
            assert_eq!(super::purge_expired().await?, 1);
            assert!(!db::table("workspaces").filter(col("id").eq(old)).exists().await?);
            assert!(!db::table("projects").filter(col("id").eq(project)).exists().await?);
            assert!(db::table("workspaces").filter(col("id").eq(recent)).exists().await?);
            app.travel(30.days());
            assert_eq!(super::purge_expired().await?, 1);
            assert_eq!(super::purge_expired().await?, 0);
            Ok(())
        })
        .await
    }
}
