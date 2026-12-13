use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("MAIL_FROM_ADDRESS", "feedback@example.test"),
            ("MAIL_FROM_NAME", "Feedback Test"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}

/// Create a synthetic legacy owner with the same membership as a provisioned account.
pub async fn legacy_owner() -> laravel::Result<crate::models::User> {
    let user = crate::models::User::factory().create().await?;
    crate::services::workspaces::grant_legacy_owner(user.id).await?;
    Ok(user)
}

/// Return a synthetic project in the legacy workspace for private-route integration tests.
pub async fn legacy_project() -> laravel::Result<crate::models::Project> {
    let workspace_id = crate::services::workspaces::legacy_workspace_id().await?;
    crate::models::Project::factory()
        .state(move |project, _| project.workspace_id(Some(workspace_id)))
        .create()
        .await
}
