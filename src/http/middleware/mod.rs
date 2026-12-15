pub(crate) mod observability;

mod handle_inertia_requests;

use laravel::config::Section;
use laravel::http::{
    IntoResponse, Json, Method, Middleware, Next, NoContent, Request, Response, StatusCode, middleware,
};
use laravel::rate_limit::{self, Limit};
use serde_json::json;

use crate::services::widget_scope::WidgetScope;

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

pub struct FeedbackOrigin;

impl Middleware for FeedbackOrigin {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        let project_id = request
            .path()
            .rsplit('/')
            .next()
            .and_then(|value| value.parse::<u64>().ok());
        let Some(project_id) = project_id else {
            return Ok(Json(json!({ "error": "Origin not allowed." })).with_status(StatusCode::FORBIDDEN));
        };
        let Some(origin) = request.header("origin").map(str::to_owned) else {
            return Ok(Json(json!({ "error": "Origin not allowed." })).with_status(StatusCode::FORBIDDEN));
        };
        let Some(scope) = WidgetScope::resolve(project_id, &origin).await? else {
            return Ok(Json(json!({ "error": "Origin not allowed." })).with_status(StatusCode::FORBIDDEN));
        };
        let workspace_id = scope.workspace_id;

        if request.method() == Method::OPTIONS {
            if request.header("access-control-request-method") != Some("POST") {
                return Ok(
                    Json(json!({ "error": "Preflight request not allowed." })).with_status(StatusCode::FORBIDDEN)
                );
            }

            return Ok(NoContent
                .with_header("access-control-allow-origin", origin.as_str())
                .with_header("access-control-allow-methods", "POST, OPTIONS")
                .with_header("access-control-allow-headers", "content-type")
                .with_header("access-control-max-age", "600")
                .with_header("vary", "Origin"));
        }

        let is_widget_presence = request.path().starts_with("/api/widget-presence/");
        let (key, limit, error_message) = if is_widget_presence {
            (
                format!("widget-presence:{workspace_id}:{project_id}:{origin}"),
                60,
                "Too many widget checks.",
            )
        } else {
            (
                format!("feedback:{workspace_id}:{project_id}:{}", request.ip()),
                5,
                "Too many submissions.",
            )
        };

        if rate_limit::attempt(&key, Limit::per_minute(limit)).await?.is_err() {
            return Ok(Json(json!({ "error": error_message }))
                .with_status(StatusCode::TOO_MANY_REQUESTS)
                .with_header("access-control-allow-origin", origin.as_str())
                .with_header("vary", "Origin"));
        }

        request.extensions_mut().insert(scope);
        Ok(next
            .run(request)
            .await
            .with_header("access-control-allow-origin", origin.as_str())
            .with_header("vary", "Origin"))
    }
}

#[derive(Clone, Section)]
pub(crate) struct FeedbackSecurityConfig {
    #[env("WEBMCP_ORIGIN_TRIAL_TOKEN", default = "")]
    origin_trial_token: String,
}

#[derive(Clone)]
pub struct FeedbackSecurityHeaders {
    origin_trial_token: Option<String>,
}

impl FeedbackSecurityHeaders {
    pub(crate) fn configured(config: &FeedbackSecurityConfig) -> Self {
        let origin_trial_token = (!config.origin_trial_token.is_empty()).then(|| config.origin_trial_token.clone());

        Self { origin_trial_token }
    }
}

impl Middleware for FeedbackSecurityHeaders {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let is_embed = request.path().starts_with("/embed/");
        let response = next.run(request).await.with_header("x-content-type-options", "nosniff");
        let is_html = response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|content_type| content_type.starts_with("text/html"));
        let response = match (self.origin_trial_token.as_deref(), is_html) {
            (Some(token), true) => response.with_header("origin-trial", token),
            _ => response,
        };

        if is_embed {
            Ok(response)
        } else {
            Ok(response.with_header("x-frame-options", "SAMEORIGIN"))
        }
    }
}
