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

pub(crate) struct DashboardSnapshot {
    pub(crate) page: Paginator<Feedback>,
    pub(crate) metrics: DashboardMetrics,
    pub(crate) project_names: HashMap<u64, String>,
}

pub(crate) struct LaravelDashboard {
    pub(crate) workspace_id: u64,
}

impl DashboardReader for LaravelDashboard {
    type Snapshot = DashboardSnapshot;
    type Error = laravel::Error;

    async fn read(&self, filters: &InboxFilters<'_>, range: MetricsRange) -> laravel::Result<Self::Snapshot> {
        postgres_workspace::transaction(self.workspace_id, async || {
            // Explicit project scope also protects SQLite, where workspace RLS is not available.
            let projects = db::table("projects")
                .select(["id"])
                .filter(col("workspace_id").eq(self.workspace_id));
            let metrics = dashboard_metrics::load(projects.clone(), range).await?;
            let page = inbox_page(Feedback::project_id.is_in(projects), filters).await?;
            let project_names = db::table("projects")
                .select(["id", "name"])
                .filter(col("workspace_id").eq(self.workspace_id))
                .get::<ProjectNameRow>()
                .await?
                .into_iter()
                .map(|row| (row.id, row.name))
                .collect();
            Ok(DashboardSnapshot {
                page,
                metrics,
                project_names,
            })
        })
        .await
    }
}

/// Call only inside a verified workspace transaction with the caller's authorized project predicate.
pub(crate) async fn inbox_page(scope: Condition, filters: &InboxFilters<'_>) -> laravel::Result<Paginator<Feedback>> {
    let mut query = Feedback::query()
        .filter(scope)
        .order_by(Feedback::created_at.desc())
        .order_by(Feedback::id.desc());
    if let Some(status) = filters.status {
        query = query.filter(Feedback::status.eq(status.as_str()));
    }
    if let Some(search) = filters.search {
        query = query.filter(Feedback::message.contains(search) | Feedback::email.contains(search));
    }
    query = match filters.category {
        InboxCategory::All => query,
        InboxCategory::Uncategorized => query.filter(Feedback::category.is_null()),
        InboxCategory::Named(category) => query.filter(Feedback::category.eq(Some(category.to_owned()))),
    };

    query.paginate(INBOX_PAGE_SIZE).await
}
