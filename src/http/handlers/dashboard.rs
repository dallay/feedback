use super::workspace::{LAST_WORKSPACE, PrivateWorkspace, WorkspaceParams};
use crate::feedback::infrastructure::dashboard_metrics::{self, MetricsRange};
use crate::models::{Feedback, User};
use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, Query, Redirect, Request, Response};
use laravel::inertia::{self, props};
use laravel::routing::Params;
use serde_json::json;

const INBOX_PAGE_SIZE: u64 = 25;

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

    let selected_status = filter
        .status
        .filter(|status| is_filter_status(status))
        .unwrap_or_else(|| "all".to_owned());
    let selected_category = filter
        .category
        .filter(|category| is_filter_category(category))
        .unwrap_or_else(|| "all".to_owned());
    let selected_search = filter
        .search
        .map(|search| search.trim().to_owned())
        .filter(|search| !search.is_empty());
    let range = MetricsRange::from(filter.days.as_deref());
    let (paginator, metrics) = workspace
        .transaction(async || {
            let mut query = Feedback::query()
                .filter(Feedback::project_id.is_in(workspace.project_ids()))
                .order_by(Feedback::created_at.desc())
                .order_by(Feedback::id.desc());

            if selected_status != "all" {
                let status = selected_status.as_str();
                query = query.filter(Feedback::status.eq(status));
            }

            if let Some(search) = selected_search.as_deref() {
                query = query.filter(Feedback::message.contains(search) | Feedback::email.contains(search));
            }

            match selected_category.as_str() {
                "all" => {}
                "uncategorized" => query = query.filter(Feedback::category.is_null()),
                category => query = query.filter(Feedback::category.eq(Some(category.to_owned()))),
            }

            let metrics = dashboard_metrics::load(workspace.project_ids(), range).await?;
            Ok((query.paginate(INBOX_PAGE_SIZE).await?, metrics))
        })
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
            metrics,
            pagination,
            selectedStatus => selected_status,
            selectedCategory => selected_category,
            selectedSearch => selected_search.as_deref().unwrap_or(""),
        },
    )
    .into_response())
}

fn is_filter_status(status: &str) -> bool {
    matches!(status, "all" | "new" | "in progress" | "resolved")
}

fn is_filter_category(category: &str) -> bool {
    matches!(
        category,
        "all" | "bug" | "feature" | "question" | "praise" | "uncategorized"
    )
}
