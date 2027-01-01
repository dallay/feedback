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
        if !crate::services::workspace_activity::is_active(id).await? || role(id, actor).await? != Some(Role::Owner) {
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
        let (result, deleted_workspace_with_attachments) = db::transaction(async move |tx| {
            let Some(workspace) = locked().filter(col("slug").eq(slug)).first::<LockedWorkspace>().await? else {
                return Ok((Err(Denial::NotFound), None));
            };
            let id = workspace.id;
            if workspace.archived_at.is_some() {
                return Ok((Err(Denial::NotFound), None));
            }
            let Some(actor_role) = role(id, user).await? else {
                return Ok((Err(Denial::NotFound), None));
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
                Err(denial) => return Ok((Err(denial), None)),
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
                        return Ok((Ok(Outcome::Left), None));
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
                    return Ok((Ok(Outcome::Left), None));
                }
                Change::Delete => {
                    let enqueued =
                        crate::feedback::infrastructure::laravel_feedback_attachments::enqueue_workspace_objects_in_tx(
                            tx, id,
                        )
                        .await?;
                    remove(id, user).await?;
                    erase(id).await?;
                    return Ok((Ok(Outcome::Left), (enqueued > 0).then_some(id)));
                }
            }
            Ok((Ok(Outcome::Updated), None))
        })
        .await?;

        if let Some(workspace_id) = deleted_workspace_with_attachments {
            crate::jobs::DrainAttachmentDeletions::for_workspace(workspace_id)
                .dispatch_recoverably()
                .await;
        }

        Ok(result)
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

fn parent_conflict(label: &str, workspace_id: u64) -> db::Condition {
    let child = col(label);
    col("projects.workspace_id").eq(workspace_id) & child.clone().is_not_null() & child.ne(workspace_id)
}

fn child_conflict(label: &str, workspace_id: u64) -> db::Condition {
    let parent = col("projects.workspace_id");
    col(label).eq(workspace_id) & (parent.clone().is_null() | parent.ne(workspace_id))
}

async fn has_conflicting_label(
    build_query: impl Fn() -> Builder,
    label: &str,
    workspace_id: u64,
) -> laravel::Result<bool> {
    if build_query()
        .filter(parent_conflict(label, workspace_id))
        .exists()
        .await?
    {
        return Ok(true);
    }
    build_query().filter(child_conflict(label, workspace_id)).exists().await
}

/// Historical NULL labels inherit the project. Non-NULL labels that disagree
/// with a cascade parent block deletion in either direction.
///
/// Each relation runs as two separate indexed branches rather than a single
/// cross-table `OR` predicate so SQLite and PostgreSQL can seek from
/// `projects.workspace_id` (parent-driven) and `child.workspace_id`
/// (child-driven) without scanning unrelated tenants.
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
        (
            "feedback_attachments",
            "feedback_attachments.project_id",
            "feedback_attachments.workspace_id",
        ),
    ] {
        if has_conflicting_label(
            || db::table(table).join("projects", col(project_fk).eq(col("projects.id"))),
            label,
            id,
        )
        .await?
        {
            return Ok(true);
        }
    }
    for (table, feedback_fk, label) in [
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
        (
            "feedback_attachments",
            "feedback_attachments.feedback_id",
            "feedback_attachments.workspace_id",
        ),
    ] {
        if has_conflicting_label(
            || {
                db::table(table)
                    .join("feedbacks", col(feedback_fk).eq(col("feedbacks.id")))
                    .join("projects", col("feedbacks.project_id").eq(col("projects.id")))
            },
            label,
            id,
        )
        .await?
        {
            return Ok(true);
        }
    }
    has_conflicting_label(
        || {
            db::table("webhook_deliveries")
                .join(
                    "project_webhooks",
                    col("webhook_deliveries.project_webhook_id").eq(col("project_webhooks.id")),
                )
                .join("projects", col("project_webhooks.project_id").eq(col("projects.id")))
        },
        "webhook_deliveries.workspace_id",
        id,
    )
    .await
}

async fn erase(id: u64) -> laravel::Result<()> {
    if memberships(id).exists().await? || conflicting_labels(id).await? {
        return Err(laravel::abort(409));
    }
    // Project FKs remove project-scoped feedback and its children. The workspace FKs
    // then remove invitations and any residual metadata. A conflicting FK rolls back
    // the whole purge rather than leaving a partially erased tenant.
    db::table("projects")
        .filter(col("workspace_id").eq(id))
        .delete()
        .await?;
    db::table("workspaces").filter(col("id").eq(id)).delete().await?;
    Ok(())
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
    let mut enqueued_total = 0u64;
    for id in expired {
        let (deleted, enqueued) = db::transaction(async move |tx| {
            let workspace = locked().filter(col("id").eq(id)).first::<LockedWorkspace>().await?;
            if !workspace.is_some_and(|workspace| workspace.archived_at.is_some_and(|at| at <= cutoff))
                || memberships(id).exists().await?
            {
                return Ok((false, 0u64));
            }
            let enqueued =
                crate::feedback::infrastructure::laravel_feedback_attachments::enqueue_workspace_objects_in_tx(tx, id)
                    .await?;
            erase(id).await?;
            Ok((true, enqueued))
        })
        .await?;
        if deleted {
            enqueued_total = enqueued_total.saturating_add(enqueued);
        }
        count += u64::from(deleted);
    }
    if enqueued_total > 0
        && let Err(error) =
            crate::feedback::infrastructure::laravel_feedback_attachments::drain_due_outbox_deletions().await
    {
        tracing::warn!(
            enqueued_total,
            error = %error,
            "failed to drain expired workspace attachment deletions; retained in attachment_deletions for retry"
        );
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

    async fn insert_workspace(slug: &str) -> laravel::Result<u64> {
        let id = db::table("workspaces")
            .insert_get_id(values! {name: slug, slug: slug}, "id")
            .await?;
        u64::try_from(id).map_err(|_| laravel::abort(500))
    }

    async fn insert_project(name: &str, workspace_id: Option<u64>) -> laravel::Result<i64> {
        db::table("projects")
            .insert_get_id(values! {name: name, workspace_id: workspace_id}, "id")
            .await
    }

    #[tokio::test]
    async fn conflicting_labels_detects_parent_driven_mismatch_branch_a() -> laravel::Result<()> {
        let app = crate::testing::create();
        app.scope(async || {
            let deleted = insert_workspace("branch-a-deleted").await?;
            let other = insert_workspace("branch-a-other").await?;
            let project = insert_project("Owned project", Some(deleted)).await?;

            // Direct project child labeled with another workspace blocks deletion.
            let feedback = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: project,
                        workspace_id: other,
                        message: "Mismatched feedback",
                        status: "new",
                    },
                    "id",
                )
                .await?;
            assert!(super::conflicting_labels(deleted).await?);

            // Fix feedback label, then introduce a feedback-child mismatch.
            db::table("feedbacks")
                .filter(col("id").eq(feedback))
                .update(values! {workspace_id: deleted})
                .await?;
            assert!(!super::conflicting_labels(deleted).await?);

            db::table("feedback_notes")
                .insert(values! {
                    feedback_id: feedback,
                    workspace_id: other,
                    body: "Mismatched note",
                })
                .await?;
            assert!(super::conflicting_labels(deleted).await?);
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn conflicting_labels_detects_child_driven_mismatch_branch_b_other_and_null_project() -> laravel::Result<()> {
        let app = crate::testing::create();
        app.scope(async || {
            let deleted = insert_workspace("branch-b-deleted").await?;
            let other = insert_workspace("branch-b-other").await?;
            let other_project = insert_project("Other workspace project", Some(other)).await?;
            let null_project = insert_project("Unassigned legacy project", None).await?;

            // Child labeled with deleted workspace under another workspace's project.
            let other_feedback = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: other_project,
                        workspace_id: deleted,
                        message: "Cross-tenant child",
                        status: "new",
                    },
                    "id",
                )
                .await?;
            assert!(super::conflicting_labels(deleted).await?);

            db::table("feedbacks")
                .filter(col("id").eq(other_feedback))
                .update(values! {workspace_id: other})
                .await?;
            assert!(!super::conflicting_labels(deleted).await?);

            // Child labeled with deleted workspace under a project with NULL workspace_id.
            let null_feedback = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: null_project,
                        workspace_id: deleted,
                        message: "Child under NULL project",
                        status: "new",
                    },
                    "id",
                )
                .await?;
            assert!(super::conflicting_labels(deleted).await?);

            // Feedback child labeled with deleted workspace under a NULL-workspace project.
            db::table("feedbacks")
                .filter(col("id").eq(null_feedback))
                .update(values! {workspace_id: Option::<u64>::None})
                .await?;
            assert!(!super::conflicting_labels(deleted).await?);

            db::table("feedback_replies")
                .insert(values! {
                    feedback_id: null_feedback,
                    workspace_id: deleted,
                    idempotency_key: "branch-b-null-project-reply",
                    to_email: "visitor@example.test",
                    subject: "Reply",
                    body: "Body",
                    status: "queued",
                    delivery_attempts: 0,
                })
                .await?;
            assert!(super::conflicting_labels(deleted).await?);
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn conflicting_labels_allows_null_and_matching_child_labels() -> laravel::Result<()> {
        let app = crate::testing::create();
        app.scope(async || {
            let deleted = insert_workspace("null-allowed-deleted").await?;
            let project = insert_project("Legacy child project", Some(deleted)).await?;

            db::table("project_origins")
                .insert(values! {
                    project_id: project,
                    workspace_id: Option::<u64>::None,
                    origin: "https://legacy-null.example.test",
                })
                .await?;
            let feedback = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: project,
                        workspace_id: Option::<u64>::None,
                        message: "Historical NULL workspace label",
                        status: "new",
                    },
                    "id",
                )
                .await?;
            db::table("feedback_notes")
                .insert(values! {
                    feedback_id: feedback,
                    workspace_id: Option::<u64>::None,
                    body: "Historical NULL note",
                })
                .await?;
            db::table("feedback_status_events")
                .insert(values! {
                    feedback_id: feedback,
                    workspace_id: deleted,
                    previous_status: "new",
                    new_status: "resolved",
                })
                .await?;
            db::table("feedback_replies")
                .insert(values! {
                    feedback_id: feedback,
                    workspace_id: Option::<u64>::None,
                    idempotency_key: "null-child-reply",
                    to_email: "visitor@example.test",
                    subject: "Reply",
                    body: "Body",
                    status: "queued",
                    delivery_attempts: 0,
                })
                .await?;

            assert!(!super::conflicting_labels(deleted).await?);
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn conflicting_labels_checks_webhook_deliveries_via_project_webhooks_in_both_directions()
    -> laravel::Result<()> {
        let app = crate::testing::create();
        app.scope(async || {
            let deleted = insert_workspace("wh-deleted").await?;
            let other = insert_workspace("wh-other").await?;
            let deleted_project = insert_project("Deleted project", Some(deleted)).await?;
            let other_project = insert_project("Other project", Some(other)).await?;

            let deleted_webhook = db::table("project_webhooks")
                .insert_get_id(
                    values! {
                        workspace_id: deleted,
                        project_id: deleted_project,
                        endpoint_url: "https://hooks.deleted.example.test",
                        secret_ciphertext: "enc",
                        active: true,
                    },
                    "id",
                )
                .await?;
            let other_webhook = db::table("project_webhooks")
                .insert_get_id(
                    values! {
                        workspace_id: other,
                        project_id: other_project,
                        endpoint_url: "https://hooks.other.example.test",
                        secret_ciphertext: "enc",
                        active: true,
                    },
                    "id",
                )
                .await?;
            let deleted_feedback = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: deleted_project,
                        workspace_id: deleted,
                        message: "Webhook test feedback",
                        status: "new",
                    },
                    "id",
                )
                .await?;
            let other_feedback = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: other_project,
                        workspace_id: other,
                        message: "Other webhook feedback",
                        status: "new",
                    },
                    "id",
                )
                .await?;

            // Branch A: delivery attached to deleted workspace's webhook but labeled with other workspace.
            let delivery_a = db::table("webhook_deliveries")
                .insert_get_id(
                    values! {
                        project_webhook_id: deleted_webhook,
                        workspace_id: other,
                        project_id: other_project,
                        feedback_id: other_feedback,
                        event_type: "feedback.submitted",
                        status: "new",
                        delivery_status: "queued",
                        attempts: 0,
                    },
                    "id",
                )
                .await?;
            assert!(super::conflicting_labels(deleted).await?);

            db::table("webhook_deliveries")
                .filter(col("id").eq(delivery_a))
                .delete()
                .await?;
            assert!(!super::conflicting_labels(deleted).await?);

            // Branch B: delivery labeled with deleted workspace but attached to other workspace's webhook.
            db::table("webhook_deliveries")
                .insert(values! {
                    project_webhook_id: other_webhook,
                    workspace_id: deleted,
                    project_id: deleted_project,
                    feedback_id: deleted_feedback,
                    event_type: "feedback.submitted",
                    status: "new",
                    delivery_status: "queued",
                    attempts: 0,
                })
                .await?;
            assert!(super::conflicting_labels(deleted).await?);
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn revoke_pending_only_fails_queued_replies_for_target_workspace() -> laravel::Result<()> {
        let app = crate::testing::create();
        app.scope(async || {
            let archived = insert_workspace("revoke-archived").await?;
            let active = insert_workspace("revoke-active").await?;
            let archived_project = insert_project("Archived project", Some(archived)).await?;
            let active_project = insert_project("Active project", Some(active)).await?;

            let archived_feedback = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: archived_project,
                        workspace_id: archived,
                        message: "Archived feedback",
                        status: "new",
                    },
                    "id",
                )
                .await?;
            let active_feedback = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: active_project,
                        workspace_id: active,
                        message: "Active feedback",
                        status: "new",
                    },
                    "id",
                )
                .await?;

            let archived_queued = db::table("feedback_replies")
                .insert_get_id(
                    values! {
                        feedback_id: archived_feedback,
                        workspace_id: archived,
                        idempotency_key: "revoke-archived-queued",
                        to_email: "a@example.test",
                        subject: "Subj",
                        body: "Body",
                        status: "queued",
                        delivery_attempts: 0,
                    },
                    "id",
                )
                .await?;
            let archived_sent = db::table("feedback_replies")
                .insert_get_id(
                    values! {
                        feedback_id: archived_feedback,
                        workspace_id: archived,
                        idempotency_key: "revoke-archived-sent",
                        to_email: "a@example.test",
                        subject: "Subj",
                        body: "Body",
                        status: "sent",
                        delivery_attempts: 1,
                    },
                    "id",
                )
                .await?;
            let active_queued = db::table("feedback_replies")
                .insert_get_id(
                    values! {
                        feedback_id: active_feedback,
                        workspace_id: active,
                        idempotency_key: "revoke-active-queued",
                        to_email: "b@example.test",
                        subject: "Subj",
                        body: "Body",
                        status: "queued",
                        delivery_attempts: 0,
                    },
                    "id",
                )
                .await?;

            super::revoke_pending(archived).await?;

            assert_eq!(
                db::table("feedback_replies")
                    .filter(col("id").eq(archived_queued))
                    .value::<String>("status")
                    .await?
                    .as_deref(),
                Some("failed")
            );
            assert_eq!(
                db::table("feedback_replies")
                    .filter(col("id").eq(archived_sent))
                    .value::<String>("status")
                    .await?
                    .as_deref(),
                Some("sent")
            );
            assert_eq!(
                db::table("feedback_replies")
                    .filter(col("id").eq(active_queued))
                    .value::<String>("status")
                    .await?
                    .as_deref(),
                Some("queued")
            );
            Ok(())
        })
        .await
    }
}
