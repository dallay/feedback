use crate::models::{Feedback, User};
use laravel::auth::Authenticated;
use laravel::http::Query;
use laravel::inertia::{self, Page, props};

#[laravel::query]
pub struct DashboardFilter {
    status: Option<String>,
    category: Option<String>,
}

pub async fn show(
    Authenticated(owner): Authenticated<User>,
    Query(filter): Query<DashboardFilter>,
) -> laravel::Result<Page> {
    let selected_status = filter
        .status
        .filter(|status| is_filter_status(status))
        .unwrap_or_else(|| "all".to_owned());
    let selected_category = filter
        .category
        .filter(|category| is_filter_category(category))
        .unwrap_or_else(|| "all".to_owned());
    let mut query = Feedback::query().order_by(Feedback::created_at.desc());

    if selected_status != "all" {
        let status = selected_status.as_str();
        query = query.filter(Feedback::status.eq(status));
    }

    match selected_category.as_str() {
        "all" => {}
        "uncategorized" => query = query.filter(Feedback::category.is_null()),
        category => query = query.filter(Feedback::category.eq(Some(category.to_owned()))),
    }

    let messages = query.get().await?;

    Ok(inertia::render(
        "Dashboard",
        props! {
            ownerName => &owner.name,
            messages,
            selectedStatus => selected_status,
            selectedCategory => selected_category,
        },
    ))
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
