use laravel::auth::Authenticated;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::session::Session;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub(super) struct WebhookSecretFlash {
    pub project_id: u64,
    pub secret: String,
}

use super::workspace::{PrivateWorkspace, ProjectParams};
use crate::jobs::SendWebhookDelivery;
use crate::models::{ProjectWebhook, User, WebhookDelivery};
use crate::webhooks::domain::EndpointUrl;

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

    let secret = workspace
        .transaction(async || {
            let project = workspace.project(params.project_id).await?;
            if let Some(mut webhook) = ProjectWebhook::first_where(
                ProjectWebhook::project_id.eq(project.id) & ProjectWebhook::workspace_id.eq(Some(workspace_id)),
            )
            .await?
            {
                update!(webhook {
                    endpoint_url: endpoint_url.as_str(),
                    active: true,
                })
                .await?;
                Ok(None)
            } else {
                let secret = generate_secret()?;
                let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;
                create!(ProjectWebhook {
                    workspace_id: Some(workspace_id),
                    project_id: project.id,
                    endpoint_url: endpoint_url.as_str(),
                    secret_ciphertext: &secret_ciphertext,
                    active: true,
                })
                .await?;
                Ok(Some(secret))
            }
        })
        .await?;

    let redirect = Redirect::to(workspace.project_url(params.workspace.as_deref(), params.project_id));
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
    let secret = generate_secret()?;
    let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;

    workspace
        .transaction(async || {
            workspace.project(params.project_id).await?;
            let Some(mut webhook) = ProjectWebhook::first_where(
                ProjectWebhook::project_id.eq(params.project_id) & ProjectWebhook::workspace_id.eq(Some(workspace_id)),
            )
            .await?
            else {
                return Err(laravel::abort(404));
            };
            update!(webhook {
                secret_ciphertext: &secret_ciphertext
            })
            .await?;
            Ok(())
        })
        .await?;

    session.flash(
        "webhook_secret",
        WebhookSecretFlash {
            project_id: params.project_id,
            secret,
        },
    );
    Ok(Redirect::to(
        workspace.project_url(params.workspace.as_deref(), params.project_id),
    ))
}

pub(crate) async fn disable(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let workspace_id = workspace.owner_workspace_id()?;

    workspace
        .transaction(async || {
            workspace.project(params.project_id).await?;
            if let Some(mut webhook) = ProjectWebhook::first_where(
                ProjectWebhook::project_id.eq(params.project_id) & ProjectWebhook::workspace_id.eq(Some(workspace_id)),
            )
            .await?
            {
                update!(webhook { active: false }).await?;
            }
            Ok(())
        })
        .await?;

    Ok(Redirect::to(
        workspace.project_url(params.workspace.as_deref(), params.project_id),
    ))
}

pub(crate) async fn retry_delivery(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<RetryWebhookDeliveryParams>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let workspace_id = workspace.owner_workspace_id()?;
    let delivery_id = workspace
        .transaction(async || {
            workspace.project(params.project_id).await?;
            let Some(mut delivery) = WebhookDelivery::query()
                .filter(
                    WebhookDelivery::id.eq(params.delivery_id)
                        & WebhookDelivery::project_id.eq(params.project_id)
                        & WebhookDelivery::workspace_id.eq(Some(workspace_id)),
                )
                .lock_for_update()
                .first()
                .await?
            else {
                return Err(laravel::abort(404));
            };
            if delivery.delivery_status != "failed" {
                return Err(laravel::abort(409));
            }
            ProjectWebhook::first_where(
                ProjectWebhook::id.eq(delivery.project_webhook_id)
                    & ProjectWebhook::project_id.eq(params.project_id)
                    & ProjectWebhook::workspace_id.eq(Some(workspace_id))
                    & ProjectWebhook::active.eq(true),
            )
            .await?
            .filter(|webhook| webhook.active)
            .ok_or_else(|| laravel::abort(409))?;

            update!(delivery {
                delivery_status: "queued",
                attempts: 0,
                // Invalidate the prior job before reserving a new dispatch after commit.
                dispatch_generation: -delivery.dispatch_generation.max(1),
                failure_detail: None,
                delivery_started_at: None,
                delivered_at: None,
            })
            .await?;
            Ok(delivery.id)
        })
        .await?;

    SendWebhookDelivery::new(delivery_id, workspace_id)
        .dispatch_recoverably()
        .await;
    Ok(Redirect::to(
        workspace.project_url(params.workspace.as_deref(), params.project_id),
    ))
}

fn generate_secret() -> laravel::Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| laravel::abort(500))?;
    Ok(format!("whsec_{}", hex::encode(bytes)))
}
