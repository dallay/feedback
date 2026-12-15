use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::session::Session;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub(super) struct WebhookSecretFlash {
    pub project_id: u64,
    pub secret: String,
}

use super::workspace::{PrivateWorkspace, ProjectParams, ProjectTab};
use crate::models::User;
use crate::webhooks::administration::{disable_webhook, retry_webhook, rotate_webhook, store_webhook};
use crate::webhooks::domain::EndpointUrl;
use crate::webhooks::laravel_administration::LaravelWebhookAdmin;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreProjectWebhook {
    #[validate(required, max_length(2048))]
    pub endpoint_url: String,
}

#[derive(Deserialize)]
pub struct RetryWebhookDeliveryParams {
    pub project_id: u64,
    pub delivery_id: u64,
    pub workspace: Option<String>,
}

pub(crate) async fn store(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
    session: Session,
    Valid(form): Valid<StoreProjectWebhook>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let workspace_id = workspace.owner_workspace_id()?;
    let Some(endpoint_url) = EndpointUrl::parse(&form.endpoint_url) else {
        laravel::validation::invalid!(
            endpoint_url => "Enter an HTTPS endpoint on port 443 that uses a DNS hostname and has no credentials, query, or fragment."
        );
    };

    let admin = LaravelWebhookAdmin {
        workspace_id,
        project_id: params.project_id,
    };
    let secret = store_webhook(&admin, endpoint_url).await?;

    let redirect =
        Redirect::to(workspace.project_tab_url(params.workspace.as_deref(), params.project_id, ProjectTab::Webhooks));
    if let Some(secret) = secret {
        session.flash(
            "webhook_secret",
            WebhookSecretFlash {
                project_id: params.project_id,
                secret,
            },
        );
    } else {
        session.flash("status", "Webhook endpoint updated.");
    }
    Ok(redirect)
}

pub(crate) async fn rotate_secret(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
    session: Session,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let workspace_id = workspace.owner_workspace_id()?;
    let admin = LaravelWebhookAdmin {
        workspace_id,
        project_id: params.project_id,
    };
    let secret = rotate_webhook(&admin).await?;

    session.flash(
        "webhook_secret",
        WebhookSecretFlash {
            project_id: params.project_id,
            secret,
        },
    );
    Ok(Redirect::to(workspace.project_tab_url(
        params.workspace.as_deref(),
        params.project_id,
        ProjectTab::Webhooks,
    )))
}

pub(crate) async fn disable(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let workspace_id = workspace.owner_workspace_id()?;

    let admin = LaravelWebhookAdmin {
        workspace_id,
        project_id: params.project_id,
    };
    disable_webhook(&admin).await?;

    Ok(Redirect::to(workspace.project_tab_url(
        params.workspace.as_deref(),
        params.project_id,
        ProjectTab::Webhooks,
    )))
}

pub(crate) async fn retry_delivery(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<RetryWebhookDeliveryParams>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let workspace_id = workspace.owner_workspace_id()?;
    let admin = LaravelWebhookAdmin {
        workspace_id,
        project_id: params.project_id,
    };
    retry_webhook(&admin, params.delivery_id).await?;
    Ok(Redirect::to(workspace.project_tab_url(
        params.workspace.as_deref(),
        params.project_id,
        ProjectTab::Webhooks,
    )))
}
