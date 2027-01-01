use std::collections::HashMap;

use laravel::db::{self, Condition, FromRow, col};
use laravel::time::Timestamp;

use crate::feedback::application::export_feedback::{ExportRead, ExportScope, FeedbackExportReader};
use crate::feedback::application::load_dashboard::InboxFilters;
use crate::feedback::domain::export::ExportRecord;
use crate::models::{Feedback, Project};

use super::laravel_dashboard::{inbox_filter_condition, workspace_projects};
use super::postgres_workspace;

const EXPORT_CHUNK_SIZE: u64 = 500;

#[derive(FromRow)]
struct ProjectNameRow {
    id: u64,
    name: String,
}

#[derive(Clone, Copy)]
pub(crate) struct LaravelFeedbackExport {
    pub(crate) workspace_id: u64,
}

impl LaravelFeedbackExport {
    async fn load_scope_context(&self, scope: ExportScope) -> laravel::Result<Option<HashMap<u64, String>>> {
        match scope {
            ExportScope::WorkspaceInbox => {
                let project_names = db::table("projects")
                    .select(["id", "name"])
                    .filter(col("workspace_id").eq(self.workspace_id))
                    .get::<ProjectNameRow>()
                    .await?
                    .into_iter()
                    .map(|row| (row.id, row.name))
                    .collect();
                Ok(Some(project_names))
            }
            ExportScope::Project(project_id) => {
                let Some(project) = Project::first_where(
                    Project::id.eq(project_id) & Project::workspace_id.eq(Some(self.workspace_id)),
                )
                .await?
                else {
                    return Ok(None);
                };
                let mut project_names = HashMap::with_capacity(1);
                project_names.insert(project.id, project.name);
                Ok(Some(project_names))
            }
        }
    }

    fn scope_condition(&self, scope: ExportScope) -> Condition {
        match scope {
            ExportScope::WorkspaceInbox => Feedback::project_id.is_in(workspace_projects(self.workspace_id)),
            ExportScope::Project(project_id) => Feedback::project_id.eq(project_id),
        }
    }
}

impl FeedbackExportReader for LaravelFeedbackExport {
    type Error = laravel::Error;

    async fn read_export(
        &self,
        scope: ExportScope,
        filters: &InboxFilters<'_>,
        max_rows: u64,
    ) -> laravel::Result<ExportRead> {
        postgres_workspace::transaction(self.workspace_id, async || {
            let Some(project_names) = self.load_scope_context(scope).await? else {
                return Ok(ExportRead::NotFound);
            };

            let total = Feedback::query()
                .filter(inbox_filter_condition(self.scope_condition(scope), filters))
                .count()
                .await?;
            if total > max_rows {
                return Ok(ExportRead::LimitExceeded { total, max: max_rows });
            }

            let capacity = usize::try_from(total).unwrap_or(0);
            let mut records = Vec::with_capacity(capacity);
            let mut cursor: Option<(Timestamp, u64)> = None;

            loop {
                let mut condition = inbox_filter_condition(self.scope_condition(scope), filters);
                if let Some((last_created_at, last_id)) = cursor {
                    condition &= Feedback::created_at.lt(last_created_at)
                        | (Feedback::created_at.eq(last_created_at) & Feedback::id.lt(last_id));
                }

                let chunk = Feedback::query()
                    .filter(condition)
                    .order_by(Feedback::created_at.desc())
                    .order_by(Feedback::id.desc())
                    .limit(EXPORT_CHUNK_SIZE)
                    .get()
                    .await?;

                let chunk_len = chunk.len();
                let next_cursor = chunk.last().map(|item| (item.created_at, item.id));

                for feedback in chunk {
                    if u64::try_from(records.len()).unwrap_or(u64::MAX) >= max_rows {
                        return Ok(ExportRead::LimitExceeded {
                            total: max_rows.saturating_add(1),
                            max: max_rows,
                        });
                    }
                    let project_name = project_names.get(&feedback.project_id).cloned().unwrap_or_default();
                    records.push(to_export_record(feedback, project_name));
                }

                if u64::try_from(chunk_len).unwrap_or(0) < EXPORT_CHUNK_SIZE {
                    break;
                }
                cursor = next_cursor;
            }

            Ok(ExportRead::Records(records))
        })
        .await
    }
}

fn to_export_record(feedback: Feedback, project_name: String) -> ExportRecord {
    let reproduction = feedback.reproduction_context();
    let page_path = reproduction.as_ref().and_then(|ctx| ctx.page_path.clone());
    let app_version = reproduction.as_ref().and_then(|ctx| ctx.app_version.clone());
    let viewport_width = reproduction
        .as_ref()
        .and_then(|ctx| ctx.viewport.as_ref().map(|v| v.width));
    let viewport_height = reproduction
        .as_ref()
        .and_then(|ctx| ctx.viewport.as_ref().map(|v| v.height));

    ExportRecord {
        id: feedback.id,
        project_id: feedback.project_id,
        project_name,
        created_at: feedback.created_at.to_string(),
        updated_at: feedback.updated_at.to_string(),
        status: feedback.status,
        category: feedback.category,
        email: feedback.email,
        message: feedback.message,
        external_issue_url: feedback.external_issue_url,
        canonical_feedback_id: feedback.canonical_feedback_id,
        page_path,
        app_version,
        viewport_width,
        viewport_height,
    }
}
