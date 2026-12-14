use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use super::laravel_adapter;

pub type WebhookAddressFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Vec<SocketAddr>, WebhookTransportError>> + Send + 'a>>;
pub type WebhookTransportFuture<'a> = Pin<Box<dyn Future<Output = Result<u16, WebhookTransportError>> + Send + 'a>>;

#[derive(Clone, Debug)]
pub struct WebhookRequest {
    pub endpoint_url: String,
    pub event_type: String,
    pub delivery_id: u64,
    pub timestamp: String,
    pub body: String,
    pub signature: String,
    pub resolved_addresses: Vec<SocketAddr>,
}

#[derive(Clone, Copy, Debug)]
pub struct WebhookTransportError;

pub trait WebhookAddressResolver: Send + Sync + 'static {
    fn resolve<'a>(&'a self, host: &'a str) -> WebhookAddressFuture<'a>;
}

pub trait WebhookTransport: Send + Sync + 'static {
    fn send<'a>(&'a self, request: WebhookRequest) -> WebhookTransportFuture<'a>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebhookDeliveryOutcome {
    Complete,
    Delivered,
    Failed,
    LeaseActive,
    RetryScheduled,
}

pub struct WebhookDeliveryService {
    pub(crate) transport: Arc<dyn WebhookTransport>,
    pub(crate) resolver: Arc<dyn WebhookAddressResolver>,
}

impl WebhookDeliveryService {
    pub fn configured() -> Self {
        Self::new(
            Arc::new(laravel_adapter::ReqwestWebhookTransport),
            Arc::new(laravel_adapter::SystemWebhookAddressResolver),
        )
    }

    pub fn new(transport: Arc<dyn WebhookTransport>, resolver: Arc<dyn WebhookAddressResolver>) -> Self {
        Self { transport, resolver }
    }

    pub async fn deliver(
        &self,
        delivery_id: u64,
        workspace_id: Option<u64>,
    ) -> laravel::Result<WebhookDeliveryOutcome> {
        laravel_adapter::deliver(self, delivery_id, workspace_id, None).await
    }
}

pub(crate) fn sign_request(secret: &str, timestamp: &str, body: &str) -> Result<String, WebhookTransportError> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(|_| WebhookTransportError)?;
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body.as_bytes());
    Ok(format!("v1={}", hex::encode(mac.finalize().into_bytes())))
}
