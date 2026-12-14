use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};

use hmac::{Hmac, KeyInit, Mac};
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use sha2::Sha256;

use app::models::{Feedback, ProjectOrigin, ProjectWebhook};
use app::webhooks::application::{
    WebhookAddressFuture, WebhookAddressResolver, WebhookDeliveryOutcome, WebhookDeliveryService, WebhookRequest,
    WebhookTransport, WebhookTransportFuture,
};

const WEBHOOK_URL: &str = "https://hooks.example.test/events";
const ALLOWED_ORIGIN: &str = "https://customer.example";

#[derive(Default)]
struct RecordingWebhookTransport {
    requests: Mutex<Vec<WebhookRequest>>,
    statuses: Mutex<VecDeque<u16>>,
}

impl RecordingWebhookTransport {
    fn with_statuses(statuses: impl IntoIterator<Item = u16>) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            statuses: Mutex::new(statuses.into_iter().collect()),
        }
    }
}

impl WebhookTransport for RecordingWebhookTransport {
    fn send<'a>(&'a self, request: WebhookRequest) -> WebhookTransportFuture<'a> {
        Box::pin(async move {
            self.requests.lock().unwrap().push(request);
            Ok(self.statuses.lock().unwrap().pop_front().unwrap_or(204))
        })
    }
}

struct StaticWebhookResolver(Vec<SocketAddr>);

impl WebhookAddressResolver for StaticWebhookResolver {
    fn resolve<'a>(&'a self, host: &'a str) -> WebhookAddressFuture<'a> {
        Box::pin(async move {
            assert_eq!(host, "hooks.example.test");
            Ok(self.0.clone())
        })
    }
}

fn assert_webhook_signature(request: &WebhookRequest, secret: &[u8]) {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC accepts keys of any size");
    mac.update(format!("{}.{}", request.timestamp, request.body).as_bytes());
    let signature = hex::decode(request.signature.strip_prefix("v1=").expect("versioned signature"))
        .expect("signature is hex encoded");
    mac.verify_slice(&signature)
        .expect("signature verifies for the exact body");
}

fn test_webhook_secret() -> String {
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).expect("test secret generation should succeed");
    format!("whsec_{}", hex::encode(secret))
}

#[laravel::test]
async fn owner_can_create_a_project_webhook_endpoint(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let path = format!("/projects/{}/webhooks", project.id);

    let response = app
        .post(&path)
        .acting_as(&owner)
        .from(&path)
        .form([("endpoint_url", WEBHOOK_URL)])
        .follow_redirects()
        .await;

    app.assert_database_has(
        "project_webhooks",
        json!({
            "project_id": project.id,
            "workspace_id": project.workspace_id,
            "endpoint_url": WEBHOOK_URL,
            "active": true,
        }),
    )
    .await;
    let encrypted_secret = db::table("project_webhooks")
        .filter(col("project_id").eq(project.id))
        .value::<String>("secret_ciphertext")
        .await?
        .expect("webhook secret is persisted");
    let secret = laravel::crypt::decrypt_string(&encrypted_secret)?;
    assert!(secret.starts_with("whsec_"));
    response
        .assert_inertia()
        .component("Projects/Show")
        .equals("canManageWebhooks", true)
        .equals("webhook.endpoint_url", WEBHOOK_URL)
        .equals("webhookSecret", secret);
    app.get(format!("/projects/{}", project.id))
        .with_cookies_from(&response)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Projects/Show")
        .equals("webhookSecret", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn project_webhook_endpoint_rejects_unsafe_urls(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let path = format!("/projects/{}/webhooks", project.id);

    for endpoint_url in [
        "http://hooks.example.test/events",
        "https://127.0.0.1/events",
        "https://hooks.example.test:8443/events",
        "https://user:pass@hooks.example.test/events",
        "https://hooks.example.test/events?token=secret",
        "https://hooks.example.test/events#fragment",
    ] {
        app.post(&path)
            .acting_as(&owner)
            .from(&path)
            .form([("endpoint_url", endpoint_url)])
            .await
            .assert_redirect_back_with_errors(&["endpoint_url"]);
    }

    Ok(())
}

#[laravel::test]
async fn workspace_members_cannot_configure_project_webhooks(app: Application) -> laravel::Result<()> {
    let _owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project has a workspace");
    let member = app::models::User::factory().create().await?;
    db::table("workspace_memberships")
        .insert(values! {
            workspace_id: workspace_id,
            user_id: member.id,
            role: "member",
        })
        .await?;
    let path = format!("/projects/{}/webhooks", project.id);

    app.post(&path)
        .acting_as(&member)
        .from(&path)
        .form([("endpoint_url", WEBHOOK_URL)])
        .await
        .assert_not_found();

    app.assert_database_missing("project_webhooks", json!({ "project_id": project.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn workspace_members_do_not_receive_webhook_configuration_props(app: Application) -> laravel::Result<()> {
    let _owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project has a workspace");
    let member = app::models::User::factory().create().await?;
    db::table("workspace_memberships")
        .insert(values! {
            workspace_id: workspace_id,
            user_id: member.id,
            role: "member",
        })
        .await?;
    let secret_ciphertext = laravel::crypt::encrypt_string("whsec_private")?;
    create!(ProjectWebhook {
        workspace_id: Some(workspace_id),
        project_id: project.id,
        endpoint_url: WEBHOOK_URL,
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    app.get(format!("/projects/{}", project.id))
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("Projects/Show")
        .equals("canManageWebhooks", false)
        .equals("webhook", serde_json::Value::Null)
        .equals("webhookDeliveries", json!([]))
        .equals("webhookSecret", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn feedback_submission_creates_a_minimal_workspace_scoped_webhook_event(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project has a workspace");
    create!(ProjectOrigin {
        project_id: project.id,
        origin: ALLOWED_ORIGIN,
    })
    .await?;
    let secret = test_webhook_secret();
    let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;
    create!(ProjectWebhook {
        workspace_id: Some(workspace_id),
        project_id: project.id,
        endpoint_url: WEBHOOK_URL,
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    let queue = laravel::queue::fake();

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({
            "message": "Keep this out of webhook payloads.",
            "email": "visitor@example.test",
            "category": "bug",
            "reproduction_context": {
                "page_path": "/account/settings",
                "app_version": null,
                "viewport": { "width": 1200, "height": 800 },
            },
        }))
        .await
        .assert_created();

    app.assert_database_has(
        "webhook_deliveries",
        json!({
            "workspace_id": workspace_id,
            "project_id": project.id,
            "event_type": "feedback.submitted",
            "category": "bug",
            "previous_status": null,
            "status": "new",
            "delivery_status": "queued",
            "attempts": 0,
        }),
    )
    .await;
    queue.assert_pushed::<app::jobs::SendWebhookDelivery>();

    Ok(())
}

#[laravel::test]
async fn webhook_delivery_is_signed_and_excludes_private_feedback_content(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project has a workspace");
    create!(ProjectOrigin {
        project_id: project.id,
        origin: ALLOWED_ORIGIN,
    })
    .await?;
    let secret = test_webhook_secret();
    let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;
    create!(ProjectWebhook {
        workspace_id: Some(workspace_id),
        project_id: project.id,
        endpoint_url: WEBHOOK_URL,
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    let transport = Arc::new(RecordingWebhookTransport::with_statuses([]));
    let service = app.swap(WebhookDeliveryService::new(
        transport.clone(),
        Arc::new(StaticWebhookResolver(vec![SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
            443,
        )])),
    ));

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({
            "message": "Private visitor message",
            "email": "visitor@example.test",
            "category": "bug",
            "reproduction_context": {
                "page_path": "/account/private",
                "app_version": "2.4.1",
                "viewport": { "width": 1200, "height": 800 },
            },
        }))
        .await
        .assert_created();

    {
        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.event_type, "feedback.submitted");
        assert_eq!(
            request.resolved_addresses,
            ["8.8.8.8:443".parse::<SocketAddr>().unwrap()]
        );
        for private_value in [
            "Private visitor message",
            "visitor@example.test",
            "/account/private",
            "2.4.1",
        ] {
            assert!(!request.body.contains(private_value));
        }

        assert_webhook_signature(request, secret.as_bytes());
    }
    app.assert_database_has(
        "webhook_deliveries",
        json!({
            "project_id": project.id,
            "workspace_id": workspace_id,
            "delivery_status": "delivered",
            "attempts": 1,
        }),
    )
    .await;
    drop(service);

    Ok(())
}

#[laravel::test]
async fn webhook_retries_stop_after_three_failed_attempts(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project has a workspace");
    create!(ProjectOrigin {
        project_id: project.id,
        origin: ALLOWED_ORIGIN,
    })
    .await?;
    let secret = test_webhook_secret();
    let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;
    create!(ProjectWebhook {
        workspace_id: Some(workspace_id),
        project_id: project.id,
        endpoint_url: WEBHOOK_URL,
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    let queue = laravel::queue::fake();
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "Retry this delivery.", "category": "bug" }))
        .await
        .assert_created();
    queue.assert_pushed::<app::jobs::SendWebhookDelivery>();
    let delivery_id = db::table("webhook_deliveries")
        .filter(col("project_id").eq(project.id))
        .value::<u64>("id")
        .await?
        .expect("queued webhook delivery exists");
    let transport = Arc::new(RecordingWebhookTransport::with_statuses([500, 503, 408]));
    let service = app.swap(WebhookDeliveryService::new(
        transport.clone(),
        Arc::new(StaticWebhookResolver(vec![SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
            443,
        )])),
    ));

    assert_eq!(
        service.deliver(delivery_id, Some(workspace_id)).await?,
        WebhookDeliveryOutcome::RetryScheduled
    );
    assert_eq!(
        service.deliver(delivery_id, Some(workspace_id)).await?,
        WebhookDeliveryOutcome::RetryScheduled
    );
    assert_eq!(
        service.deliver(delivery_id, Some(workspace_id)).await?,
        WebhookDeliveryOutcome::Failed
    );
    {
        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 3);
        assert!(requests[0].body.contains(&format!("\"id\":\"evt_{delivery_id}\"")));
        assert_eq!(requests[0].body, requests[1].body);
        assert_eq!(requests[1].body, requests[2].body);
        assert!(requests.iter().all(|request| request.delivery_id == delivery_id));
    }
    app.assert_database_has(
        "webhook_deliveries",
        json!({
            "id": delivery_id,
            "delivery_status": "failed",
            "attempts": 3,
            "failure_detail": "The webhook receiver could not confirm delivery.",
        }),
    )
    .await;
    app.get(format!("/projects/{}", project.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Projects/Show")
        .equals("webhookDeliveries.0.delivery_status", "failed")
        .equals(
            "webhookDeliveries.0.failure_detail",
            "The webhook receiver could not confirm delivery.",
        );
    let retry_queue = laravel::queue::fake();
    app.post(format!(
        "/projects/{}/webhooks/deliveries/{}/retry",
        project.id, delivery_id
    ))
    .acting_as(&owner)
    .await
    .assert_redirect_to(format!("/projects/{}", project.id));
    app.assert_database_has(
        "webhook_deliveries",
        json!({
            "id": delivery_id,
            "delivery_status": "queued",
            "attempts": 0,
            "failure_detail": null,
        }),
    )
    .await;
    retry_queue.assert_pushed::<app::jobs::SendWebhookDelivery>();

    Ok(())
}

#[laravel::test]
async fn webhook_delivery_never_calls_a_private_dns_destination(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project has a workspace");
    create!(ProjectOrigin {
        project_id: project.id,
        origin: ALLOWED_ORIGIN,
    })
    .await?;
    let secret = test_webhook_secret();
    let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;
    create!(ProjectWebhook {
        workspace_id: Some(workspace_id),
        project_id: project.id,
        endpoint_url: WEBHOOK_URL,
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    let _queue = laravel::queue::fake();
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "Do not send to private DNS.", "category": "bug" }))
        .await
        .assert_created();
    let delivery_id = db::table("webhook_deliveries")
        .filter(col("project_id").eq(project.id))
        .value::<u64>("id")
        .await?
        .expect("queued webhook delivery exists");
    let transport = Arc::new(RecordingWebhookTransport::with_statuses([]));
    let service = app.swap(WebhookDeliveryService::new(
        transport.clone(),
        Arc::new(StaticWebhookResolver(vec![SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
            443,
        )])),
    ));

    assert_eq!(
        service.deliver(delivery_id, Some(workspace_id)).await?,
        WebhookDeliveryOutcome::RetryScheduled
    );
    assert!(transport.requests.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn feedback_status_transitions_create_signed_webhook_events_without_noop_events(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project has a workspace");
    let secret = test_webhook_secret();
    let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;
    create!(ProjectWebhook {
        workspace_id: Some(workspace_id),
        project_id: project.id,
        endpoint_url: WEBHOOK_URL,
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    let feedback = create!(Feedback {
        project_id: project.id,
        workspace_id: Some(workspace_id),
        message: "Private feedback content",
        category: Some("bug"),
        email: Some("visitor@example.test"),
        status: "new",
    })
    .await?;
    let transport = Arc::new(RecordingWebhookTransport::with_statuses([]));
    let _service = app.swap(WebhookDeliveryService::new(
        transport.clone(),
        Arc::new(StaticWebhookResolver(vec![SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
            443,
        )])),
    ));
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);

    for status in ["new", "in progress", "in progress", "resolved"] {
        app.patch(format!("{detail_path}/status"))
            .acting_as(&owner)
            .from(&detail_path)
            .form([("status", status)])
            .await
            .assert_redirect();
    }

    app.assert_database_count("feedback_status_events", 2).await;
    app.assert_database_count("webhook_deliveries", 2).await;
    for (previous_status, status) in [("new", "in progress"), ("in progress", "resolved")] {
        app.assert_database_has(
            "webhook_deliveries",
            json!({
                "project_id": project.id,
                "workspace_id": workspace_id,
                "feedback_id": feedback.id,
                "event_type": "feedback.status_changed",
                "category": "bug",
                "previous_status": previous_status,
                "status": status,
                "delivery_status": "delivered",
                "attempts": 1,
            }),
        )
        .await;
    }

    {
        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].event_type, "feedback.status_changed");
        assert_eq!(requests[1].event_type, "feedback.status_changed");
        assert_ne!(requests[0].delivery_id, requests[1].delivery_id);
        for (request, (previous_status, status)) in requests
            .iter()
            .zip([("new", "in progress"), ("in progress", "resolved")])
        {
            let body: serde_json::Value = serde_json::from_str(&request.body)?;
            assert_eq!(body["id"], format!("evt_{}", request.delivery_id));
            assert_eq!(body["data"]["previous_status"], previous_status);
            assert_eq!(body["data"]["status"], status);
            assert!(!request.body.contains("Private feedback content"));
            assert!(!request.body.contains("visitor@example.test"));
            assert_webhook_signature(request, secret.as_bytes());
        }
    }

    Ok(())
}

#[laravel::test]
async fn feedback_status_change_rolls_back_when_webhook_event_cannot_be_persisted(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project has a workspace");
    let secret = test_webhook_secret();
    let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;
    create!(ProjectWebhook {
        workspace_id: Some(workspace_id),
        project_id: project.id,
        endpoint_url: WEBHOOK_URL,
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    let feedback = create!(Feedback {
        project_id: project.id,
        workspace_id: Some(workspace_id),
        message: "A report",
        status: "new",
    })
    .await?;
    laravel::db::query!("DROP TABLE webhook_deliveries").statement().await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);

    app.patch(format!("{detail_path}/status"))
        .acting_as(&owner)
        .from(&detail_path)
        .form([("status", "resolved")])
        .await
        .assert_status(500);

    app.assert_database_has(
        "feedbacks",
        json!({
            "id": feedback.id,
            "status": "new",
        }),
    )
    .await;
    app.assert_database_count("feedback_status_events", 0).await;

    Ok(())
}
