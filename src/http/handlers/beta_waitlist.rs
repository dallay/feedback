use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, Json, Middleware, Next, Request, Response, StatusCode};
use laravel::inertia::{self, props};
use serde_json::json;

use super::{invitations, workspace::PrivateWorkspace};
use crate::beta_waitlist::{application, pages};
use crate::models::User;
use crate::workspace_invitations::domain::InviteAddress;

pub(crate) struct Configured;

impl Middleware for Configured {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if !pages::enabled() {
            return Err(laravel::abort(404));
        }
        Ok(next
            .run(request)
            .await
            .with_header("cache-control", "no-store")
            .with_header("referrer-policy", "no-referrer"))
    }
}

#[laravel::input]
#[validate(authenticated)]
pub(crate) struct Search {
    query: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub(crate) struct Email {
    email: String,
}

#[laravel::input]
#[validate(authenticated)]
pub(crate) struct Invite {
    email: String,
    workspace: String,
}

pub(crate) async fn index(Authenticated(operator): Authenticated<User>) -> laravel::Result<Response> {
    let workspaces = super::workspace::listed_for_beta(&operator).await?;
    let invites_enabled = crate::config::invitations::enabled();
    Ok(inertia::render(
        "Workspaces/BetaWaitlist",
        props! { workspaces, invitesEnabled => invites_enabled, csrfToken => laravel::session::csrf_token()? },
    )
    .into_response())
}

pub(crate) async fn search(Json(input): Json<Search>) -> laravel::Result<Response> {
    let query = input.query.as_deref().unwrap_or("").trim();
    if query.len() > 254 {
        return Ok(StatusCode::UNPROCESSABLE_ENTITY.into_response());
    }
    Ok(match pages::list(query).await {
        Ok(inbox) => Json(inbox).into_response(),
        Err(failure) => provider_error(failure),
    })
}

pub(crate) async fn discard(Json(input): Json<Email>) -> laravel::Result<Response> {
    let Some(email) = InviteAddress::parse(&input.email) else {
        return Ok(StatusCode::UNPROCESSABLE_ENTITY.into_response());
    };
    Ok(match pages::decide("discard", email.as_str(), None).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(failure) => provider_error(failure),
    })
}

pub(crate) async fn invite(
    Authenticated(operator): Authenticated<User>,
    Json(input): Json<Invite>,
) -> laravel::Result<Response> {
    if !crate::config::invitations::enabled() {
        return Err(laravel::abort(404));
    }
    let Some(address) = InviteAddress::parse(&input.email) else {
        return Ok(StatusCode::UNPROCESSABLE_ENTITY.into_response());
    };
    let workspace_id = PrivateWorkspace::for_request(operator.id, Some(&input.workspace))
        .await?
        .owner_workspace_id()?;

    let inbox_address = address.as_str().to_owned();
    let result = application::invite(
        move |decision| {
            let email = inbox_address.clone();
            async move {
                let action = match decision {
                    application::Decision::Claim => "claim",
                    application::Decision::Complete => "complete",
                };
                pages::decide(action, &email, Some(workspace_id))
                    .await
                    .map_err(provider_error)
            }
        },
        async move {
            match invitations::queue_for_owner(operator.id, workspace_id, &address).await {
                Ok(response) if response.status() == StatusCode::ACCEPTED => Ok(()),
                Ok(response) => Err(response),
                Err(_) => Err(StatusCode::SERVICE_UNAVAILABLE.into_response()),
            }
        },
    )
    .await;
    Ok(match result {
        Ok(()) => StatusCode::ACCEPTED.into_response(),
        Err(response) => response,
    })
}

fn provider_error(failure: pages::Failure) -> Response {
    let (status, code) = match failure {
        pages::Failure::Conflict => (StatusCode::CONFLICT, "request-changed"),
        pages::Failure::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "waitlist-unavailable"),
    };
    Json(json!({ "code": code })).with_status(status)
}
