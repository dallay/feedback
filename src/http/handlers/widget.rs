use laravel::http::{IntoResponse, Json, NoContent, Request, Response, StatusCode, UploadedFile};
use laravel::inertia::{self, props};
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::feedback::application::submit_feedback::{SubmitFeedbackError, submit_feedback};
use crate::feedback::application::widget_configuration::{load_widget, record_widget_presence};
use crate::feedback::domain::attachment::{AttachmentError, MAX_SCREENSHOT_BYTES, SanitizedScreenshot};
use crate::feedback::domain::reproduction_context::{ReproductionContext, Viewport};
use crate::feedback::domain::submission::{InvalidSubmission, Submission};
use crate::feedback::infrastructure::laravel_feedback_intake::LaravelFeedbackIntake;
use crate::feedback::infrastructure::laravel_widget_configuration::{
    LaravelWidgetConfiguration, LaravelWidgetPresence,
};
use crate::feedback::infrastructure::widget_verification::{self, VerificationError};
use crate::services::widget_scope::WidgetScope;

#[laravel::input]
#[validate(anyone)]
pub struct SubmitFeedback {
    #[validate(required, max_length(2000))]
    pub message: String,
    pub category: Option<String>,
    #[validate(email, max_length(254))]
    pub email: Option<String>,
    pub reply_consent: Option<bool>,
    pub turnstile_token: Option<String>,
    pub reproduction_context: Option<ReproductionContextInput>,
    pub screenshot: Option<UploadedFile>,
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
    let widget = load_widget(&LaravelWidgetConfiguration, project_id).await?;
    let frame_ancestors = widget.frame_ancestors();
    let turnstile_site_key = widget_verification::site_key().map_err(|_| laravel::abort(503))?;

    Ok(inertia::render(
        "Widget",
        props! {
            projectId => widget.project_id,
            allowedOrigins => widget.allowed_origins,
            appearance => widget.appearance,
            turnstileSiteKey => turnstile_site_key,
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
    record_widget_presence(&LaravelWidgetPresence { scope, origin }).await?;
    Ok(NoContent)
}

pub async fn submit(Params(project_id): Params<u64>, input: ValidRequest<SubmitFeedback>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let scope = WidgetScope::from_request(&request, project_id)?;
    let origin = request.header("origin").ok_or_else(|| laravel::abort(403))?;
    if let Err(error) = widget_verification::verify(form.turnstile_token.as_deref()).await {
        let status = match error {
            VerificationError::Rejected => StatusCode::UNPROCESSABLE_ENTITY,
            VerificationError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        return Ok(Json(json!({
            "errors": { "turnstile_token": ["Verification could not be completed."] },
        }))
        .with_status(status));
    }
    let screenshot = match form.screenshot {
        Some(file) => {
            if form.category.as_deref() != Some("bug") {
                laravel::validation::invalid!(screenshot => "Screenshots can only be attached to bug reports.");
            }
            if file.size() > MAX_SCREENSHOT_BYTES as u64 {
                laravel::validation::invalid!(screenshot => "Screenshots must be 5 MiB or smaller.");
            }
            let bytes = file.bytes().await.map_err(|_| laravel::abort(500))?;
            match SanitizedScreenshot::validate_and_strip(&bytes, file.client_content_type(), Some(file.client_name()))
            {
                Ok(sanitized) => Some(sanitized),
                Err(AttachmentError::TooLarge) => {
                    laravel::validation::invalid!(screenshot => "Screenshots must be 5 MiB or smaller.");
                }
                Err(
                    AttachmentError::Empty
                    | AttachmentError::UnsupportedType
                    | AttachmentError::SpoofedType
                    | AttachmentError::InvalidImage,
                ) => {
                    laravel::validation::invalid!(screenshot => "Upload a valid PNG, JPEG, or WebP screenshot.");
                }
            }
        }
        None => None,
    };

    let submission = Submission {
        message: form.message,
        category: form.category,
        email: form.email,
        reply_consent: form.reply_consent == Some(true),
        reproduction_context: form.reproduction_context.map(Into::into),
        screenshot,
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
        Err(SubmitFeedbackError::Invalid(InvalidSubmission::Screenshot)) => {
            laravel::validation::invalid!(screenshot => "Screenshots can only be attached to bug reports.");
        }
        Err(SubmitFeedbackError::Store(error)) => return Err(error),
    }

    Ok(Json(json!({ "message": "Feedback received." })).with_status(StatusCode::CREATED))
}

pub async fn preflight() -> NoContent {
    NoContent
}
