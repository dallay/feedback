use std::collections::HashMap;

use laravel::db::{self, Condition, FromRow, col};
use laravel::pagination::Paginator;

use crate::feedback::application::load_dashboard::{DashboardReader, InboxCategory, InboxFilters, MetricsRange};
use crate::models::Feedback;

use super::dashboard_metrics::{self, DashboardMetrics};
use super::postgres_workspace;

const INBOX_PAGE_SIZE: u64 = 25;

#[derive(FromRow)]
struct ProjectNameRow {
    id: u64,
    name: String,
}

pub(crate) struct DashboardInbox {
    pub(crate) page: Paginator<Feedback>,
    pub(crate) project_names: HashMap<u64, String>,
}

#[derive(Clone, Copy)]
pub(crate) struct LaravelDashboard {
    pub(crate) workspace_id: u64,
}

impl LaravelDashboard {
    fn workspace_projects(&self) -> laravel::db::Builder {
        workspace_projects(self.workspace_id)
    }
}

/// Explicit project scope also protects SQLite, where workspace RLS is not available,
/// and preserves authorized legacy feedback rows whose nullable workspace_id label is absent.
pub(crate) fn workspace_projects(workspace_id: u64) -> laravel::db::Builder {
    db::table("projects")
        .select(["id"])
        .filter(col("workspace_id").eq(workspace_id))
}

impl DashboardReader for LaravelDashboard {
    type Inbox = DashboardInbox;
    type Metrics = DashboardMetrics;
    type Error = laravel::Error;

    async fn read_inbox(&self, filters: &InboxFilters<'_>) -> laravel::Result<Self::Inbox> {
        postgres_workspace::transaction(self.workspace_id, async || {
            let page = inbox_page(Feedback::project_id.is_in(self.workspace_projects()), filters).await?;
            let project_names = db::table("projects")
                .select(["id", "name"])
                .filter(col("workspace_id").eq(self.workspace_id))
                .get::<ProjectNameRow>()
                .await?
                .into_iter()
                .map(|row| (row.id, row.name))
                .collect();
            Ok(DashboardInbox { page, project_names })
        })
        .await
    }

    async fn read_metrics(&self, range: MetricsRange) -> laravel::Result<Self::Metrics> {
        postgres_workspace::transaction(self.workspace_id, async || {
            dashboard_metrics::load(self.workspace_projects(), range).await
        })
        .await
    }
}

/// Build the shared filter condition for inbox pagination and exports.
pub(crate) fn inbox_filter_condition(scope: Condition, filters: &InboxFilters<'_>) -> Condition {
    let mut condition = scope;
    if let Some(status) = filters.status {
        condition &= Feedback::status.eq(status.as_str());
    }
    if let Some(search) = filters.search {
        condition &= Feedback::message.contains(search) | Feedback::email.contains(search);
    }
    match filters.category {
        InboxCategory::All => condition,
        InboxCategory::Uncategorized => condition & Feedback::category.is_null(),
        InboxCategory::Named(category) => condition & Feedback::category.eq(Some(category.to_owned())),
    }
}

/// Build the filtered inbox query used by both the dashboard and project inbox pages.
pub(crate) fn inbox_query(scope: Condition, filters: &InboxFilters<'_>) -> db::Builder<Feedback> {
    Feedback::query()
        .filter(inbox_filter_condition(scope, filters))
        .order_by(Feedback::created_at.desc())
        .order_by(Feedback::id.desc())
}

/// Call only inside a verified workspace transaction with the caller's authorized project predicate.
pub(crate) async fn inbox_page(scope: Condition, filters: &InboxFilters<'_>) -> laravel::Result<Paginator<Feedback>> {
    inbox_query(scope, filters).paginate(INBOX_PAGE_SIZE).await
}
