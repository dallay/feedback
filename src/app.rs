use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::{ConvertEmptyStringsToNull, SecurityHeaders};
use laravel::{Application, inertia, model};

use crate::http::middleware::observability::{HttpMetrics, MetricsConfig};

use crate::http::middleware::{
    FeedbackSecurityConfig, FeedbackSecurityHeaders, HandleInertiaRequests, example_middleware,
};
use crate::models::User;
use crate::routes;
use crate::services::{FeedbackReplyMailer, WebhookDeliveryService};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            if let Some(metrics) = HttpMetrics::configured(config.section::<MetricsConfig>()) {
                middleware.prepend(metrics);
            }
            middleware
                .remove::<SecurityHeaders>()
                .remove::<ConvertEmptyStringsToNull>()
                .append(FeedbackSecurityHeaders::configured(
                    config.section::<FeedbackSecurityConfig>(),
                    &config.app.url,
                ))
                .web(|web| {
                    web.append(ConvertEmptyStringsToNull::default())
                        .append(inertia::middleware(HandleInertiaRequests))
                        .append(example_middleware);
                });
        })
        .with_services(|services| {
            services.instance(FeedbackReplyMailer::configured());
            services.instance(WebhookDeliveryService::configured());
        })
}

pub fn create() -> Application {
    configure().create()
}
