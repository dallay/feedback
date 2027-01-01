use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, Json, Query, Request, Response, StatusCode};
use laravel::routing::Params;
use serde_json::json;

use super::workspace::{PrivateWorkspace, ProjectParams, WorkspaceParams};
use crate::feedback::application::export_feedback::{ExportOutcome, ExportScope, export_feedback};
use crate::feedback::infrastructure::laravel_feedback_export::LaravelFeedbackExport;
use crate::models::User;

#[laravel::query]
pub struct FeedbackExportQuery {
    format: Option<String>,
    status: Option<String>,
    category: Option<String>,
    search: Option<String>,
}

pub(crate) async fn dashboard(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
    Query(query): Query<FeedbackExportQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    respond_export(workspace.verified_id(), ExportScope::WorkspaceInbox, &query, &request).await
}

pub(crate) async fn project(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
    Query(query): Query<FeedbackExportQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    respond_export(
        workspace.verified_id(),
        ExportScope::Project(params.project_id),
        &query,
        &request,
    )
    .await
}

async fn respond_export(
    workspace_id: u64,
    scope: ExportScope,
    query: &FeedbackExportQuery,
    request: &Request,
) -> laravel::Result<Response> {
    let reader = LaravelFeedbackExport { workspace_id };
    let utc_date = laravel::now().date().to_string();
    let spanish = prefers_spanish(request);

    match export_feedback(
        &reader,
        scope,
        query.format.as_deref(),
        query.status.as_deref(),
        query.category.as_deref(),
        query.search.as_deref(),
        &utc_date,
    )
    .await?
    {
        ExportOutcome::Ready {
            filename,
            content_type,
            body,
        } => {
            let disposition = format!("attachment; filename=\"{filename}\"");
            Ok(body
                .with_status(StatusCode::OK)
                .with_header("content-type", content_type)
                .with_header("content-disposition", disposition.as_str())
                .with_header("cache-control", "private, no-store")
                .with_header("x-content-type-options", "nosniff"))
        }
        ExportOutcome::InvalidFormat => {
            let message = if spanish {
                "Formato de exportación no válido. Usa csv o json."
            } else {
                "Invalid export format. Use csv or json."
            };
            Ok(Json(json!({
                "code": "invalid_format",
                "message": message,
            }))
            .with_status(StatusCode::UNPROCESSABLE_ENTITY)
            .with_header("cache-control", "private, no-store")
            .with_header("x-content-type-options", "nosniff"))
        }
        ExportOutcome::LimitExceeded { total, max } => {
            let message = if spanish {
                format!(
                    "La exportación supera el límite de {max} elementos ({total} coincidencias). Ajusta los filtros para reducir los resultados."
                )
            } else {
                format!(
                    "Export exceeds the {max}-item limit ({total} matching items). Narrow your filters to export fewer records."
                )
            };
            Ok(Json(json!({
                "code": "export_limit_exceeded",
                "message": message,
                "limit": max,
                "total": total,
            }))
            .with_status(StatusCode::UNPROCESSABLE_ENTITY)
            .with_header("cache-control", "private, no-store")
            .with_header("x-content-type-options", "nosniff"))
        }
        ExportOutcome::NotFound => Err(laravel::abort(404)),
        ExportOutcome::SerializationFailed => Err(laravel::abort(500)),
    }
}

fn prefers_spanish(request: &Request) -> bool {
    request
        .header("accept-language")
        .is_some_and(|value| value.trim_start().to_ascii_lowercase().starts_with("es"))
}
