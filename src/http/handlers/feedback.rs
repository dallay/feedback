use laravel::auth::Authenticated;
use laravel::db::{self, FromRow, col};
use laravel::http::Redirect;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::time::Timestamp;
use serde::Serialize;

use super::workspace::{DuplicateFeedbackParams, FeedbackParams, PrivateWorkspace};
use crate::feedback::application::annotate_feedback::{add_private_note, set_issue_link};
use crate::feedback::application::change_status::change_status;
use crate::feedback::application::group_duplicates::{group_duplicate, ungroup_duplicate};
use crate::feedback::application::schedule_reply::schedule_reply;
use crate::feedback::domain::reply_request::{ReplyDraft, reply_subject};
use crate::feedback::domain::status::FeedbackStatus;
use crate::feedback::infrastructure::laravel_duplicate_store::LaravelDuplicateStore;
use crate::feedback::infrastructure::laravel_feedback_annotations::LaravelFeedbackAnnotations;
use crate::feedback::infrastructure::laravel_feedback_status::LaravelFeedbackStatus;
use crate::feedback::infrastructure::laravel_reply_scheduling::{LaravelReplyDispatcher, LaravelReplyScheduling};
use crate::models::{Feedback, FeedbackNote, FeedbackReply, FeedbackStatusEvent, User};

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
    workspace.share(&user, params.workspace.as_deref()).await?;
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
    let reply_subject = can_reply.then(|| reply_subject(&feedback.message));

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
    let store = LaravelDuplicateStore {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
    };
    group_duplicate(&store, params.feedback_id, form.related_feedback_id).await?;

    Ok(Redirect::back())
}

pub(crate) async fn unlink_duplicate(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<DuplicateFeedbackParams>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelDuplicateStore {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
    };
    ungroup_duplicate(&store, params.feedback_id, params.related_feedback_id).await?;

    Ok(Redirect::back())
}

pub(crate) async fn store_note(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Valid(form): Valid<StoreFeedbackNote>,
) -> laravel::Result<Redirect> {
    let store = annotation_store(user.id, &params).await?;
    add_private_note(&store, form.body).await?;

    Ok(Redirect::back())
}

pub(crate) async fn store_reply(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Valid(form): Valid<StoreFeedbackReply>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelReplyScheduling {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
        feedback_id: params.feedback_id,
    };
    schedule_reply(
        &store,
        &LaravelReplyDispatcher,
        ReplyDraft {
            body: form.body,
            idempotency_key: form.idempotency_key,
        },
    )
    .await?;

    Ok(Redirect::back())
}

pub(crate) async fn update_issue_link(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Valid(form): Valid<UpdateFeedbackIssueLink>,
) -> laravel::Result<Redirect> {
    let store = annotation_store(user.id, &params).await?;
    set_issue_link(&store, form.external_issue_url).await?;

    Ok(Redirect::back())
}

pub(crate) async fn update_status(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Valid(form): Valid<UpdateFeedbackStatus>,
) -> laravel::Result<Redirect> {
    let Some(status) = FeedbackStatus::parse(&form.status) else {
        laravel::validation::invalid!(status => "Choose new, in progress, or resolved.");
    };
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelFeedbackStatus {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
        feedback_id: params.feedback_id,
    };
    change_status(&store, status).await?;

    Ok(Redirect::back())
}

async fn annotation_store(user_id: u64, params: &FeedbackParams) -> laravel::Result<LaravelFeedbackAnnotations> {
    let workspace = PrivateWorkspace::for_request(user_id, params.workspace.as_deref()).await?;
    Ok(LaravelFeedbackAnnotations {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
        feedback_id: params.feedback_id,
    })
}

async fn feedback_in_project(project_id: u64, feedback_id: u64) -> laravel::Result<Feedback> {
    Feedback::first_where(Feedback::id.eq(feedback_id) & Feedback::project_id.eq(project_id))
        .await?
        .ok_or_else(|| laravel::abort(404))
}
