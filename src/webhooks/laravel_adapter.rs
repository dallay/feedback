use std::sync::Arc;
use std::time::Duration;

use laravel::db::{self, FromRow, col, values};
use laravel::model::update;
use laravel::time::{Dates, ToSpan};
use serde_json::json;

use crate::feedback::infrastructure::postgres_workspace;
use crate::models::{ProjectWebhook, WebhookDelivery};
use crate::services::workspace_activity;

use super::application::{
    WebhookAddressFuture, WebhookAddressResolver, WebhookDeliveryOutcome, WebhookDeliveryService, WebhookRequest,
    WebhookTransport, WebhookTransportError,
};
use super::domain::{EndpointUrl, is_public_ip};

const MAX_DELIVERY_ATTEMPTS: i32 = 3;
const LEASE_EXPIRY_MINUTES: i64 = 5;
// Outlast the queue job retry window before replacing its dispatch generation.
const DISPATCH_EXPIRY_MINUTES: i64 = 35;
const DELIVERY_FAILURE_DETAIL: &str = "The webhook receiver could not confirm delivery.";
const CONFIG_FAILURE_DETAIL: &str = "The webhook endpoint is no longer available.";

impl WebhookDeliveryService {
    pub fn configured() -> Self {
        Self::new(
            Arc::new(ReqwestWebhookTransport),
            Arc::new(SystemWebhookAddressResolver),
        )
    }

    pub async fn deliver(
        &self,
        delivery_id: u64,
        workspace_id: Option<u64>,
    ) -> laravel::Result<WebhookDeliveryOutcome> {
        deliver(self, delivery_id, workspace_id, None).await
    }
}

#[derive(FromRow)]
struct ActiveProjectWebhook {
    id: u64,
}

pub(crate) async fn active_project_webhook_id(project_id: u64, workspace_id: u64) -> laravel::Result<Option<u64>> {
    Ok(db::table("project_webhooks")
        .select(["id"])
        .filter(col("project_id").eq(project_id))
        .filter(col("workspace_id").eq(workspace_id))
        .filter(col("active").eq(true))
        .first::<ActiveProjectWebhook>()
        .await?
        .map(|webhook| webhook.id))
}

fn recoverable_dispatch() -> laravel::db::Condition {
    let now = laravel::now();
    let dispatch_expired = now
        .minus(DISPATCH_EXPIRY_MINUTES.minutes())
        .timestamp()
        .as_microsecond();
    let lease_expired = now.minus(LEASE_EXPIRY_MINUTES.minutes()).timestamp();
    col("delivery_status").eq("queued")
        & col("dispatch_generation").le(dispatch_expired)
        & (col("delivery_started_at").is_null() | col("delivery_started_at").le(lease_expired))
}

#[derive(FromRow)]
pub(crate) struct PendingDispatch {
    pub id: u64,
    pub workspace_id: u64,
}

pub(crate) async fn pending_dispatches() -> laravel::Result<Vec<PendingDispatch>> {
    // The scheduler discovers durable identifiers only; each reservation is workspace scoped.
    db::table("webhook_deliveries")
        .select(["id", "workspace_id"])
        .filter(recoverable_dispatch())
        .filter(col("updated_at").le(laravel::now().minus(1.minutes()).timestamp()))
        .order_by(col("dispatch_generation").asc())
        .order_by(col("id").asc())
        .limit(100)
        .get()
        .await
}

pub(crate) async fn reserve_dispatch(delivery_id: u64, workspace_id: u64) -> laravel::Result<Option<i64>> {
    let generation = laravel::now().timestamp().as_microsecond();
    postgres_workspace::transaction(workspace_id, async || {
        if !workspace_activity::lock_active_shared(workspace_id).await? {
            return Ok(None);
        }
        let changed = db::table("webhook_deliveries")
            .filter(col("id").eq(delivery_id) & col("workspace_id").eq(workspace_id))
            .filter(recoverable_dispatch())
            .update(values! { dispatch_generation: generation })
            .await?;
        Ok((changed == 1).then_some(generation))
    })
    .await
}

pub(crate) async fn fail_dispatch(delivery_id: u64, workspace_id: u64, generation: i64) -> laravel::Result<()> {
    postgres_workspace::transaction(workspace_id, async || {
        db::table("webhook_deliveries")
            .filter(col("id").eq(delivery_id) & col("workspace_id").eq(workspace_id))
            .filter(col("delivery_status").eq("queued") & col("dispatch_generation").eq(generation))
            .update(values! {
                delivery_status: "failed",
                failure_detail: DELIVERY_FAILURE_DETAIL,
                delivery_started_at: None::<laravel::time::Timestamp>,
                updated_at: laravel::now().timestamp(),
            })
            .await?;
        Ok(())
    })
    .await
}

pub(crate) struct SystemWebhookAddressResolver;

impl WebhookAddressResolver for SystemWebhookAddressResolver {
    fn resolve<'a>(&'a self, host: &'a str) -> WebhookAddressFuture<'a> {
        Box::pin(async move {
            tokio::net::lookup_host((host, 443))
                .await
                .map(|addresses| addresses.collect())
                .map_err(|_| WebhookTransportError)
        })
    }
}

pub(crate) struct ReqwestWebhookTransport;

impl WebhookTransport for ReqwestWebhookTransport {
    fn send<'a>(&'a self, request: WebhookRequest) -> super::application::WebhookTransportFuture<'a> {
        Box::pin(async move {
            let endpoint = EndpointUrl::parse(&request.endpoint_url).ok_or(WebhookTransportError)?;
            if request.resolved_addresses.is_empty()
                || request
                    .resolved_addresses
                    .iter()
                    .any(|address| address.port() != 443 || !is_public_ip(address.ip()))
            {
                return Err(WebhookTransportError);
            }

            let client = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(8))
                .resolve_to_addrs(endpoint.host(), &request.resolved_addresses)
                .build()
                .map_err(|_| WebhookTransportError)?;
            let response = client
                .post(endpoint.as_str())
                .header("content-type", "application/json")
                .header("x-feedback-delivery", request.delivery_id.to_string())
                .header("x-feedback-event", request.event_type)
                .header("x-feedback-timestamp", request.timestamp)
                .header("x-feedback-signature", request.signature)
                .body(request.body)
                .send()
                .await
                .map_err(|_| WebhookTransportError)?;

            Ok(response.status().as_u16())
        })
    }
}

enum Claim {
    Complete,
    LeaseActive,
    Claimed {
        delivery: Box<WebhookDelivery>,
        endpoint_url: String,
        secret_ciphertext: String,
        started_at: laravel::time::Timestamp,
    },
}

pub(crate) async fn deliver(
    service: &WebhookDeliveryService,
    delivery_id: u64,
    workspace_id: Option<u64>,
    dispatch_generation: Option<i64>,
) -> laravel::Result<WebhookDeliveryOutcome> {
    let Some(workspace_id) = workspace_id else {
        return Ok(WebhookDeliveryOutcome::Complete);
    };

    let claim = claim(delivery_id, workspace_id, dispatch_generation).await?;
    let Claim::Claimed {
        delivery,
        endpoint_url,
        secret_ciphertext,
        started_at,
    } = claim
    else {
        return Ok(match claim {
            Claim::LeaseActive => WebhookDeliveryOutcome::LeaseActive,
            _ => WebhookDeliveryOutcome::Complete,
        });
    };
    let result = send(
        service,
        *delivery,
        endpoint_url,
        secret_ciphertext,
        workspace_id,
        started_at,
    )
    .await;
    finalize(delivery_id, workspace_id, started_at, result).await
}

async fn claim(delivery_id: u64, workspace_id: u64, dispatch_generation: Option<i64>) -> laravel::Result<Claim> {
    let lease_expired_before = laravel::now().minus(LEASE_EXPIRY_MINUTES.minutes()).timestamp();
    postgres_workspace::transaction_with_attempts(3, workspace_id, async || {
        if !workspace_activity::lock_active_shared(workspace_id).await? {
            return Ok(Claim::Complete);
        }
        let Some(mut delivery) = WebhookDelivery::query()
            .filter(WebhookDelivery::id.eq(delivery_id) & WebhookDelivery::workspace_id.eq(Some(workspace_id)))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(Claim::Complete);
        };

        if delivery.delivery_status != "queued"
            || dispatch_generation.is_some_and(|generation| generation != delivery.dispatch_generation)
        {
            return Ok(Claim::Complete);
        }
        if delivery
            .delivery_started_at
            .is_some_and(|started_at| started_at > lease_expired_before)
        {
            return Ok(Claim::LeaseActive);
        }
        if delivery.attempts >= MAX_DELIVERY_ATTEMPTS {
            update!(delivery {
                delivery_status: "failed",
                failure_detail: Some(DELIVERY_FAILURE_DETAIL),
                delivery_started_at: None,
            })
            .await?;
            return Ok(Claim::Complete);
        }

        let Some(webhook) = ProjectWebhook::first_where(
            ProjectWebhook::id.eq(delivery.project_webhook_id)
                & ProjectWebhook::project_id.eq(delivery.project_id)
                & ProjectWebhook::workspace_id.eq(Some(workspace_id)),
        )
        .await?
        else {
            mark_unavailable(&mut delivery).await?;
            return Ok(Claim::Complete);
        };
        if !webhook.active {
            mark_unavailable(&mut delivery).await?;
            return Ok(Claim::Complete);
        }

        update!(delivery {
            attempts: delivery.attempts.saturating_add(1),
            delivery_started_at: Some(laravel::now()),
            failure_detail: None,
        })
        .await?;
        let claimed = WebhookDelivery::first_where(
            WebhookDelivery::id.eq(delivery_id) & WebhookDelivery::workspace_id.eq(Some(workspace_id)),
        )
        .await?
        .ok_or_else(|| laravel::abort(404))?;
        let started_at = claimed.delivery_started_at.ok_or_else(|| laravel::abort(500))?;

        Ok(Claim::Claimed {
            delivery: Box::new(claimed),
            endpoint_url: webhook.endpoint_url,
            secret_ciphertext: webhook.secret_ciphertext,
            started_at,
        })
    })
    .await
}

async fn mark_unavailable(delivery: &mut WebhookDelivery) -> laravel::Result<()> {
    update!(delivery {
        delivery_status: "failed",
        failure_detail: Some(CONFIG_FAILURE_DETAIL),
        delivery_started_at: None,
    })
    .await?;
    Ok(())
}

async fn send(
    service: &WebhookDeliveryService,
    delivery: WebhookDelivery,
    endpoint_url: String,
    secret_ciphertext: String,
    workspace_id: u64,
    started_at: laravel::time::Timestamp,
) -> Result<u16, WebhookTransportError> {
    let endpoint = EndpointUrl::parse(&endpoint_url).ok_or(WebhookTransportError)?;
    let addresses = tokio::time::timeout(Duration::from_secs(5), service.resolver.resolve(endpoint.host()))
        .await
        .map_err(|_| WebhookTransportError)??;
    if addresses.is_empty()
        || addresses
            .iter()
            .any(|address| address.port() != 443 || !is_public_ip(address.ip()))
    {
        return Err(WebhookTransportError);
    }
    let secret = laravel::crypt::decrypt_string(&secret_ciphertext).map_err(|_| WebhookTransportError)?;
    let timestamp = laravel::now().timestamp().as_second().to_string();
    let body = json!({
        "id": format!("evt_{}", delivery.id),
        "type": delivery.event_type,
        "created_at": delivery.created_at,
        "data": {
            "project_id": delivery.project_id,
            "feedback_id": delivery.feedback_id,
            "category": delivery.category,
            "previous_status": delivery.previous_status,
            "status": delivery.status,
        },
    })
    .to_string();
    let signature = super::application::sign_request(&secret, &timestamp, &body).map_err(|_| WebhookTransportError)?;
    let eligible = postgres_workspace::transaction(workspace_id, async || {
        Ok(workspace_activity::is_active(workspace_id).await?
            && WebhookDelivery::first_where(
                WebhookDelivery::id.eq(delivery.id) & WebhookDelivery::workspace_id.eq(Some(workspace_id)),
            )
            .await?
            .is_some_and(|current| {
                current.delivery_status == "queued" && current.delivery_started_at == Some(started_at)
            }))
    })
    .await
    .map_err(|_| WebhookTransportError)?;
    if !eligible {
        return Err(WebhookTransportError);
    }
    service
        .transport
        .send(WebhookRequest {
            endpoint_url,
            event_type: delivery.event_type,
            delivery_id: delivery.id,
            timestamp,
            body,
            signature,
            resolved_addresses: addresses,
        })
        .await
}

async fn finalize(
    delivery_id: u64,
    workspace_id: u64,
    started_at: laravel::time::Timestamp,
    result: Result<u16, WebhookTransportError>,
) -> laravel::Result<WebhookDeliveryOutcome> {
    postgres_workspace::transaction(workspace_id, async || {
        let Some(mut delivery) = WebhookDelivery::query()
            .filter(WebhookDelivery::id.eq(delivery_id) & WebhookDelivery::workspace_id.eq(Some(workspace_id)))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(WebhookDeliveryOutcome::Complete);
        };
        if delivery.delivery_status != "queued" || delivery.delivery_started_at != Some(started_at) {
            return Ok(WebhookDeliveryOutcome::Complete);
        }

        if result.is_ok_and(|status| (200..300).contains(&status)) {
            update!(delivery {
                delivery_status: "delivered",
                failure_detail: None,
                delivery_started_at: None,
                delivered_at: Some(laravel::now()),
            })
            .await?;
            return Ok(WebhookDeliveryOutcome::Delivered);
        }

        let exhausted = delivery.attempts >= MAX_DELIVERY_ATTEMPTS;
        update!(delivery {
            delivery_status: if exhausted { "failed" } else { "queued" },
            failure_detail: Some(DELIVERY_FAILURE_DETAIL),
            delivery_started_at: None,
        })
        .await?;
        Ok(if exhausted {
            WebhookDeliveryOutcome::Failed
        } else {
            WebhookDeliveryOutcome::RetryScheduled
        })
    })
    .await
}
