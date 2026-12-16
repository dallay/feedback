use laravel::auth::{Auth, Authenticated};
use laravel::config::queue::ConnectionConfig;
use laravel::db::{self, FromRow, col};
use laravel::http::{IntoResponse, Json, Middleware, Next, Request, Response, StatusCode};
use laravel::inertia::{self, props};
use laravel::queue;
use laravel::routing::Params;
use laravel::session::Session;
use laravel::time::Timestamp;
use serde::Deserialize;

use super::workspace::{LAST_WORKSPACE, PrivateWorkspace, WorkspaceParams};
use crate::config::invitations;
use crate::jobs::SendWorkspaceInvitation;
use crate::models::User;
use crate::workspace_invitations::{
    application,
    domain::InviteAddress,
    laravel_adapter::{self, QueueRequest},
};

pub(crate) struct InvitationsEnabled;

impl Middleware for InvitationsEnabled {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if !invitations::enabled() {
            return Err(laravel::abort(404));
        }
        Ok(private(next.run(request).await))
    }
}

#[laravel::input]
#[validate(anyone)]
pub(crate) struct InviteInput {
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub(crate) struct RedemptionInput {
    token: String,
    name: Option<String>,
    password: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct RevokeParams {
    workspace: String,
    invitation_id: u64,
}

#[derive(FromRow)]
struct InvitationSummary {
    id: u64,
    email: String,
    expires_at: Timestamp,
    accepted_at: Option<Timestamp>,
    revoked_at: Option<Timestamp>,
    delivery_state: Option<String>,
}

impl InvitationSummary {
    fn display_state(&self, now: Timestamp) -> &'static str {
        if self.accepted_at.is_some() {
            "accepted"
        } else if self.delivery_state.as_deref() == Some("unconfirmed") {
            "unconfirmed"
        } else if self.delivery_state.as_deref() == Some("failed") {
            "failed"
        } else if self.revoked_at.is_some() {
            "revoked"
        } else if self.expires_at <= now {
            "expired"
        } else {
            match self.delivery_state.as_deref() {
                Some("queued") => "queued",
                Some("sending") => "sending",
                _ => "pending",
            }
        }
    }
}

pub(crate) async fn index(
    Authenticated(owner): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
) -> laravel::Result<Response> {
    let slug = params.workspace.as_deref().ok_or_else(|| laravel::abort(404))?;
    let workspace = PrivateWorkspace::for_request(owner.id, Some(slug)).await?;
    let workspace_id = workspace.invitation_workspace_id()?;
    workspace.share(&owner, Some(slug)).await?;
    let list = db::table("workspace_invitations")
        .select([
            col("id"),
            col("email"),
            col("expires_at"),
            col("accepted_at"),
            col("revoked_at"),
            col("delivery_state"),
        ])
        .filter(col("workspace_id").eq(workspace_id))
        .order_by(col("id").desc())
        .limit(50)
        .get::<InvitationSummary>()
        .await?;
    let now = laravel::now().timestamp();
    let invitations = list.into_iter().map(|invite| {
        let state = invite.display_state(now);
        // The digest and raw token are never part of management responses.
        serde_json::json!({ "id": invite.id, "email": invite.email, "expiresAt": invite.expires_at.to_string(), "state": state })
    }).collect::<Vec<_>>();
    Ok(inertia::render(
        "Workspaces/Invitations",
        props! {
            invitations,
            endpoint => format!("/w/{}/invitations", params.workspace.unwrap_or_default()),
            csrfToken => laravel::session::csrf_token()?,
        },
    )
    .into_response())
}

pub(crate) async fn store(
    Authenticated(owner): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
    Json(form): Json<InviteInput>,
) -> laravel::Result<Response> {
    let workspace_id = owner_workspace(owner.id, params.workspace.as_deref()).await?;
    let Some(address) = InviteAddress::parse(&form.email) else {
        return Ok(error(StatusCode::UNPROCESSABLE_ENTITY, "invalid-email"));
    };
    queue_for_owner(owner.id, workspace_id, &address, None).await
}

pub(super) async fn queue_for_owner(
    owner_id: u64,
    workspace_id: u64,
    address: &InviteAddress,
    beta_requested_at: Option<i64>,
) -> laravel::Result<Response> {
    let config = laravel::config();
    if config.queue.default != "database"
        || !matches!(
            config.queue.connections.get("database"),
            Some(ConnectionConfig::Database(_))
        )
    {
        return Ok(error(StatusCode::SERVICE_UNAVAILABLE, "queue-unavailable"));
    }
    let Some(request) = laravel_adapter::request_delivery(owner_id, workspace_id, address, beta_requested_at).await?
    else {
        return Err(laravel::abort(404));
    };
    if let QueueRequest::Enqueue(invitation_id) = request {
        // Queue only the ID. Retrying the same address recovers a request left between writes.
        if queue::dispatch(SendWorkspaceInvitation { invitation_id })
            .on_connection("database")
            .await
            .is_err()
        {
            return Ok(error(StatusCode::SERVICE_UNAVAILABLE, "queue-unavailable"));
        }
    }
    Ok(StatusCode::ACCEPTED.into_response())
}

pub(crate) async fn revoke(
    Authenticated(owner): Authenticated<User>,
    Params(params): Params<RevokeParams>,
) -> laravel::Result<Response> {
    let workspace_id = owner_workspace(owner.id, Some(&params.workspace)).await?;
    if !application::revoke(
        &laravel_adapter::LaravelInvitationStore,
        owner.id,
        workspace_id,
        params.invitation_id,
    )
    .await?
    {
        return Err(laravel::abort(404));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub(crate) async fn show_accept(auth: Auth<User>) -> laravel::Result<Response> {
    // The browser never sends the fragment on this read-only request.
    Ok(inertia::render(
        "Auth/AcceptInvitation",
        props! {
            authenticated => auth.user().await?.is_some(),
            csrfToken => laravel::session::csrf_token()?,
        },
    )
    .into_response())
}

pub(crate) async fn redeem(
    auth: Auth<User>,
    session: Session,
    Json(form): Json<RedemptionInput>,
) -> laravel::Result<Response> {
    let store = laravel_adapter::LaravelInvitationStore;
    let user = auth.user().await?;
    let result = if let Some(user) = &user {
        application::accept(&store, user.id, form.token).await?
    } else {
        let (Some(name), Some(password)) = (form.name, form.password) else {
            return Ok(error(StatusCode::UNPROCESSABLE_ENTITY, "invitation-unavailable"));
        };
        application::enroll(&store, form.token, &name, &password).await?
    };
    let Some(workspace_id) = result else {
        return Ok(error(StatusCode::UNPROCESSABLE_ENTITY, "invitation-unavailable"));
    };
    if user.is_none() {
        let slug = db::table("workspaces")
            .filter(col("id").eq(workspace_id))
            .value::<String>("slug")
            .await?;
        if let Some(slug) = slug {
            session.put(LAST_WORKSPACE, slug);
        }
    }
    Ok(Json(serde_json::json!({ "next": if user.is_some() { "/workspaces" } else { "/login" } })).into_response())
}

async fn owner_workspace(user_id: u64, slug: Option<&str>) -> laravel::Result<u64> {
    if slug.is_none() {
        return Err(laravel::abort(404));
    }
    PrivateWorkspace::for_request(user_id, slug)
        .await?
        .invitation_workspace_id()
}

fn error(status: StatusCode, code: &'static str) -> Response {
    Json(serde_json::json!({ "code": code })).with_status(status)
}

fn private(response: Response) -> Response {
    response
        .with_header("cache-control", "no-store")
        .with_header("referrer-policy", "no-referrer")
}
