use super::workspace::{LAST_WORKSPACE, PrivateWorkspace, WorkspaceParams};
use crate::feedback::application::load_dashboard::{load_dashboard, load_dashboard_metrics};
use crate::feedback::infrastructure::laravel_dashboard::LaravelDashboard;
use crate::models::{Feedback, User};
use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, Query, Redirect, Request, Response};
use laravel::inertia::{self, props};
use laravel::routing::Params;
use serde::Serialize;
use serde_json::json;

#[derive(Serialize)]
struct DashboardFeedbackMessage {
    #[serde(flatten)]
    feedback: Feedback,
    project_name: String,
}

#[laravel::query]
pub struct DashboardFilter {
    status: Option<String>,
    category: Option<String>,
    search: Option<String>,
    days: Option<String>,
}

pub(crate) async fn show(
    Authenticated(owner): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
    Query(filter): Query<DashboardFilter>,
    request: Request,
) -> laravel::Result<Response> {
    let slug = params.workspace.as_deref();
    if slug.is_none() && PrivateWorkspace::has_multiple(owner.id).await? {
        let remembered = request
            .session()
            .ok()
            .and_then(|session| session.get::<String>(LAST_WORKSPACE));
        if let Some(remembered) = remembered
            && let Some(path) = PrivateWorkspace::remembered_path(owner.id, &remembered).await?
        {
            return Ok(Redirect::to(path).into_response());
        }
        return Ok(Redirect::to("/workspaces").into_response());
    }
    let workspace = PrivateWorkspace::for_request(owner.id, slug).await?;
    workspace.share(&owner, slug).await?;
    if let Some(slug) = slug
        && let Ok(session) = request.session()
    {
        session.put(LAST_WORKSPACE, slug);
    }

    let reader = LaravelDashboard {
        workspace_id: workspace.verified_id(),
    };
    let (inbox, filters, range) = load_dashboard(
        &reader,
        filter.status.as_deref(),
        filter.category.as_deref(),
        filter.search.as_deref(),
        filter.days.as_deref(),
    )
    .await?;
    let paginator = inbox.page.with_query_string();
    let pagination = json!({
        "currentPage": paginator.current_page(),
        "lastPage": paginator.last_page(),
        "perPage": paginator.per_page(),
        "total": paginator.total(),
        "previousUrl": paginator.previous_page_url(),
        "nextUrl": paginator.next_page_url(),
    });
    let project_names = inbox.project_names;
    let messages: Vec<DashboardFeedbackMessage> = paginator
        .into_items()
        .into_iter()
        .map(|feedback| {
            let project_name = project_names.get(&feedback.project_id).cloned().unwrap_or_default();
            DashboardFeedbackMessage { feedback, project_name }
        })
        .collect();

    Ok(inertia::render(
        "Dashboard",
        props! {
            ownerName => &owner.name,
            messages,
            metrics => inertia::lazy(async move || load_dashboard_metrics(&reader, range).await),
            pagination,
            selectedStatus => filters.selected_status(),
            selectedCategory => filters.category.as_str(),
            selectedSearch => filters.search.unwrap_or(""),
        },
    )
    .into_response())
}
