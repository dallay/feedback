use laravel::auth::Authenticated;
use laravel::db::{self, FromRow, col, values};
use laravel::http::Redirect;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::time::Timestamp;
use serde::Serialize;
use url::Url;

use super::workspace::{DuplicateFeedbackParams, FeedbackParams, PrivateWorkspace};
use crate::jobs::{SendFeedbackReply, SendWebhookDelivery};
use crate::models::{Feedback, FeedbackNote, FeedbackReply, FeedbackStatusEvent, Project, User};
use crate::webhooks::laravel_adapter::active_project_webhook_id;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFeedbackStatus {
    #[validate(required)]
    pub status: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct LinkFeedbackDuplicate {
    #[validate(required)]
    pub related_feedback_id: u64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreFeedbackNote {
    #[validate(required, max_length(2000))]
    pub body: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFeedbackIssueLink {
    #[validate(max_length(512))]
    pub external_issue_url: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreFeedbackReply {
    #[validate(required, max_length(2000))]
    pub body: String,
    #[validate(required, max_length(128))]
    pub idempotency_key: String,
}

#[derive(FromRow, Serialize)]
struct RelatedFeedback {
    id: u64,
    message: String,
    status: String,
    created_at: Timestamp,
}

pub(crate) async fn show(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
) -> laravel::Result<Page> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    workspace.share(params.workspace.as_deref())?;
    let (project, feedback, canonical_feedback_id, related_feedback, notes, status_events, replies) = workspace
        .transaction(async || {
            let project = workspace.project(params.project_id).await?;
            let feedback = feedback_in_project(params.project_id, params.feedback_id).await?;
            let canonical_feedback_id = feedback.canonical_feedback_id.unwrap_or(feedback.id);
            let canonical_feedback = feedback_in_project(params.project_id, canonical_feedback_id).await?;
            if canonical_feedback.canonical_feedback_id.is_some() {
                return Err(laravel::abort(409));
            }
            let related_feedback = db::table("feedbacks")
                .select(["id", "message", "status", "created_at"])
                .filter(col("project_id").eq(params.project_id))
                .filter(col("canonical_feedback_id").eq(canonical_feedback_id))
                .order_by(col("created_at").asc())
                .order_by(col("id").asc())
                .get::<RelatedFeedback>()
                .await?;
            let notes = FeedbackNote::query()
                .filter(FeedbackNote::feedback_id.eq(feedback.id))
                .order_by(FeedbackNote::created_at.asc())
                .order_by(FeedbackNote::id.asc())
                .get()
                .await?;
            let status_events = FeedbackStatusEvent::query()
                .filter(FeedbackStatusEvent::feedback_id.eq(feedback.id))
                .order_by(FeedbackStatusEvent::created_at.asc())
                .order_by(FeedbackStatusEvent::id.asc())
                .get()
                .await?;
            let replies = FeedbackReply::query()
                .filter(FeedbackReply::feedback_id.eq(feedback.id))
                .order_by(FeedbackReply::created_at.desc())
                .order_by(FeedbackReply::id.desc())
                .get()
                .await?;
            Ok((
                project,
                feedback,
                canonical_feedback_id,
                related_feedback,
                notes,
                status_events,
                replies,
            ))
        })
        .await?;
    let duplicate_count = related_feedback.len() + 1;
    let reproduction_context = feedback.reproduction_context();
    let can_reply =
        feedback.reply_consent_at.is_some() && feedback.email.as_deref().is_some_and(|email| !email.trim().is_empty());
    let reply_subject = can_reply.then(|| feedback_reply_subject(&feedback.message));

    Ok(inertia::render(
        "Feedback/Show",
        props! {
            projectName => project.name,
            feedback,
            reproductionContext => reproduction_context,
            canonicalFeedbackId => canonical_feedback_id,
            duplicateCount => duplicate_count,
            relatedFeedback => related_feedback,
            notes,
            statusEvents => status_events,
            canReply => can_reply,
            replySubject => reply_subject,
            replies,
        },
    ))
}

pub(crate) async fn link_duplicate(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Valid(form): Valid<LinkFeedbackDuplicate>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;

    workspace
        .transaction_with_attempts(3, async || {
            let project = workspace.project(params.project_id).await?;
            let workspace_id = project.workspace_id.ok_or_else(|| laravel::abort(404))?;
            lock_project_for_duplicate_change(params.project_id, workspace_id).await?;
            let canonical = lock_feedback_in_project(params.project_id, params.feedback_id, workspace_id).await?;
            if canonical.id == form.related_feedback_id {
                return Err(laravel::abort(409));
            }
            let mut related =
                lock_feedback_in_project(params.project_id, form.related_feedback_id, workspace_id).await?;

            if canonical.canonical_feedback_id.is_some() || related.canonical_feedback_id.is_some() {
                return Err(laravel::abort(409));
            }

            let related_has_members = Feedback::query()
                .filter(
                    Feedback::project_id.eq(params.project_id) & Feedback::canonical_feedback_id.eq(Some(related.id)),
                )
                .count()
                .await?
                > 0;
            if related_has_members {
                return Err(laravel::abort(409));
            }

            update!(related {
                canonical_feedback_id: Some(canonical.id),
            })
            .await?;

            Ok(())
        })
        .await?;

    Ok(Redirect::back())
}

pub(crate) async fn unlink_duplicate(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<DuplicateFeedbackParams>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;

    workspace
        .transaction_with_attempts(3, async || {
            let project = workspace.project(params.project_id).await?;
            let workspace_id = project.workspace_id.ok_or_else(|| laravel::abort(404))?;
            lock_project_for_duplicate_change(params.project_id, workspace_id).await?;
            let canonical = lock_feedback_in_project(params.project_id, params.feedback_id, workspace_id).await?;
            let mut related =
                lock_feedback_in_project(params.project_id, params.related_feedback_id, workspace_id).await?;

            if canonical.canonical_feedback_id.is_some() || related.canonical_feedback_id != Some(canonical.id) {
                return Err(laravel::abort(409));
            }

            update!(related {
                canonical_feedback_id: None,
            })
            .await?;

            Ok(())
        })
        .await?;

    Ok(Redirect::back())
}

async fn lock_project_for_duplicate_change(project_id: u64, workspace_id: u64) -> laravel::Result<()> {
    Project::query()
        .filter(Project::id.eq(project_id) & Project::workspace_id.eq(Some(workspace_id)))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    Ok(())
}

async fn lock_feedback_in_project(project_id: u64, feedback_id: u64, workspace_id: u64) -> laravel::Result<Feedback> {
    Feedback::query()
        .filter(
            Feedback::project_id.eq(project_id)
                & Feedback::workspace_id.eq(Some(workspace_id))
                & Feedback::id.eq(feedback_id),
        )
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

pub(crate) async fn store_note(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Valid(form): Valid<StoreFeedbackNote>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    workspace
        .transaction(async || {
            let project = workspace.project(params.project_id).await?;
            let workspace_id = project.workspace_id.ok_or_else(|| laravel::abort(404))?;
            let feedback = feedback_in_project(project.id, params.feedback_id).await?;
            let body = form.body.trim();
            if body.is_empty() {
                laravel::validation::invalid!(body => "Enter a private note.");
            }

            create!(FeedbackNote {
                feedback_id: feedback.id,
                workspace_id: Some(workspace_id),
                body,
            })
            .await?;
            Ok(())
        })
        .await?;

    Ok(Redirect::back())
}

pub(crate) async fn store_reply(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Valid(form): Valid<StoreFeedbackReply>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let job = workspace
        .transaction(async || {
            let project = workspace.project(params.project_id).await?;
            let workspace_id = project.workspace_id.ok_or_else(|| laravel::abort(404))?;
            let feedback = feedback_in_project(project.id, params.feedback_id).await?;
            if feedback.reply_consent_at.is_none() {
                laravel::validation::invalid!(email => "This visitor did not opt in to an email reply.");
            }
            let Some(recipient) = feedback
                .email
                .as_deref()
                .map(str::trim)
                .filter(|email| !email.is_empty())
            else {
                laravel::validation::invalid!(email => "This visitor did not provide an email address.");
            };

            let body = form.body.trim();
            if body.is_empty() {
                laravel::validation::invalid!(body => "Enter a reply.");
            }

            let idempotency_key = form.idempotency_key.trim();
            if idempotency_key.is_empty() {
                laravel::validation::invalid!(idempotency_key => "Enter a valid request key.");
            }

            if let Some(reply) = FeedbackReply::query()
                .filter(FeedbackReply::feedback_id.eq(feedback.id))
                .filter(FeedbackReply::idempotency_key.eq(idempotency_key))
                .first()
                .await?
            {
                return Ok((reply.status == "queued").then_some(SendFeedbackReply {
                    feedback_reply_id: reply.id,
                    workspace_id: Some(workspace_id),
                }));
            }

            let reply = create!(FeedbackReply {
                feedback_id: feedback.id,
                workspace_id: Some(workspace_id),
                idempotency_key,
                to_email: recipient,
                subject: feedback_reply_subject(&feedback.message),
                body,
                status: "queued",
                delivery_attempts: 0,
            })
            .await?;

            Ok(Some(SendFeedbackReply {
                feedback_reply_id: reply.id,
                workspace_id: Some(workspace_id),
            }))
        })
        .await?;

    // A synchronous queue can run the worker immediately; never dispatch within the write transaction.
    if let Some(job) = job {
        job.dispatch().await?;
    }

    Ok(Redirect::back())
}

pub(crate) async fn update_issue_link(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Valid(form): Valid<UpdateFeedbackIssueLink>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    workspace
        .transaction(async || {
            let project = workspace.project(params.project_id).await?;
            let mut feedback = feedback_in_project(project.id, params.feedback_id).await?;

            if let Some(issue_url) = form.external_issue_url.as_deref()
                && !is_supported_issue_url(issue_url)
            {
                laravel::validation::invalid!(external_issue_url => "Enter a valid HTTPS GitHub or Linear issue URL.");
            }

            update!(feedback {
                external_issue_url: &form.external_issue_url
            })
            .await?;
            Ok(())
        })
        .await?;

    Ok(Redirect::back())
}

pub(crate) async fn update_status(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Valid(form): Valid<UpdateFeedbackStatus>,
) -> laravel::Result<Redirect> {
    if !matches!(form.status.as_str(), "new" | "in progress" | "resolved") {
        laravel::validation::invalid!(status => "Choose new, in progress, or resolved.");
    }

    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let delivery_job = workspace
        .transaction_with_attempts(3, async || {
            let project = workspace.project(params.project_id).await?;
            let workspace_id = project.workspace_id.ok_or_else(|| laravel::abort(404))?;
            let mut feedback = Feedback::query()
                .filter(Feedback::id.eq(params.feedback_id) & Feedback::project_id.eq(project.id))
                .lock_for_update()
                .first()
                .await?
                .ok_or_else(|| laravel::abort(404))?;

            if feedback.status != form.status {
                let previous_status = feedback.status.clone();
                update!(feedback { status: &form.status }).await?;
                create!(FeedbackStatusEvent {
                    feedback_id: feedback.id,
                    workspace_id: Some(workspace_id),
                    previous_status: &previous_status,
                    new_status: &form.status,
                })
                .await?;
                if let Some(project_webhook_id) = active_project_webhook_id(project.id, workspace_id).await? {
                    let now = laravel::now();
                    let delivery_id = db::table("webhook_deliveries")
                        .insert_get_id(
                            values! {
                                workspace_id: workspace_id,
                                project_webhook_id: project_webhook_id,
                                project_id: project.id,
                                feedback_id: feedback.id,
                                event_type: "feedback.status_changed",
                                category: feedback.category,
                                previous_status: Some(previous_status.as_str()),
                                status: form.status.as_str(),
                                delivery_status: "queued",
                                attempts: 0,
                                failure_detail: None::<String>,
                                delivery_started_at: None::<Timestamp>,
                                delivered_at: None::<Timestamp>,
                                created_at: now.clone(),
                                updated_at: now,
                            },
                            "id",
                        )
                        .await?;
                    let webhook_delivery_id = u64::try_from(delivery_id).map_err(|_| laravel::abort(500))?;
                    return Ok(Some(SendWebhookDelivery {
                        webhook_delivery_id,
                        workspace_id: Some(workspace_id),
                    }));
                }
            }

            Ok(None)
        })
        .await?;
    if let Some(job) = delivery_job {
        job.dispatch().await?;
    }

    Ok(Redirect::back())
}

async fn feedback_in_project(project_id: u64, feedback_id: u64) -> laravel::Result<Feedback> {
    Feedback::first_where(Feedback::id.eq(feedback_id) & Feedback::project_id.eq(project_id))
        .await?
        .ok_or_else(|| laravel::abort(404))
}

fn is_supported_issue_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };

    if url.scheme() != "https"
        || url.username() != ""
        || url.password().is_some()
        || url.port().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return false;
    }

    let Some(segments) = url.path_segments() else {
        return false;
    };
    let segments = segments.collect::<Vec<_>>();

    match (url.host_str(), segments.as_slice()) {
        (Some("github.com"), [owner, repository, "issues", number]) => {
            is_url_segment(owner) && is_url_segment(repository) && number.parse::<u64>().is_ok_and(|number| number > 0)
        }
        (Some("linear.app"), [workspace, "issue", identifier])
        | (Some("linear.app"), [workspace, "issue", identifier, _]) => {
            is_url_segment(workspace) && is_linear_issue_identifier(identifier)
        }
        _ => false,
    }
}

fn feedback_reply_subject(message: &str) -> String {
    let excerpt = message
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("Feedback")
        .trim()
        .chars()
        .take(80)
        .collect::<String>();

    format!("Re: {excerpt}")
}

fn is_url_segment(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
}

fn is_linear_issue_identifier(value: &str) -> bool {
    let Some((team, number)) = value.split_once('-') else {
        return false;
    };

    is_url_segment(team) && !number.is_empty() && number.parse::<u64>().is_ok_and(|number| number > 0)
}
