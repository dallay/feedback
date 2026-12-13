use laravel::http::{IntoResponse, Json, NoContent, Request, Response, StatusCode};
use laravel::inertia::{self, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::routing::Params;
use serde_json::json;

use crate::models::{Feedback, Project, ProjectOrigin};

#[laravel::input]
#[validate(anyone)]
pub struct SubmitFeedback {
    #[validate(required, max_length(2000))]
    pub message: String,
    pub category: Option<String>,
    #[validate(email, max_length(254))]
    pub email: Option<String>,
    pub reply_consent: Option<bool>,
}

pub async fn embed(Params(project_id): Params<u64>) -> laravel::Result<Response> {
    let project = Project::find_or_fail(project_id).await?;
    let origins = ProjectOrigin::query()
        .filter(ProjectOrigin::project_id.eq(project.id))
        .order_by(ProjectOrigin::origin.asc())
        .get()
        .await?;
    let allowed_origins = origins.iter().map(|origin| origin.origin.clone()).collect::<Vec<_>>();
    let ancestors = allowed_origins.iter().map(String::as_str).collect::<Vec<_>>();
    let frame_ancestors = if ancestors.is_empty() {
        "frame-ancestors 'none'".to_owned()
    } else {
        format!("frame-ancestors {}", ancestors.join(" "))
    };

    Ok(inertia::render(
        "Widget",
        props! {
            projectId => project.id,
            allowedOrigins => allowed_origins,
            appearance => json!({
                "button_label_en": project.button_label_en,
                "button_label_es": project.button_label_es,
                "button_background_color": project.button_background_color,
                "button_text_color": project.button_text_color,
                "button_radius": project.button_radius,
                "button_position": project.button_position,
                "panel_background_color": project.panel_background_color,
                "panel_text_color": project.panel_text_color,
                "panel_accent_color": project.panel_accent_color,
                "panel_width": project.panel_width,
            }),
        },
    )
    .with_header("content-security-policy", frame_ancestors)
    .with_header("x-content-type-options", "nosniff")
    .with_header("cache-control", "no-store")
    .into_response())
}

pub async fn loader() -> Response {
    include_str!("../../../public/feedback-loader.js")
        .with_header("content-type", "text/javascript; charset=utf-8")
        .with_header("cache-control", "public, max-age=300")
}

pub async fn record_presence(Params(project_id): Params<u64>, request: Request) -> laravel::Result<NoContent> {
    let Some(origin) = request.header("origin").map(str::to_owned) else {
        return Err(laravel::abort(403));
    };
    let Some(mut project_origin) = ProjectOrigin::first_where(
        ProjectOrigin::project_id.eq(project_id) & ProjectOrigin::origin.eq(origin.as_str()),
    )
    .await?
    else {
        return Err(laravel::abort(403));
    };

    let last_seen_at = laravel::now();
    update!(project_origin {
        last_seen_at: &last_seen_at
    })
    .await?;

    Ok(NoContent)
}

pub async fn submit(Params(project_id): Params<u64>, Valid(form): Valid<SubmitFeedback>) -> laravel::Result<Response> {
    if form
        .category
        .as_deref()
        .is_some_and(|category| !is_feedback_category(category))
    {
        laravel::validation::invalid!(category => "Choose a supported feedback category.");
    }

    if form.reply_consent == Some(true) && form.email.as_deref().is_none_or(str::is_empty) {
        laravel::validation::invalid!(email => "Provide a valid email address to request a reply.");
    }

    Project::find_or_fail(project_id).await?;
    let reply_consent_at = if form.reply_consent == Some(true) {
        Some(laravel::now())
    } else {
        None
    };
    create!(Feedback {
        project_id,
        message: &form.message,
        category: form.category,
        email: form.email.filter(|email| !email.is_empty()),
        reply_consent_at,
        status: "new",
    })
    .await?;

    Ok(Json(json!({ "message": "Feedback received." })).with_status(StatusCode::CREATED))
}

fn is_feedback_category(category: &str) -> bool {
    matches!(category, "bug" | "feature" | "question" | "praise")
}

pub async fn preflight() -> NoContent {
    NoContent
}
