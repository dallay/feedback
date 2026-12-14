use app::models::{Feedback, ProjectWebhook};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn status_change_webhooks_are_throttled_per_authenticated_user(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let workspace_id = project.workspace_id.expect("legacy project has a workspace");
    let feedback = create!(Feedback {
        project_id: project.id,
        message: "Please add dark mode.",
        category: None,
        email: None,
        status: "new",
    })
    .await?;
    let secret_ciphertext = laravel::crypt::encrypt_string("whsec_test")?;
    create!(ProjectWebhook {
        workspace_id: Some(workspace_id),
        project_id: project.id,
        endpoint_url: "https://hooks.example.test/events",
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    let queue = laravel::queue::fake();
    let status_path = format!("/projects/{}/feedback/{}/status", project.id, feedback.id);

    app.freeze_time();
    app.patch(&status_path)
        .acting_as(&owner)
        .from("/dashboard")
        .form([("status", "in progress")])
        .await
        .assert_redirect();

    for _ in 1..60 {
        app.patch(&status_path)
            .acting_as(&owner)
            .from("/dashboard")
            .form([("status", "in progress")])
            .await
            .assert_redirect();
    }

    let response = app
        .patch(&status_path)
        .acting_as(&owner)
        .from("/dashboard")
        .form([("status", "resolved")])
        .await;

    response.assert_status(429);
    app.assert_database_count("feedback_status_events", 1).await;
    app.assert_database_count("webhook_deliveries", 1).await;
    app.assert_database_has("feedbacks", json!({ "id": feedback.id, "status": "in progress" }))
        .await;
    queue.assert_pushed_times::<app::jobs::SendWebhookDelivery>(1);

    Ok(())
}
