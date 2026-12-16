use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::inertia::{self, Page, props};
use laravel::routing::Params;
use serde_json::json;

use crate::models::User;
use crate::workspace_lifecycle::application::{Command, LifecycleStore, Outcome};
use crate::workspace_lifecycle::domain::Denial;
use crate::workspace_lifecycle::laravel_adapter::{self as store, LaravelLifecycle};
use crate::workspace_provisioning::domain::valid_slug;

use super::workspace::{self, PrivateWorkspace, WorkspaceParams};

#[laravel::input]
#[validate(authenticated)]
pub(crate) struct Rename {
    name: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Member {
    user_id: String,
}

#[laravel::input]
#[validate(authenticated)]
pub(crate) struct Confirmation {
    password: String,
}

pub(crate) async fn settings(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
) -> laravel::Result<Page> {
    let slug = params.workspace.as_deref().ok_or_else(|| laravel::abort(404))?;
    let workspace = PrivateWorkspace::for_request(user.id, Some(slug)).await?;
    workspace.share(&user, Some(slug)).await?;
    let can_manage = workspace.is_owner();
    let members = if can_manage {
        store::people(workspace.verified_id(), user.id).await?
    } else {
        Vec::new()
    };
    let members = members
        .into_iter()
        .map(|member| json!({"id": member.id.to_string(), "name": member.name, "role": member.role}))
        .collect::<Vec<_>>();
    Ok(inertia::render(
        "Workspaces/Settings",
        props! {
            workspace,
            viewer => json!({"id": user.id.to_string(), "canManage": can_manage}),
            members,
            csrfToken => laravel::session::csrf_token()?,
        },
    ))
}

pub(crate) async fn archives(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    workspace::share_index_navigation(&user).await?;
    let workspaces = store::archived_for(user.id)
        .await?
        .into_iter()
        .map(|entry| json!({"slug": entry.slug, "name": entry.name, "purgeAt": entry.expires_at()}))
        .collect::<Vec<_>>();
    Ok(inertia::render(
        "Workspaces/Archived",
        props! {
            workspaces,
            csrfToken => laravel::session::csrf_token()?,
        },
    ))
}

pub(crate) async fn restore(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
) -> laravel::Result<Response> {
    let Some(slug) = params.workspace.as_deref().filter(|value| valid_slug(value)) else {
        return Ok(denial(Denial::NotFound));
    };
    if store::restore(user.id, slug).await? {
        return Ok(Json(json!({"redirect": format!("/w/{slug}/settings")})).into_response());
    }
    Ok(denial(Denial::NotFound))
}

pub(crate) async fn rename(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
    Json(form): Json<Rename>,
) -> laravel::Result<Response> {
    run(&user, params, Command::Rename(&form.name)).await
}

pub(crate) async fn leave(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
) -> laravel::Result<Response> {
    run(&user, params, Command::Leave).await
}

pub(crate) async fn remove(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
    Json(form): Json<Member>,
) -> laravel::Result<Response> {
    let Ok(target) = form.user_id.parse::<u64>() else {
        return Ok(denial(Denial::InvalidInput));
    };
    run(&user, params, Command::RemoveMember(target)).await
}

pub(crate) async fn transfer(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
    Json(form): Json<Member>,
) -> laravel::Result<Response> {
    let Ok(target) = form.user_id.parse::<u64>() else {
        return Ok(denial(Denial::InvalidInput));
    };
    run(&user, params, Command::TransferOwnership(target)).await
}

pub(crate) async fn delete(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
    Json(form): Json<Confirmation>,
) -> laravel::Result<Response> {
    let slug = params.workspace.as_deref().ok_or_else(|| laravel::abort(404))?;
    let workspace = PrivateWorkspace::for_request(user.id, Some(slug)).await?;
    workspace.owner_workspace_id()?;
    if form.password.is_empty()
        || form.password.len() > laravel::hash::MAX_PASSWORD_BYTES
        || !laravel::hash::check(&form.password, &user.password).await
    {
        return Ok(Json(json!({"code": "invalid_password"})).with_status(StatusCode::UNPROCESSABLE_ENTITY));
    }
    run(&user, params, Command::DeleteConfirmed).await
}

async fn run(user: &User, params: WorkspaceParams, command: Command<'_>) -> laravel::Result<Response> {
    let Some(slug) = params.workspace.as_deref().filter(|value| valid_slug(value)) else {
        return Ok(denial(Denial::NotFound));
    };
    match LaravelLifecycle.execute(user.id, slug, command).await? {
        Ok(Outcome::Updated) => Ok(Json(json!({})).into_response()),
        Ok(Outcome::Left) => Ok(Json(json!({"redirect": "/workspaces"})).into_response()),
        Err(error) => Ok(denial(error)),
    }
}

fn denial(error: Denial) -> Response {
    let (status, code) = match error {
        Denial::NotFound => (StatusCode::NOT_FOUND, "not_found"),
        Denial::InvalidInput => (StatusCode::UNPROCESSABLE_ENTITY, "invalid_input"),
        Denial::LastOwner => (StatusCode::CONFLICT, "last_owner"),
        Denial::MembersRemain => (StatusCode::CONFLICT, "members_remain"),
    };
    Json(json!({"code": code})).with_status(status)
}
