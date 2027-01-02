pub(crate) mod observability;

mod handle_inertia_requests;

use laravel::config::Section;
use laravel::http::{IntoResponse, Json, Method, Middleware, Next, NoContent, Request, Response, StatusCode};
use laravel::rate_limit::{self, Limit};
use serde_json::json;

use crate::services::widget_scope::WidgetScope;

use self::observability::{WidgetOriginDenial, record_widget_origin_denial};

pub use handle_inertia_requests::HandleInertiaRequests;

#[derive(Clone, Section)]
pub(crate) struct WidgetRateLimits {
    /// Aggregate submission rate per project, across all client IPs: a
    /// replenishing hourly allowance (`Limit::per_hour`), not a strict
    /// fixed-window counter. Bounds distributed spam that per-IP limits
    /// cannot see.
    #[env("WIDGET_FEEDBACK_PROJECT_HOURLY_LIMIT", default = 60)]
    feedback_project_hourly_limit: u32,
}

pub struct FeedbackOrigin;

impl Middleware for FeedbackOrigin {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        // Cheap per-IP bucket before any database work, so rejected origins,
        // preflights and invalid projects are rate-limited too instead of
        // costing a scope lookup each.
        let ip_bucket = format!("widget-ip:{}", request.ip());
        if rate_limit::attempt(&ip_bucket, Limit::per_minute(120)).await?.is_err() {
            return Ok(Json(json!({ "error": "Too many requests." })).with_status(StatusCode::TOO_MANY_REQUESTS));
        }

        let project_id = request
            .path()
            .rsplit('/')
            .next()
            .and_then(|value| value.parse::<u64>().ok());
        let Some(project_id) = project_id else {
            record_widget_origin_denial(&request, WidgetOriginDenial::InvalidProjectLocator);
            return Ok(Json(json!({ "error": "Origin not allowed." })).with_status(StatusCode::FORBIDDEN));
        };
        let Some(origin) = request.header("origin").map(str::to_owned) else {
            record_widget_origin_denial(&request, WidgetOriginDenial::MissingOrigin);
            return Ok(Json(json!({ "error": "Origin not allowed." })).with_status(StatusCode::FORBIDDEN));
        };
        let Some(scope) = WidgetScope::resolve(project_id, &origin).await? else {
            record_widget_origin_denial(&request, WidgetOriginDenial::ScopeNotResolved);
            return Ok(Json(json!({ "error": "Origin not allowed." })).with_status(StatusCode::FORBIDDEN));
        };
        let workspace_id = scope.workspace_id;

        if request.method() == Method::OPTIONS {
            if request.header("access-control-request-method") != Some("POST") {
                record_widget_origin_denial(&request, WidgetOriginDenial::InvalidPreflight);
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
        // Presence is keyed by IP so one spoofed origin cannot exhaust it
        // for everyone, with a generous aggregate bound on its database
        // writes.
        let (aggregate_key, aggregate_limit, key, limit, error_message) = if is_widget_presence {
            (
                format!("widget-presence-project:{workspace_id}:{project_id}"),
                Limit::per_hour(3600),
                format!("widget-presence:{workspace_id}:{project_id}:{origin}:{}", request.ip()),
                60,
                "Too many widget checks.",
            )
        } else {
            let hourly = laravel::config()
                .section::<WidgetRateLimits>()
                .feedback_project_hourly_limit;
            (
                format!("feedback-project:{workspace_id}:{project_id}"),
                Limit::per_hour(hourly),
                format!("feedback:{workspace_id}:{project_id}:{}", request.ip()),
                5,
                "Too many submissions.",
            )
        };

        // Neither bucket may be spent on a request the other one rejects:
        // per-IP-rejected traffic must not drain the project's aggregate
        // quota, and a saturated project must not burn a visitor's per-IP
        // allowance. The framework offers no multi-key atomic attempt (and
        // no give-back), so peek at both buckets first, then count the
        // per-IP attempt as the gate for the aggregate one. A request that
        // either check rejects counts against neither bucket, and traffic
        // the per-IP attempt rejects never reaches the aggregate attempt,
        // even under concurrency. The one residue is the race between the
        // checks and the attempts: if other requests fill the aggregate
        // bucket in between, this request's per-IP token is spent on a 429.
        // That is bounded to requests that passed both checks inside the
        // race window, and the per-IP bucket refills within a minute.
        let per_ip_limit = Limit::per_minute(limit);
        let allowed = rate_limit::check(&aggregate_key, aggregate_limit).await?.is_ok()
            && rate_limit::check(&key, per_ip_limit).await?.is_ok()
            && rate_limit::attempt(&key, per_ip_limit).await?.is_ok()
            && rate_limit::attempt(&aggregate_key, aggregate_limit).await?.is_ok();
        if !allowed {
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

/// Hash of the inline theme script in `resources/views/app.html`. Update it
/// whenever that script changes; the policy is report-only for now, so a
/// stale hash shows up as a console violation instead of a broken page.
const THEME_SCRIPT_HASH: &str = "'sha256-yH5oVkmZS3sFzwCuRnMMphUgsjYipRaGigDXvbSf8oY='";

fn content_security_policy(is_embed: bool) -> String {
    let frame_ancestors = if is_embed { "" } else { "frame-ancestors 'self'; " };
    format!(
        "default-src 'self'; script-src 'self' {THEME_SCRIPT_HASH} https://challenges.cloudflare.com; \
         style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; \
         font-src 'self' https://fonts.gstatic.com; img-src 'self' data:; \
         connect-src 'self' https://challenges.cloudflare.com; \
         frame-src https://challenges.cloudflare.com; object-src 'none'; \
         base-uri 'self'; form-action 'self'; {frame_ancestors}"
    )
}

#[derive(Clone)]
pub struct FeedbackSecurityHeaders {
    origin_trial_token: Option<String>,
    https: bool,
}

impl FeedbackSecurityHeaders {
    pub(crate) fn configured(config: &FeedbackSecurityConfig, app_url: &str) -> Self {
        let origin_trial_token = (!config.origin_trial_token.is_empty()).then(|| config.origin_trial_token.clone());

        Self {
            origin_trial_token,
            https: app_url.starts_with("https://"),
        }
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

        // Report-only until the policy is verified against the real pages
        // (theme-script hash, fonts, Turnstile) in staging; then promote the
        // same value to `content-security-policy`. The embed keeps its
        // enforcing `frame-ancestors` header from the handler.
        let response = response
            .with_header("content-security-policy-report-only", content_security_policy(is_embed))
            .with_header(
                "permissions-policy",
                "camera=(), microphone=(), geolocation=(), payment=(), usb=()",
            );
        // Handlers that need a stricter policy (invitations, waitlist) set
        // their own header; only fill in the default when absent.
        let response = if response.headers().get("referrer-policy").is_none() {
            response.with_header("referrer-policy", if is_embed { "no-referrer" } else { "same-origin" })
        } else {
            response
        };
        let response = if self.https {
            response.with_header("strict-transport-security", "max-age=31536000; includeSubDomains")
        } else {
            response
        };

        if is_embed {
            Ok(response)
        } else {
            Ok(response.with_header("x-frame-options", "SAMEORIGIN"))
        }
    }
}
