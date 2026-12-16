#![cfg(feature = "local-demo-seeder-sqlite-tests")]

use app::models::{Feedback, Project};
use laravel::testing::prelude::*;

#[laravel::test]
async fn local_demo_seed_requires_an_owner_before_creating_projects(_app: Application) -> laravel::Result<()> {
    let result = app::seeders::local_demo().await;

    assert!(result.is_err());
    assert_eq!(Project::query().count().await?, 0);
    assert_eq!(Feedback::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn local_demo_seed_creates_repeatable_sample_projects_and_feedback(_app: Application) -> laravel::Result<()> {
    let _owner = app::testing::legacy_owner().await?;

    app::seeders::local_demo().await?;
    assert_eq!(Project::query().count().await?, 2);
    assert_eq!(Feedback::query().count().await?, 6);

    app::seeders::local_demo().await?;
    assert_eq!(Project::query().count().await?, 2);
    assert_eq!(Feedback::query().count().await?, 6);

    Ok(())
}
