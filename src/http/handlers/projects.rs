use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;
use url::Url;

use super::webhooks::WebhookSecretFlash;
use super::workspace::{OriginParams, PrivateWorkspace, ProjectParams, WorkspaceParams};
use crate::feedback::application::load_dashboard::InboxFilters;
use crate::models::{Project, ProjectOrigin, User};
use crate::projects::application::read_project::{DeliveryHistory, load_project_detail};
use crate::projects::infrastructure::laravel_project_reads::{LaravelProjectReads, LaravelProjectSnapshot};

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
    let projects = LaravelProjectReads {
        workspace_id: workspace.verified_id(),
    }
    .list()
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
    let filters = InboxFilters::from_query(
        filter.status.as_deref(),
        filter.category.as_deref(),
        filter.search.as_deref(),
    );
    let reader = LaravelProjectReads {
        workspace_id: workspace.verified_id(),
    };
    let can_manage_webhooks = workspace.is_owner();
    let owner_history = can_manage_webhooks.then(|| DeliveryHistory::from_query(filter.deliveries.as_deref()));
    let detail = load_project_detail(&reader, params.project_id, &filters, owner_history).await?;
    let LaravelProjectSnapshot {
        project,
        origins,
        has_feedback,
        paginator,
    } = detail.project;
    let webhook_panel = detail.webhook_panel.unwrap_or_default();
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
            selectedStatus => filters.selected_status(),
            selectedCategory => filters.category.as_str(),
            selectedSearch => filters.search.unwrap_or(""),
            canManageWebhooks => can_manage_webhooks,
            webhook => webhook_panel.webhook,
            webhookDeliveries => webhook_panel.deliveries,
            webhookHistory => webhook_panel.history,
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
