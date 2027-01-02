use std::time::Instant;

use laravel::config::Section;
use laravel::http::{Method, Middleware, Next, Request, Response, StatusCode};
use prometheus::{Encoder, HistogramOpts, HistogramVec, IntCounterVec, Registry, TextEncoder};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

#[derive(Clone, Section)]
pub(crate) struct MetricsConfig {
    #[env("MARGINDROP_METRICS_TOKEN_SHA256", default = "")]
    token_digest: String,
}

pub(crate) struct HttpMetrics {
    token_digest: [u8; 32],
    registry: Registry,
    duration: HistogramVec,
    widget_origin_denials: WidgetOriginDenials,
}

#[derive(Clone)]
struct WidgetOriginDenials(IntCounterVec);

pub(super) enum WidgetOriginDenial {
    InvalidProjectLocator,
    MissingOrigin,
    ScopeNotResolved,
    InvalidPreflight,
}

pub(super) fn record_widget_origin_denial(request: &Request, reason: WidgetOriginDenial) {
    let Some(counters) = request.extension::<WidgetOriginDenials>() else {
        return;
    };
    let reason = match reason {
        WidgetOriginDenial::InvalidProjectLocator => "invalid_project_locator",
        WidgetOriginDenial::MissingOrigin => "missing_origin",
        // The authorization query intentionally cannot distinguish an unknown or inactive
        // project from an origin that is not registered. Do not query again to infer it.
        WidgetOriginDenial::ScopeNotResolved => "scope_not_resolved",
        WidgetOriginDenial::InvalidPreflight => "invalid_preflight",
    };
    counters
        .0
        .with_label_values(&[route_group(request.path()), reason])
        .inc();
}

impl HttpMetrics {
    // Baseline: registered metric definitions and their first registration are static, so these
    // panics cannot happen at runtime. Remove this `expect` when the metrics move to fallible setup.
    #[expect(
        clippy::expect_used,
        reason = "static metric definition and first registration cannot fail"
    )]
    pub(crate) fn configured(config: &MetricsConfig) -> Option<Self> {
        let mut token_digest = [0; 32];
        if hex::decode_to_slice(&config.token_digest, &mut token_digest).is_err() {
            if !config.token_digest.is_empty() {
                tracing::warn!("HTTP metrics disabled: invalid token digest configuration");
            }
            return None;
        }

        let registry = Registry::new();
        let duration = HistogramVec::new(
            HistogramOpts::new(
                "margindrop_http_request_duration_seconds",
                "Duration of completed Margindrop HTTP requests, excluding health checks and scrapes.",
            ),
            &["route", "status_class"],
        )
        .expect("static metric definition is valid");
        registry
            .register(Box::new(duration.clone()))
            .expect("first metric registration is unique");
        let widget_origin_denials = IntCounterVec::new(
            prometheus::Opts::new(
                "margindrop_widget_origin_denials_total",
                "Widget requests rejected by the origin guard, grouped by bounded route and reason.",
            ),
            &["route", "reason"],
        )
        .expect("static metric definition is valid");
        registry
            .register(Box::new(widget_origin_denials.clone()))
            .expect("first metric registration is unique");
        Some(Self {
            token_digest,
            registry,
            duration,
            widget_origin_denials: WidgetOriginDenials(widget_origin_denials),
        })
    }

    fn scrape(&self, request: &Request) -> Response {
        let token = request
            .header("authorization")
            .and_then(|header| header.strip_prefix("Bearer "))
            .filter(|token| !token.is_empty() && token.len() <= 256);
        let authorized = token.is_some_and(|token| {
            let actual: [u8; 32] = Sha256::digest(token).into();
            bool::from(self.token_digest.ct_eq(&actual))
        });
        if request.method() != Method::GET || !authorized {
            return Response::new(StatusCode::NOT_FOUND).with_header("cache-control", "no-store");
        }

        let encoder = TextEncoder::new();
        match encoder.encode_to_string(&self.registry.gather()) {
            Ok(body) => Response::new(body).with_header("content-type", encoder.format_type()),
            Err(_) => Response::new(StatusCode::INTERNAL_SERVER_ERROR),
        }
        .with_header("cache-control", "no-store")
    }
}

impl Middleware for HttpMetrics {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        if request.path() == "/metrics" {
            return Ok(self.scrape(&request));
        }
        if request.path() == "/up" {
            return Ok(next.run(request).await);
        }
        let route = route_group(request.path());
        if matches!(route, "widget_submit" | "widget_presence") {
            request.extensions_mut().insert(self.widget_origin_denials.clone());
        }
        let start = Instant::now();
        let response = next.run(request).await;
        let status_class = match response.status().as_u16() / 100 {
            2 => "2xx",
            3 => "3xx",
            4 => "4xx",
            5 => "5xx",
            _ => "other",
        };
        self.duration
            .with_label_values(&[route, status_class])
            .observe(start.elapsed().as_secs_f64());
        Ok(response)
    }
}

fn route_group(path: &str) -> &'static str {
    match path.split('/').nth(1) {
        Some("api") if path.starts_with("/api/feedback/") => "widget_submit",
        Some("api") if path.starts_with("/api/widget-presence/") => "widget_presence",
        Some("api") => "api",
        Some("embed" | "feedback-loader.js") => "widget_load",
        Some("login" | "logout" | "invitations") => "auth",
        Some("w" | "dashboard" | "projects" | "workspaces") => "workspace",
        _ => "other",
    }
}
