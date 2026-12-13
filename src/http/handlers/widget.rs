use laravel::db::{self, values};
use laravel::http::{IntoResponse, Json, NoContent, Request, Response, StatusCode};
use laravel::inertia::{self, props};
use laravel::model::{create, update};
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::feedback::domain::reproduction_context::{ReproductionContext, Viewport};
use crate::feedback::infrastructure::postgres_workspace;
use crate::jobs::SendWebhookDelivery;
use crate::models::{Feedback, Project, ProjectOrigin};
use crate::services::widget_scope::{WidgetScope, with_public_project};
use crate::webhooks::laravel_adapter::active_project_webhook_id;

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

    let reproduction_context = form.reproduction_context.map(ReproductionContext::from);
    if reproduction_context
        .as_ref()
        .is_some_and(|context| form.category.as_deref() != Some("bug") || !context.is_valid())
    {
        laravel::validation::invalid!(reproduction_context => "Choose a safe reproduction context for a bug report.");
    }

    let reply_consent_at = if form.reply_consent == Some(true) {
        Some(laravel::now())
    } else {
        None
    };
    let reproduction_context = reproduction_context.filter(|context| !context.is_empty());
    let delivery_job = postgres_workspace::transaction(scope.workspace_id, async || {
        scope.lock(origin).await?;
        let feedback = create!(Feedback {
            project_id: scope.project_id,
            workspace_id: Some(scope.workspace_id),
            message: &form.message,
            category: form.category,
            email: form.email.filter(|email| !email.is_empty()),
            reply_consent_at,
            reproduction_path: reproduction_context
                .as_ref()
                .and_then(|context| context.page_path.clone()),
            reproduction_app_version: reproduction_context
                .as_ref()
                .and_then(|context| context.app_version.clone()),
            reproduction_viewport_width: reproduction_context
                .as_ref()
                .and_then(|context| context.viewport.as_ref())
                .map(|viewport| i32::from(viewport.width)),
            reproduction_viewport_height: reproduction_context
                .as_ref()
                .and_then(|context| context.viewport.as_ref())
                .map(|viewport| i32::from(viewport.height)),
            status: "new",
        })
        .await?;

        if let Some(project_webhook_id) = active_project_webhook_id(scope.project_id, scope.workspace_id).await? {
            let now = laravel::now();
            let delivery_id = db::table("webhook_deliveries")
                .insert_get_id(
                    values! {
                        workspace_id: scope.workspace_id,
                        project_webhook_id: project_webhook_id,
                        project_id: scope.project_id,
                        feedback_id: feedback.id,
                        event_type: "feedback.submitted",
                        category: feedback.category,
                        previous_status: None::<String>,
                        status: feedback.status.as_str(),
                        delivery_status: "queued",
                        attempts: 0,
                        failure_detail: None::<String>,
                        delivery_started_at: None::<laravel::time::Timestamp>,
                        delivered_at: None::<laravel::time::Timestamp>,
                        created_at: now.clone(),
                        updated_at: now,
                    },
                    "id",
                )
                .await?;
            let webhook_delivery_id = u64::try_from(delivery_id).map_err(|_| laravel::abort(500))?;
            return Ok(Some(SendWebhookDelivery {
                webhook_delivery_id,
                workspace_id: Some(scope.workspace_id),
            }));
        }
        Ok(None)
    })
    .await?;
    if let Some(job) = delivery_job {
        job.dispatch().await?;
    }

    Ok(Json(json!({ "message": "Feedback received." })).with_status(StatusCode::CREATED))
}

fn is_feedback_category(category: &str) -> bool {
    matches!(category, "bug" | "feature" | "question" | "praise")
}

pub async fn preflight() -> NoContent {
    NoContent
}
