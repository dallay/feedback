use laravel::pagination::Paginator;
use serde_json::{Value, json};

use crate::feedback::application::load_dashboard::InboxFilters;
use crate::feedback::infrastructure::{laravel_dashboard::inbox_page, postgres_workspace};
use crate::models::{Feedback, Project, ProjectOrigin, ProjectWebhook, WebhookDelivery};
use crate::projects::application::read_project::{DeliveryHistory, ProjectDetailReader};

/// A read adapter whose workspace is resolved by the authenticated HTTP boundary.
pub(crate) struct LaravelProjectReads {
    pub(crate) workspace_id: u64,
}

pub(crate) struct LaravelProjectSnapshot {
    pub(crate) project: Project,
    pub(crate) origins: Vec<ProjectOrigin>,
    pub(crate) has_feedback: bool,
    pub(crate) paginator: Paginator<Feedback>,
}

#[derive(Default)]
pub(crate) struct LaravelWebhookPanel {
    pub(crate) webhook: Option<ProjectWebhook>,
    pub(crate) deliveries: Vec<Value>,
    pub(crate) history: Option<Value>,
}

impl LaravelProjectReads {
    pub(crate) async fn list(&self) -> laravel::Result<Vec<Project>> {
        postgres_workspace::transaction(self.workspace_id, async || {
            Project::query()
                .filter(Project::workspace_id.eq(Some(self.workspace_id)))
                .order_by(Project::created_at.desc())
                .get()
                .await
        })
        .await
    }
}

impl ProjectDetailReader for LaravelProjectReads {
    type Project = LaravelProjectSnapshot;
    type Webhooks = LaravelWebhookPanel;
    type Error = laravel::Error;

    async fn read_project(&self, project_id: u64, filters: &InboxFilters<'_>) -> laravel::Result<Self::Project> {
        postgres_workspace::transaction(self.workspace_id, async || {
            let project =
                Project::first_where(Project::id.eq(project_id) & Project::workspace_id.eq(Some(self.workspace_id)))
                    .await?
                    .ok_or_else(|| laravel::abort(404))?;
            let origins = ProjectOrigin::query()
                .filter(ProjectOrigin::project_id.eq(project.id))
                .order_by(ProjectOrigin::origin.asc())
                .get()
                .await?;
            let has_feedback = Feedback::query()
                .filter(Feedback::project_id.eq(project.id))
                .count()
                .await?
                > 0;
            let paginator = inbox_page(Feedback::project_id.eq(project.id), filters).await?;
            Ok(LaravelProjectSnapshot {
                project,
                origins,
                has_feedback,
                paginator,
            })
        })
        .await
    }

    async fn read_webhooks(&self, project_id: u64, history_mode: DeliveryHistory) -> laravel::Result<Self::Webhooks> {
        let workspace_id = self.workspace_id;
        postgres_workspace::transaction(workspace_id, async || {
            let webhook = ProjectWebhook::first_where(
                ProjectWebhook::project_id.eq(project_id) & ProjectWebhook::workspace_id.eq(Some(workspace_id)),
            )
            .await?;
            let query = WebhookDelivery::query()
                .filter(
                    WebhookDelivery::workspace_id.eq(Some(workspace_id)) & WebhookDelivery::project_id.eq(project_id),
                )
                .order_by(WebhookDelivery::created_at.desc())
                .order_by(WebhookDelivery::id.desc());
            let (deliveries, history) = if matches!(history_mode, DeliveryHistory::Failed) {
                let page = query
                    .filter(WebhookDelivery::delivery_status.eq("failed"))
                    .paginate(10)
                    .page_name("delivery_page")
                    .await?
                    .with_query_string();
                let links = json!({
                    "previousUrl": page.previous_page_url(),
                    "nextUrl": page.next_page_url(),
                });
                (page.into_items(), Some(links))
            } else {
                (query.limit(10).get().await?, None)
            };
            let deliveries = deliveries
                .into_iter()
                .map(|delivery| {
                    json!({
                        "id": delivery.id,
                        "project_id": delivery.project_id,
                        "feedback_id": delivery.feedback_id,
                        "event_type": delivery.event_type,
                        "category": delivery.category,
                        "previous_status": delivery.previous_status,
                        "status": delivery.status,
                        "delivery_status": delivery.delivery_status,
                        "attempts": delivery.attempts,
                        "failure_detail": delivery.failure_detail,
                        "created_at": delivery.created_at,
                        "delivered_at": delivery.delivered_at,
                    })
                })
                .collect::<Vec<_>>();
            Ok(LaravelWebhookPanel {
                webhook,
                deliveries,
                history,
            })
        })
        .await
    }
}
