use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::widget;
use crate::http::middleware::FeedbackOrigin;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/widget-config/{project_id}", widget::config);
    route
        .post("/feedback/{project_id}", widget::submit)
        .middleware(FeedbackOrigin)
        .middleware(LimitUploads::megabytes(8));
    route
        .post("/widget-presence/{project_id}", widget::record_presence)
        .middleware(FeedbackOrigin);
    route
        .options("/feedback/{project_id}", widget::preflight)
        .middleware(FeedbackOrigin);
    route
        .options("/widget-presence/{project_id}", widget::preflight)
        .middleware(FeedbackOrigin);
}
