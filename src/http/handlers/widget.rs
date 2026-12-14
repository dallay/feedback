use laravel::http::{IntoResponse, Json, NoContent, Request, Response, StatusCode};
use laravel::inertia::{self, props};
use laravel::model::update;
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::feedback::application::submit_feedback::{SubmitFeedbackError, submit_feedback};
use crate::feedback::domain::reproduction_context::{ReproductionContext, Viewport};
use crate::feedback::domain::submission::{InvalidSubmission, Submission};
use crate::feedback::infrastructure::laravel_feedback_intake::LaravelFeedbackIntake;
use crate::feedback::infrastructure::postgres_workspace;
use crate::models::{Project, ProjectOrigin};
use crate::services::widget_scope::{WidgetScope, with_public_project};

#[laravel::input]
#[validate(anyone)]
pub struct SubmitFeedback {
    #[validate(required, max_length(2000))]
    pub message: String,
    pub category: Option<String>,
    #[validate(email, max_length(254))]
    pub email: Option<String>,
    pub reply_consent: Option<bool>,
    pub reproduction_context: Option<ReproductionContextInput>,
}

#[laravel::input]
#[validate(anyone)]
pub struct ReproductionContextInput {
    pub page_path: Option<String>,
    pub app_version: Option<String>,
    pub viewport: Option<ViewportInput>,
}

#[laravel::input]
#[validate(anyone)]
pub struct ViewportInput {
    pub width: u16,
    pub height: u16,
}

impl From<ReproductionContextInput> for ReproductionContext {
    fn from(input: ReproductionContextInput) -> Self {
        Self {
            page_path: input.page_path,
            app_version: input.app_version,
            viewport: input.viewport.map(|viewport| Viewport {
                width: viewport.width,
                height: viewport.height,
            }),
        }
    }
}

pub async fn embed(Params(project_id): Params<u64>) -> laravel::Result<Response> {
    let (project, allowed_origins) = with_public_project(project_id, async || {
        let project = Project::first_where(Project::id.eq(project_id) & Project::workspace_id.is_not_null())
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        let origins = ProjectOrigin::query()
            .filter(ProjectOrigin::project_id.eq(project.id))
            .order_by(ProjectOrigin::origin.asc())
            .get()
            .await?;
        Ok((
            project,
            origins.into_iter().map(|origin| origin.origin).collect::<Vec<_>>(),
        ))
    })
    .await?;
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
    let scope = WidgetScope::from_request(&request, project_id)?;
    let origin = request.header("origin").ok_or_else(|| laravel::abort(403))?;
    postgres_workspace::transaction(scope.workspace_id, async || {
        scope.lock(origin).await?;
        let mut project_origin = ProjectOrigin::find_or_fail(scope.origin_id).await?;
        update!(project_origin {
            last_seen_at: laravel::now()
        })
        .await?;
        Ok(NoContent)
    })
    .await
}

pub async fn submit(Params(project_id): Params<u64>, input: ValidRequest<SubmitFeedback>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let scope = WidgetScope::from_request(&request, project_id)?;
    let origin = request.header("origin").ok_or_else(|| laravel::abort(403))?;
    let submission = Submission {
        message: form.message,
        category: form.category,
        email: form.email,
        reply_consent: form.reply_consent == Some(true),
        reproduction_context: form.reproduction_context.map(Into::into),
    };

    match submit_feedback(&LaravelFeedbackIntake { scope, origin }, submission).await {
        Ok(()) => {}
        Err(SubmitFeedbackError::Invalid(InvalidSubmission::Category)) => {
            laravel::validation::invalid!(category => "Choose a supported feedback category.");
        }
        Err(SubmitFeedbackError::Invalid(InvalidSubmission::MissingReplyEmail)) => {
            laravel::validation::invalid!(email => "Provide a valid email address to request a reply.");
        }
        Err(SubmitFeedbackError::Invalid(InvalidSubmission::ReproductionContext)) => {
            laravel::validation::invalid!(reproduction_context => "Choose a safe reproduction context for a bug report.");
        }
        Err(SubmitFeedbackError::Store(error)) => return Err(error),
    }

    Ok(Json(json!({ "message": "Feedback received." })).with_status(StatusCode::CREATED))
}

pub async fn preflight() -> NoContent {
    NoContent
}
