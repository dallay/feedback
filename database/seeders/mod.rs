use laravel::config::app::Environment;
use laravel::db::{self, Driver, col, seeder, values};
use std::net::IpAddr;

#[derive(Clone, Copy)]
struct SampleFeedback {
    message: &'static str,
    email: &'static str,
    category: &'static str,
    status: &'static str,
    reproduction_path: Option<&'static str>,
}

struct SampleProject {
    name: &'static str,
    origin: &'static str,
    feedback: &'static [SampleFeedback],
}

const SAMPLE_PROJECTS: &[SampleProject] = &[
    SampleProject {
        name: "Demo Storefront",
        origin: "https://storefront.feedback.test",
        feedback: &[
            SampleFeedback {
                message: "The checkout button is difficult to find on a phone.",
                email: "alex@example.test",
                category: "bug",
                status: "new",
                reproduction_path: Some("/checkout"),
            },
            SampleFeedback {
                message: "Please add an option to save a delivery address.",
                email: "jordan@example.test",
                category: "feature",
                status: "in progress",
                reproduction_path: None,
            },
            SampleFeedback {
                message: "The order confirmation page loaded quickly. Thank you!",
                email: "sam@example.test",
                category: "praise",
                status: "resolved",
                reproduction_path: None,
            },
        ],
    },
    SampleProject {
        name: "Demo Documentation",
        origin: "https://docs.feedback.test",
        feedback: &[
            SampleFeedback {
                message: "Search does not find pages when I use a hyphen.",
                email: "taylor@example.test",
                category: "bug",
                status: "new",
                reproduction_path: Some("/guides/search"),
            },
            SampleFeedback {
                message: "Could you add an example for the webhook signature header?",
                email: "morgan@example.test",
                category: "question",
                status: "in progress",
                reproduction_path: None,
            },
            SampleFeedback {
                message: "The installation guide was easy to follow.",
                email: "casey@example.test",
                category: "praise",
                status: "resolved",
                reproduction_path: None,
            },
        ],
    },
];

#[seeder(without_events)]
pub async fn local_demo() -> laravel::Result<()> {
    ensure_local_demo_database().await?;

    let workspace_id = crate::services::workspaces::legacy_workspace_id().await?;
    let owner_exists = db::table("workspace_memberships")
        .filter(col("workspace_id").eq(workspace_id))
        .filter(col("role").eq("owner"))
        .value::<u64>("user_id")
        .await?
        .is_some();
    if !owner_exists {
        return Err(laravel::Error::new(
            400,
            std::io::Error::other("Run `cargo run -- owner:provision` before seeding local demo data."),
        ));
    }

    let now = laravel::now().timestamp();
    for sample_project in SAMPLE_PROJECTS {
        let project_id = ensure_project(workspace_id, sample_project.name, now).await?;
        db::table("project_origins")
            .insert_or_ignore(values! {
                project_id: project_id,
                origin: sample_project.origin,
                created_at: now,
                updated_at: now,
            })
            .await?;

        for sample_feedback in sample_project.feedback {
            let exists = db::table("feedbacks")
                .filter(col("project_id").eq(project_id))
                .filter(col("message").eq(sample_feedback.message))
                .value::<u64>("id")
                .await?
                .is_some();
            if exists {
                continue;
            }

            let reproduction_path = sample_feedback.reproduction_path;
            db::table("feedbacks")
                .insert(values! {
                    project_id: project_id,
                    workspace_id: workspace_id,
                    message: sample_feedback.message,
                    email: sample_feedback.email,
                    category: sample_feedback.category,
                    status: sample_feedback.status,
                    reproduction_path: reproduction_path,
                    reproduction_app_version: reproduction_path.map(|_| "1.0.0"),
                    reproduction_viewport_width: reproduction_path.map(|_| 390),
                    reproduction_viewport_height: reproduction_path.map(|_| 844),
                    created_at: now,
                    updated_at: now,
                })
                .await?;
        }
    }

    Ok(())
}

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    Ok(())
}

async fn ensure_local_demo_database() -> laravel::Result<()> {
    let environment = &laravel::config().app.env;
    let database_url = std::env::var("DATABASE_URL").ok();
    let write_database_url = std::env::var("DB_WRITE_URL").ok();
    if !is_local_demo_configuration_safe(environment, database_url.as_deref(), write_database_url.as_deref()) {
        return Err(local_demo_target_error());
    }

    let connection = db::default_connection()?;
    let is_postgres = connection.driver() == Driver::Postgres;
    let server_addr = if is_postgres {
        connection
            .query("SELECT inet_server_addr()::text")
            .scalar::<String>()
            .await
            .ok()
            .flatten()
    } else {
        None
    };

    ensure_local_demo_target(
        environment,
        is_postgres,
        database_url.as_deref(),
        write_database_url.as_deref(),
        server_addr.as_deref(),
    )
}

fn ensure_local_demo_target(
    environment: &Environment,
    is_postgres: bool,
    database_url: Option<&str>,
    write_database_url: Option<&str>,
    server_addr: Option<&str>,
) -> laravel::Result<()> {
    if is_local_demo_target(environment, is_postgres, database_url, write_database_url, server_addr) {
        return Ok(());
    }

    Err(local_demo_target_error())
}

fn local_demo_target_error() -> laravel::Error {
    laravel::Error::new(
        403,
        std::io::Error::other(
            "The local_demo seeder requires APP_ENV=local with loopback PostgreSQL; testing requires the documented isolated SQLite database.",
        ),
    )
}

fn is_local_demo_configuration_safe(
    environment: &Environment,
    database_url: Option<&str>,
    write_database_url: Option<&str>,
) -> bool {
    if environment.is_local() {
        return database_url.is_none_or(database_url_uses_loopback_host) && is_local_demo_write_url(write_database_url);
    }

    matches!(environment, Environment::Testing)
        && database_url.is_some_and(is_test_sqlite_database)
        && write_database_url.is_none_or(is_test_sqlite_database)
}

fn is_local_demo_target(
    environment: &Environment,
    is_postgres: bool,
    database_url: Option<&str>,
    write_database_url: Option<&str>,
    server_addr: Option<&str>,
) -> bool {
    if !is_local_demo_configuration_safe(environment, database_url, write_database_url) {
        return false;
    }

    let server_is_loopback = server_addr
        .and_then(|address| address.parse::<IpAddr>().ok())
        .is_some_and(|address| address.is_loopback());
    let configured_host_is_loopback = database_url.is_some_and(database_url_uses_loopback_host);
    let postgres_is_loopback = is_postgres && (server_is_loopback || configured_host_is_loopback);

    if environment.is_local() {
        return postgres_is_loopback;
    }

    matches!(environment, Environment::Testing) && !is_postgres
}

fn is_local_demo_write_url(database_url: Option<&str>) -> bool {
    database_url.is_none_or(database_url_uses_loopback_host)
}

fn database_url_uses_loopback_host(database_url: &str) -> bool {
    let Some((scheme, location)) = database_url.split_once("://") else {
        return false;
    };
    if !matches!(scheme, "postgres" | "postgresql") {
        return false;
    }

    let authority = location.split(['/', '?', '#']).next().unwrap_or_default();
    let host_and_port = authority.rsplit('@').next().unwrap_or_default();
    let host = if let Some(bracketed_host) = host_and_port.strip_prefix('[') {
        bracketed_host.split_once(']').map(|(host, _)| host)
    } else {
        Some(host_and_port.split(':').next().unwrap_or_default())
    };

    host.and_then(|host| host.parse::<IpAddr>().ok())
        .is_some_and(|address| address.is_loopback())
}

fn is_test_sqlite_database(database_url: &str) -> bool {
    database_url.split_once('?').map_or(database_url, |(url, _)| url) == "sqlite://storage/app/test.sqlite"
}

async fn ensure_project(workspace_id: u64, name: &str, now: laravel::time::Timestamp) -> laravel::Result<u64> {
    if let Some(id) = db::table("projects")
        .filter(col("workspace_id").eq(workspace_id))
        .filter(col("name").eq(name))
        .value::<u64>("id")
        .await?
    {
        return Ok(id);
    }

    db::table("projects")
        .insert(values! {
            workspace_id: workspace_id,
            name: name,
            created_at: now,
            updated_at: now,
        })
        .await?;

    db::table("projects")
        .filter(col("workspace_id").eq(workspace_id))
        .filter(col("name").eq(name))
        .value::<u64>("id")
        .await?
        .ok_or_else(|| laravel::Error::new(500, std::io::Error::other("Could not find the seeded project.")))
}

#[cfg(test)]
mod tests {
    use super::{
        ensure_local_demo_target, is_local_demo_configuration_safe, is_local_demo_target, is_local_demo_write_url,
    };
    use laravel::config::app::Environment;
    use laravel::http::StatusCode;

    #[test]
    fn local_demo_seed_requires_a_local_loopback_postgres_database() {
        assert!(is_local_demo_target(
            &Environment::Local,
            true,
            None,
            None,
            Some("127.0.0.1"),
        ));
        assert!(is_local_demo_target(&Environment::Local, true, None, None, Some("::1"),));
        assert!(!is_local_demo_target(
            &Environment::Production,
            true,
            None,
            None,
            Some("127.0.0.1"),
        ));
        assert!(!is_local_demo_target(
            &Environment::Local,
            true,
            None,
            None,
            Some("203.0.113.8"),
        ));
        assert!(is_local_demo_target(
            &Environment::Testing,
            false,
            Some("sqlite://storage/app/test.sqlite?mode=rwc"),
            None,
            None,
        ));
        assert!(!is_local_demo_target(
            &Environment::Testing,
            false,
            Some("sqlite://storage/app/production.sqlite?mode=rwc"),
            None,
            None,
        ));
    }

    #[test]
    fn local_demo_seed_accepts_loopback_database_url_for_container_postgres() {
        assert!(is_local_demo_target(
            &Environment::Local,
            true,
            Some("postgres://postgres@127.0.0.1:5432/feedback"),
            None,
            Some("172.20.0.2"),
        ));
        assert!(is_local_demo_target(
            &Environment::Local,
            true,
            Some("postgres://postgres@[::1]:5432/feedback"),
            None,
            Some("172.20.0.2"),
        ));
        assert!(!is_local_demo_target(
            &Environment::Local,
            true,
            Some("postgres://postgres@db.example.test:5432/feedback"),
            None,
            Some("172.20.0.2"),
        ));
    }

    #[test]
    fn local_demo_seed_rejects_postgres_when_testing() {
        assert!(!is_local_demo_target(
            &Environment::Testing,
            true,
            Some("postgres://postgres:postgres@127.0.0.1:5432/feedback_test"),
            None,
            Some("172.20.0.2"),
        ));
        assert!(!is_local_demo_target(
            &Environment::Testing,
            true,
            Some("sqlite://storage/app/test.sqlite?mode=rwc"),
            Some("postgres://postgres:postgres@127.0.0.1:5432/feedback_test"),
            Some("127.0.0.1"),
        ));
        assert!(!is_local_demo_target(
            &Environment::Testing,
            false,
            Some("sqlite://storage/app/test.sqlite?mode=rwc"),
            Some("postgres://postgres:postgres@127.0.0.1:5432/feedback_test"),
            None,
        ));
        assert!(!is_local_demo_target(
            &Environment::Testing,
            true,
            Some("postgres://postgres:postgres@127.0.0.1:5432/feedback"),
            None,
            Some("172.20.0.2"),
        ));
        assert!(!is_local_demo_target(
            &Environment::Testing,
            true,
            Some("postgres://postgres:postgres@db.example.test:5432/feedback_test"),
            None,
            Some("172.20.0.2"),
        ));
    }

    #[test]
    fn local_demo_seed_rejects_a_remote_write_database_url() {
        assert!(!is_local_demo_configuration_safe(
            &Environment::Local,
            Some("postgres://postgres@127.0.0.1:5432/feedback"),
            Some("postgres://postgres@db.example.test:5432/feedback"),
        ));
        assert!(!is_local_demo_configuration_safe(
            &Environment::Local,
            Some("postgres://postgres@db.example.test:5432/feedback"),
            None,
        ));
        assert!(!is_local_demo_configuration_safe(
            &Environment::Testing,
            Some("sqlite://storage/app/test.sqlite?mode=rwc"),
            Some("postgres://postgres@127.0.0.1:5432/feedback_test"),
        ));
        assert!(is_local_demo_configuration_safe(
            &Environment::Testing,
            Some("sqlite://storage/app/test.sqlite?mode=rwc"),
            Some("sqlite://storage/app/test.sqlite?mode=rwc"),
        ));
        let result = ensure_local_demo_target(
            &Environment::Local,
            true,
            Some("postgres://postgres@127.0.0.1:5432/feedback"),
            Some("postgres://postgres@db.example.test:5432/feedback"),
            Some("127.0.0.1"),
        );
        assert!(result.is_err_and(|error| error.status() == StatusCode::FORBIDDEN));
        assert!(!is_local_demo_target(
            &Environment::Local,
            true,
            Some("postgres://postgres@127.0.0.1:5432/feedback"),
            Some("postgres://postgres@db.example.test:5432/feedback"),
            Some("127.0.0.1"),
        ));
        assert!(is_local_demo_target(
            &Environment::Local,
            true,
            Some("postgres://postgres@127.0.0.1:5432/feedback"),
            Some("postgres://postgres@127.0.0.1:5432/feedback"),
            Some("127.0.0.1"),
        ));
        assert!(is_local_demo_write_url(None));
    }
}
