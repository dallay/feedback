use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use url::Url;

use crate::models::{Feedback, Project, ProjectOrigin};

#[laravel::input(fills = Project)]
#[validate(authenticated)]
pub struct StoreProject {
    #[validate(required, max_length(120))]
    pub name: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreOrigin {
    #[validate(required, max_length(512))]
    pub origin: String,
}

pub async fn index() -> laravel::Result<Page> {
    let projects = Project::query().order_by(Project::created_at.desc()).get().await?;

    Ok(inertia::render("Projects/Index", props! { projects }))
}

pub async fn store(Valid(form): Valid<StoreProject>) -> laravel::Result<Redirect> {
    create!(Project { ..form }).await?;

    Ok(Redirect::to("/projects"))
}

pub async fn show(Params(project_id): Params<u64>) -> laravel::Result<Page> {
    let project = Project::find_or_fail(project_id).await?;
    let origins = ProjectOrigin::query()
        .filter(ProjectOrigin::project_id.eq(project.id))
        .order_by(ProjectOrigin::origin.asc())
        .get()
        .await?;
    let messages = Feedback::query()
        .filter(Feedback::project_id.eq(project.id))
        .order_by(Feedback::created_at.desc())
        .get()
        .await?;

    Ok(inertia::render("Projects/Show", props! { project, origins, messages }))
}

pub async fn store_origin(
    Params(project_id): Params<u64>,
    Valid(form): Valid<StoreOrigin>,
) -> laravel::Result<Redirect> {
    let project = Project::find_or_fail(project_id).await?;
    let Some(origin) = exact_http_origin(&form.origin) else {
        laravel::validation::invalid!(origin => "Enter an exact HTTP or HTTPS origin without a path.");
    };

    let existing = ProjectOrigin::first_where(
        ProjectOrigin::project_id.eq(project.id) & ProjectOrigin::origin.eq(origin.as_str()),
    )
    .await?;

    if existing.is_none() {
        create!(ProjectOrigin {
            project_id: project.id,
            origin: &origin,
        })
        .await?;
    }

    Ok(Redirect::to(format!("/projects/{}", project.id)))
}

pub async fn destroy_origin(Params((project_id, origin_id)): Params<(u64, u64)>) -> laravel::Result<Redirect> {
    let project = Project::find_or_fail(project_id).await?;
    let origin = ProjectOrigin::find_or_fail(origin_id).await?;

    if origin.project_id != project.id {
        return Err(laravel::abort(404));
    }

    origin.delete().await?;

    Ok(Redirect::to(format!("/projects/{}", project.id)))
}

fn exact_http_origin(value: &str) -> Option<String> {
    let url = Url::parse(value).ok()?;

    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || url.host_str().is_some_and(|host| host.contains('*'))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }

    let origin = url.origin().ascii_serialization();
    (origin == value).then_some(origin)
}
