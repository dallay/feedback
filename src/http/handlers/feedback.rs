use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, Json, Query, Redirect, Response};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Params;

use super::workspace::{DuplicateFeedbackParams, FeedbackParams, PrivateWorkspace};
use crate::feedback::application::annotate_feedback::{add_private_note, set_issue_link};
use crate::feedback::application::change_status::change_status;
use crate::feedback::application::feedback_attachment::{delete_feedback_attachment, load_feedback_attachment};
use crate::feedback::application::feedback_detail::load_feedback_detail;
use crate::feedback::application::group_duplicates::{find_duplicate_candidates, group_duplicate, ungroup_duplicate};
use crate::feedback::application::schedule_reply::schedule_reply;
use crate::feedback::domain::reply_request::ReplyDraft;
use crate::feedback::domain::status::FeedbackStatus;
use crate::feedback::infrastructure::laravel_duplicate_store::{DuplicateCandidate, LaravelDuplicateStore};
use crate::feedback::infrastructure::laravel_feedback_annotations::LaravelFeedbackAnnotations;
use crate::feedback::infrastructure::laravel_feedback_attachment::LaravelFeedbackAttachment;
use crate::feedback::infrastructure::laravel_feedback_detail::LaravelFeedbackDetail;
use crate::feedback::infrastructure::laravel_feedback_status::LaravelFeedbackStatus;
use crate::feedback::infrastructure::laravel_reply_scheduling::{LaravelReplyDispatcher, LaravelReplyScheduling};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFeedbackStatus {
    #[validate(required)]
    pub status: String,
}

#[laravel::query]
pub struct DuplicateCandidateSearch {
    q: Option<String>,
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

pub(crate) async fn show(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
) -> laravel::Result<Page> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    workspace.share(&user, params.workspace.as_deref()).await?;
    let reader = LaravelFeedbackDetail {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
    };
    let detail = load_feedback_detail(&reader, params.feedback_id).await?;
    let snapshot = detail.snapshot;

    Ok(inertia::render(
        "Feedback/Show",
        props! {
            projectName => snapshot.project_name,
            feedback => snapshot.feedback,
            attachment => snapshot.attachment,
            reproductionContext => snapshot.reproduction_context,
            canonicalFeedbackId => snapshot.canonical_feedback_id,
            duplicateCount => detail.duplicate_count,
            relatedFeedback => snapshot.related_feedback,
            notes => snapshot.notes,
            statusEvents => snapshot.status_events,
            canReply => detail.reply_subject.is_some(),
            replySubject => detail.reply_subject,
            replies => snapshot.replies,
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

pub(crate) async fn show_attachment(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
) -> laravel::Result<Response> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let reader = LaravelFeedbackAttachment {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
    };
    let attachment = load_feedback_attachment(&reader, params.feedback_id).await?;

    Ok(attachment
        .bytes
        .into_response()
        .with_header("content-type", attachment.content_type.as_str())
        .with_header("cache-control", "private, no-store")
        .with_header("x-content-type-options", "nosniff")
        .with_header("content-disposition", "inline"))
}

pub(crate) async fn destroy_attachment(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let deleter = LaravelFeedbackAttachment {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
    };
    delete_feedback_attachment(&deleter, params.feedback_id).await?;

    Ok(Redirect::back())
}

pub(crate) async fn search_duplicate_candidates(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
    Query(query): Query<DuplicateCandidateSearch>,
) -> laravel::Result<Json<Vec<DuplicateCandidate>>> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelDuplicateStore {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
    };
    let candidates = find_duplicate_candidates(&store, params.feedback_id, query.q.as_deref()).await?;

    Ok(Json(candidates))
}
