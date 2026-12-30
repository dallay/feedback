use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, Redirect, Response, StatusCode};
use laravel::routing::Params;

use super::workspace::{FeedbackParams, PrivateWorkspace};
use crate::feedback::application::attachments::{delete_feedback_attachment, load_feedback_attachment};
use crate::feedback::infrastructure::laravel_feedback_attachments::LaravelFeedbackAttachments;
use crate::models::User;

pub(crate) async fn show(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
) -> laravel::Result<Response> {
    if !crate::config::attachments::enabled() {
        return Err(laravel::abort(503));
    }
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelFeedbackAttachments {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
    };
    let Some(attachment) = load_feedback_attachment(&store, params.feedback_id).await? else {
        return Err(laravel::abort(404));
    };

    Ok(attachment
        .bytes
        .with_status(StatusCode::OK)
        .with_header("content-type", attachment.mime_type.as_str())
        .with_header("cache-control", "private, no-store")
        .with_header("x-content-type-options", "nosniff")
        .with_header("content-disposition", "inline"))
}

pub(crate) async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<FeedbackParams>,
) -> laravel::Result<Redirect> {
    if !crate::config::attachments::enabled() {
        return Err(laravel::abort(503));
    }
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelFeedbackAttachments {
        workspace_id: workspace.verified_id(),
        project_id: params.project_id,
    };
    delete_feedback_attachment(&store, params.feedback_id).await?;

    Ok(Redirect::back())
}
