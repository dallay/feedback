#[cfg(debug_assertions)]
mod ci_seed {
    use laravel::console::{Console, command};
    use laravel::model::create;

    use crate::models::{Project, ProjectOrigin, User};

    #[command("ci:seed-widget")]
    pub async fn seed_widget_e2e(console: &mut Console) -> laravel::Result<u8> {
        if std::env::var("APP_ENV").ok().as_deref() != Some("testing") {
            console.error("Set APP_ENV=testing to create synthetic browser-test data.");
            return Ok(1);
        }

        if User::query().count().await? > 0 {
            console.error("The browser-test database already has an owner.");
            return Ok(1);
        }

        create!(User {
            name: "CI owner",
            email: "ci-owner@example.com",
            password: "ci-e2e-password",
        })
        .await?;

        let project = create!(Project {
            name: "CI widget smoke test",
        })
        .await?;

        create!(ProjectOrigin {
            project_id: project.id,
            origin: "http://127.0.0.1:4173",
        })
        .await?;

        println!("{}", project.id);

        Ok(0)
    }
}
mod inspire;
mod provision_owner;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
}
