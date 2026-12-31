use std::path::Path;
use std::sync::{Arc, LazyLock};

use laravel::http::{IntoResponse, Json, NoContent, Request, Response, StatusCode, UploadedFile};
use laravel::inertia::{self, props};
use laravel::routing::Params;
use laravel::validation::ValidRequest;
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

const MAX_CONCURRENT_IMAGE_DECODES: usize = 4;
static IMAGE_DECODE_SEMAPHORE: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(MAX_CONCURRENT_IMAGE_DECODES)));

fn spawn_bounded_blocking<T, F>(semaphore: &Arc<Semaphore>, work: F) -> Result<tokio::task::JoinHandle<T>, ()>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let permit = Arc::clone(semaphore).try_acquire_owned().map_err(|_| ())?;
    Ok(tokio::task::spawn_blocking(move || {
        // Hold the owned permit for the full lifetime of the blocking decoder so
        // dropping/cancelling the outer async request future never frees a slot early.
        let _permit = permit;
        work()
    }))
}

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

const CONFIG_CACHE_CONTROL: &str = "public, max-age=60, stale-while-revalidate=300";
const LOADER_CACHE_CONTROL: &str = "public, max-age=300, stale-while-revalidate=600";
const MINIFIED_LOADER_PATH: &str = "public/build/feedback-loader.min.js";
const FALLBACK_LOADER_JS: &str = include_str!("../../../public/feedback-loader.js");

fn weak_etag(parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
        hasher.update([0u8]);
    }
    let digest = hex::encode(hasher.finalize());
    format!("W/\"{}\"", &digest[..16])
}

fn if_none_match_matches(request: &Request, etag: &str) -> bool {
    let Some(header) = request.header("if-none-match") else {
        return false;
    };
    let normalized_etag = etag.strip_prefix("W/").unwrap_or(etag);
    header.split(',').map(str::trim).any(|candidate| {
        candidate == "*" || candidate == etag || candidate.strip_prefix("W/").unwrap_or(candidate) == normalized_etag
    })
}

async fn load_loader_script() -> String {
    tokio::fs::read_to_string(Path::new(MINIFIED_LOADER_PATH))
        .await
        .ok()
        .filter(|content| !content.is_empty())
        .unwrap_or_else(|| FALLBACK_LOADER_JS.to_owned())
}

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
    let attachments_enabled = crate::config::attachments::enabled();

    Ok(inertia::render(
        "Widget",
        props! {
            projectId => widget.project_id,
            allowedOrigins => widget.allowed_origins,
            appearance => widget.appearance,
            turnstileSiteKey => turnstile_site_key,
            attachmentsEnabled => attachments_enabled,
        },
    )
    .with_header("content-security-policy", frame_ancestors)
    .with_header("x-content-type-options", "nosniff")
    .with_header("cache-control", "no-store")
    .into_response())
}

pub async fn config(Params(project_id): Params<u64>, request: Request) -> laravel::Result<Response> {
    let widget = load_widget(&LaravelWidgetConfiguration, project_id).await?;
    let payload = json!({ "appearance": widget.appearance });
    let payload_bytes = serde_json::to_vec(&payload).unwrap_or_default();
    let etag = weak_etag(&[&payload_bytes]);

    if if_none_match_matches(&request, &etag) {
        return Ok(StatusCode::NOT_MODIFIED
            .into_response()
            .with_header("access-control-allow-origin", "*")
            .with_header("x-content-type-options", "nosniff")
            .with_header("cache-control", CONFIG_CACHE_CONTROL)
            .with_header("etag", etag));
    }

    Ok(Json(payload)
        .with_header("access-control-allow-origin", "*")
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", CONFIG_CACHE_CONTROL)
        .with_header("etag", etag))
}

pub async fn loader(request: Request) -> Response {
    let script = load_loader_script().await;
    let etag = weak_etag(&[script.as_bytes()]);

    if if_none_match_matches(&request, &etag) {
        return StatusCode::NOT_MODIFIED
            .into_response()
            .with_header("x-content-type-options", "nosniff")
            .with_header("cache-control", LOADER_CACHE_CONTROL)
            .with_header("etag", etag);
    }

    script
        .with_header("content-type", "text/javascript; charset=utf-8")
        .with_header("cache-control", LOADER_CACHE_CONTROL)
        .with_header("etag", etag)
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
            if !crate::config::attachments::enabled() {
                return Err(laravel::abort(503));
            }
            if form.category.as_deref() != Some("bug") {
                laravel::validation::invalid!(screenshot => "Screenshots can only be attached to bug reports.");
            }
            if file.size() > MAX_SCREENSHOT_BYTES as u64 {
                laravel::validation::invalid!(screenshot => "Screenshots must be 5 MiB or smaller.");
            }
            let bytes = file.bytes().await.map_err(|_| laravel::abort(500))?;
            let client_mime = file.client_content_type().map(str::to_owned);
            let client_name = file.client_name().to_owned();
            let sanitized = spawn_bounded_blocking(&IMAGE_DECODE_SEMAPHORE, move || {
                SanitizedScreenshot::validate_and_strip(&bytes, client_mime.as_deref(), Some(client_name.as_str()))
            })
            .map_err(|()| laravel::abort(503))?
            .await
            .map_err(|_| laravel::abort(500))?;
            match sanitized {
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};
    use std::time::Duration;

    use tokio::sync::Semaphore;

    use super::{MAX_CONCURRENT_IMAGE_DECODES, spawn_bounded_blocking};

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancelling_request_future_retains_decode_permit_until_blocking_work_finishes() {
        let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_IMAGE_DECODES));
        let entered = Arc::new(Barrier::new(MAX_CONCURRENT_IMAGE_DECODES + 1));
        let release = Arc::new(Barrier::new(MAX_CONCURRENT_IMAGE_DECODES + 1));
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));

        let mut request_tasks = Vec::with_capacity(MAX_CONCURRENT_IMAGE_DECODES);
        for _ in 0..MAX_CONCURRENT_IMAGE_DECODES {
            let sem = Arc::clone(&semaphore);
            let entered = Arc::clone(&entered);
            let release = Arc::clone(&release);
            let active = Arc::clone(&active);
            let peak = Arc::clone(&peak);
            request_tasks.push(tokio::spawn(async move {
                let handle = spawn_bounded_blocking(&sem, move || {
                    let current = active.fetch_add(1, Ordering::SeqCst) + 1;
                    peak.fetch_max(current, Ordering::SeqCst);
                    entered.wait();
                    release.wait();
                    active.fetch_sub(1, Ordering::SeqCst);
                });
                assert!(handle.is_ok());
                if let Ok(handle) = handle {
                    let _ = handle.await;
                }
            }));
        }

        // Wait until all 4 blocking decoders are actively running.
        let entered_main = Arc::clone(&entered);
        let _ = tokio::task::spawn_blocking(move || entered_main.wait()).await;
        assert_eq!(active.load(Ordering::SeqCst), MAX_CONCURRENT_IMAGE_DECODES);

        // Cancel/drop all 4 outer async request futures while the blocking decoders are still running.
        for task in request_tasks {
            task.abort();
            let _ = task.await;
        }

        // A 5th decode must STILL be rejected because the owned permits live inside the blocking closures.
        assert!(spawn_bounded_blocking(&semaphore, || ()).is_err());
        assert_eq!(semaphore.available_permits(), 0);
        assert_eq!(peak.load(Ordering::SeqCst), MAX_CONCURRENT_IMAGE_DECODES);

        // Unblock the 4 running decoders and confirm permits return only after they complete.
        let release_main = Arc::clone(&release);
        let _ = tokio::task::spawn_blocking(move || release_main.wait()).await;

        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while semaphore.available_permits() < MAX_CONCURRENT_IMAGE_DECODES {
            assert!(
                tokio::time::Instant::now() < deadline,
                "owned decode permits were not released after blocking work finished"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        assert_eq!(active.load(Ordering::SeqCst), 0);
        assert_eq!(peak.load(Ordering::SeqCst), MAX_CONCURRENT_IMAGE_DECODES);
        let next = spawn_bounded_blocking(&semaphore, || 42usize);
        assert!(next.is_ok());
        if let Ok(handle) = next {
            assert_eq!(handle.await.ok(), Some(42));
        }
    }
}
