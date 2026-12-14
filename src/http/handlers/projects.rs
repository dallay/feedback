use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;
use url::Url;

use super::webhooks::WebhookSecretFlash;
use super::workspace::{OriginParams, PrivateWorkspace, ProjectParams, WorkspaceParams};
use crate::models::{Feedback, Project, ProjectOrigin, ProjectWebhook, User, WebhookDelivery};

const INBOX_PAGE_SIZE: u64 = 25;

#[laravel::query]
pub struct ProjectFeedbackFilter {
    status: Option<String>,
    category: Option<String>,
    search: Option<String>,
    deliveries: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreProject {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, max_length(512))]
    pub origin: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreOrigin {
    #[validate(required, max_length(512))]
    pub origin: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateWidgetAppearance {
    pub button_label_en: Option<String>,
    pub button_label_es: Option<String>,
    pub button_background_color: String,
    pub button_text_color: String,
    pub button_radius: String,
    pub button_position: String,
    pub panel_background_color: Option<String>,
    pub panel_text_color: Option<String>,
    pub panel_accent_color: Option<String>,
    pub panel_width: i64,
}

pub(crate) async fn index(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
) -> laravel::Result<Page> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    workspace.share(&user, params.workspace.as_deref()).await?;
    let projects = workspace
        .transaction(async || {
            Project::query()
                .filter(Project::id.is_in(workspace.project_ids()))
                .order_by(Project::created_at.desc())
                .get()
                .await
        })
        .await?;

    Ok(inertia::render("Projects/Index", props! { projects }))
}

pub(crate) async fn store(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
    Valid(form): Valid<StoreProject>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let workspace_id = workspace.owner_workspace_id()?;
    let Some(origin) = exact_http_origin(&form.origin) else {
        laravel::validation::invalid!(origin => "Enter an exact HTTP or HTTPS origin without a path.");
    };

    let project_id = workspace
        .transaction_with_attempts(3, async || {
            let project = create!(Project {
                name: &form.name,
                workspace_id: Some(workspace_id)
            })
            .await?;
            create!(ProjectOrigin {
                project_id: project.id,
                workspace_id: Some(workspace_id),
                origin: &origin,
            })
            .await?;

            Ok(project.id)
        })
        .await?;

    Ok(Redirect::to(
        workspace.project_url(params.workspace.as_deref(), project_id),
    ))
}

pub(crate) async fn update_appearance(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
    Valid(form): Valid<UpdateWidgetAppearance>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    workspace.owner_workspace_id()?;
    let project_id = workspace
        .transaction(async || {
            let mut project = workspace.project(params.project_id).await?;
            let mut errors = laravel::validation::InvalidInput::new();

            for (field, label) in [
                ("button_label_en", form.button_label_en.as_deref()),
                ("button_label_es", form.button_label_es.as_deref()),
            ] {
                if label.is_some_and(|label| label.chars().count() > 40) {
                    errors.add(field, "The button label must not exceed 40 characters.");
                }
            }

            for (field, color) in [
                ("button_background_color", form.button_background_color.as_str()),
                ("button_text_color", form.button_text_color.as_str()),
            ] {
                if !is_hex_color(color) {
                    errors.add(field, "Choose a six-digit hexadecimal color.");
                }
            }

            for (field, color) in [
                ("panel_background_color", form.panel_background_color.as_deref()),
                ("panel_text_color", form.panel_text_color.as_deref()),
                ("panel_accent_color", form.panel_accent_color.as_deref()),
            ] {
                if color.is_some_and(|color| !is_hex_color(color)) {
                    errors.add(field, "Choose a six-digit hexadecimal color.");
                }
            }

            if !matches!(form.button_radius.as_str(), "0" | "8" | "16" | "24" | "pill") {
                errors.add("button_radius", "Choose a supported button corner radius.");
            }
            if !matches!(
                form.button_position.as_str(),
                "bottom-right" | "bottom-left" | "top-right" | "top-left"
            ) {
                errors.add("button_position", "Choose a supported button position.");
            }
            if !(320..=520).contains(&form.panel_width) {
                errors.add("panel_width", "Choose a panel width between 320 and 520 pixels.");
            }

            if !errors.is_empty() {
                return Err(errors.into());
            }

            let button_label_en = form.button_label_en.filter(|label| !label.is_empty());
            let button_label_es = form.button_label_es.filter(|label| !label.is_empty());
            let panel_width = Some(form.panel_width);

            update!(project {
                button_label_en: &button_label_en,
                button_label_es: &button_label_es,
                button_background_color: &form.button_background_color,
                button_text_color: &form.button_text_color,
                button_radius: &form.button_radius,
                button_position: &form.button_position,
                panel_background_color: &form.panel_background_color,
                panel_text_color: &form.panel_text_color,
                panel_accent_color: &form.panel_accent_color,
                panel_width: &panel_width,
            })
            .await?;
            Ok(project.id)
        })
        .await?;

    Ok(Redirect::to(
        workspace.project_url(params.workspace.as_deref(), project_id),
    ))
}

pub(crate) async fn show(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
    Query(filter): Query<ProjectFeedbackFilter>,
    request: Request,
) -> laravel::Result<Page> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    workspace.share(&user, params.workspace.as_deref()).await?;
    let selected_status = filter
        .status
        .filter(|status| is_feedback_filter_status(status))
        .unwrap_or_else(|| "all".to_owned());
    let selected_category = filter
        .category
        .filter(|category| is_feedback_filter_category(category))
        .unwrap_or_else(|| "all".to_owned());
    let selected_search = filter
        .search
        .map(|search| search.trim().to_owned())
        .filter(|search| !search.is_empty());
    let (project, origins, has_feedback, paginator) = workspace
        .transaction(async || {
            let project = workspace.project(params.project_id).await?;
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
            let mut feedback_query = Feedback::query()
                .filter(Feedback::project_id.eq(project.id))
                .order_by(Feedback::created_at.desc())
                .order_by(Feedback::id.desc());

            if selected_status != "all" {
                feedback_query = feedback_query.filter(Feedback::status.eq(selected_status.as_str()));
            }

            if let Some(search) = selected_search.as_deref() {
                feedback_query =
                    feedback_query.filter(Feedback::message.contains(search) | Feedback::email.contains(search));
            }

            match selected_category.as_str() {
                "all" => {}
                "uncategorized" => feedback_query = feedback_query.filter(Feedback::category.is_null()),
                category => feedback_query = feedback_query.filter(Feedback::category.eq(Some(category.to_owned()))),
            }

            let paginator = feedback_query.paginate(INBOX_PAGE_SIZE).await?;
            Ok((project, origins, has_feedback, paginator))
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
    let can_manage_webhooks = workspace.is_owner();
    let show_failed = can_manage_webhooks && filter.deliveries.as_deref() == Some("failed");
    let (webhook, webhook_deliveries, webhook_history) = if can_manage_webhooks {
        let workspace_id = workspace.owner_workspace_id()?;
        workspace
            .transaction(async || {
                let webhook = ProjectWebhook::first_where(
                    ProjectWebhook::project_id.eq(params.project_id)
                        & ProjectWebhook::workspace_id.eq(Some(workspace_id)),
                )
                .await?;
                let query = WebhookDelivery::query()
                    .filter(
                        WebhookDelivery::workspace_id.eq(Some(workspace_id))
                            & WebhookDelivery::project_id.eq(params.project_id),
                    )
                    .order_by(WebhookDelivery::created_at.desc())
                    .order_by(WebhookDelivery::id.desc());
                let (deliveries, history) = if show_failed {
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
                Ok((webhook, deliveries, history))
            })
            .await?
    } else {
        (None, Vec::new(), None)
    };
    let webhook_secret = can_manage_webhooks
        .then(|| {
            request
                .session()
                .ok()
                .and_then(|session| session.pull::<WebhookSecretFlash>("webhook_secret"))
        })
        .flatten()
        .filter(|flash| flash.project_id == params.project_id);

    let page = inertia::render(
        "Projects/Show",
        props! {
            project,
            origins,
            hasFeedback => has_feedback,
            messages,
            pagination,
            selectedStatus => selected_status,
            selectedCategory => selected_category,
            selectedSearch => selected_search.as_deref().unwrap_or(""),
            canManageWebhooks => can_manage_webhooks,
            webhook,
            webhookDeliveries => webhook_deliveries,
            webhookHistory => webhook_history,
        },
    );
    Ok(match webhook_secret {
        Some(flash) => page
            .flash("webhookSecret", flash.secret)
            .with_header("cache-control", "no-store"),
        None => page,
    })
}

pub(crate) async fn store_origin(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
    Valid(form): Valid<StoreOrigin>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let workspace_id = workspace.owner_workspace_id()?;
    let project_id = workspace
        .transaction(async || {
            let project = workspace.project(params.project_id).await?;
            let Some(origin) = exact_http_origin(&form.origin) else {
                laravel::validation::invalid!(origin => "Enter an exact HTTP or HTTPS origin without a path.");
            };

            let existing = ProjectOrigin::first_where(
                ProjectOrigin::project_id.eq(project.id) & ProjectOrigin::origin.eq(origin.as_str()),
            )
            .await?;

            if existing.is_none() {
                create!(ProjectOrigin {
                    project_id: project.id,
                    workspace_id: Some(workspace_id),
                    origin: &origin,
                })
                .await?;
            }
            Ok(project.id)
        })
        .await?;

    Ok(Redirect::to(
        workspace.project_url(params.workspace.as_deref(), project_id),
    ))
}

pub(crate) async fn destroy_origin(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<OriginParams>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    workspace.owner_workspace_id()?;
    let project_id = workspace
        .transaction(async || {
            let project = workspace.project(params.project_id).await?;
            let origin = ProjectOrigin::first_where(
                ProjectOrigin::id.eq(params.origin_id) & ProjectOrigin::project_id.eq(project.id),
            )
            .await?
            .ok_or_else(|| laravel::abort(404))?;

            origin.delete().await?;
            Ok(project.id)
        })
        .await?;

    Ok(Redirect::to(
        workspace.project_url(params.workspace.as_deref(), project_id),
    ))
}

fn exact_http_origin(value: &str) -> Option<String> {
    let url = Url::parse(value).ok()?;

    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || url.host_str().is_some_and(|host| host.contains('*'))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }

    let origin = url.origin().ascii_serialization();
    (origin == value).then_some(origin)
}

fn is_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

fn is_feedback_filter_status(status: &str) -> bool {
    matches!(status, "all" | "new" | "in progress" | "resolved")
}

fn is_feedback_filter_category(category: &str) -> bool {
    matches!(
        category,
        "all" | "bug" | "feature" | "question" | "praise" | "uncategorized"
    )
}
