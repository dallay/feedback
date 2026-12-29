use super::workspace::{LAST_WORKSPACE, PrivateWorkspace, WorkspaceParams};
use crate::feedback::application::load_dashboard::{load_dashboard, load_dashboard_metrics};
use crate::feedback::infrastructure::laravel_dashboard::LaravelDashboard;
use crate::models::User;
use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, Query, Redirect, Request, Response};
use laravel::inertia::{self, props};
use laravel::routing::Params;
use serde_json::json;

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
    let (paginator, filters, range) = load_dashboard(
        &reader,
        filter.status.as_deref(),
        filter.category.as_deref(),
        filter.search.as_deref(),
        filter.days.as_deref(),
    )
    .await?;
    let paginator = paginator.with_query_string();
    let pagination = json!({
        "currentPage": paginator.current_page(),
        "lastPage": paginator.last_page(),
        "perPage": paginator.per_page(),
        "total": paginator.total(),
        "previousUrl": paginator.previous_page_url(),
        "nextUrl": paginator.next_page_url(),
    });
    let messages = paginator.into_items();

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
