use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use super::webhooks::WebhookSecretFlash;
use super::workspace::{OriginParams, PrivateWorkspace, ProjectParams, ProjectTab, WorkspaceParams};
use crate::feedback::application::load_dashboard::InboxFilters;
use crate::models::User;
use crate::projects::application::change_appearance::{AppearanceWrite, save_widget_appearance};
use crate::projects::application::change_trackers::{TrackersWrite, save_project_trackers};
use crate::projects::application::manage_origins::{OriginWrite, allow_origin, create_project, revoke_origin};
use crate::projects::application::read_project::{DeliveryHistory, load_project_detail};
use crate::projects::domain::appearance::{AppearanceIssueKind, WidgetAppearance};
use crate::projects::domain::trackers::{ProjectTrackers, TrackerIssueKind};
use crate::projects::infrastructure::laravel_project_appearance::LaravelProjectAppearance;
use crate::projects::infrastructure::laravel_project_origins::LaravelProjectOrigins;
use crate::projects::infrastructure::laravel_project_reads::{LaravelProjectReads, LaravelProjectSnapshot};
use crate::projects::infrastructure::laravel_project_trackers::LaravelProjectTrackers;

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

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProjectTrackers {
    pub github_repository: Option<String>,
    pub linear_workspace: Option<String>,
    pub linear_team_key: Option<String>,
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

    Ok(inertia::render(
        "Projects/Index",
        props! { projects, canCreateProject => workspace.is_owner() },
    ))
}

pub(crate) async fn store(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<WorkspaceParams>,
    Valid(form): Valid<StoreProject>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelProjectOrigins {
        workspace_id: workspace.owner_workspace_id()?,
    };
    let project_id = origin_write_id(create_project(&store, &form.name, &form.origin).await?)?;

    Ok(Redirect::to(workspace.project_tab_url(
        params.workspace.as_deref(),
        project_id,
        ProjectTab::Installation,
    )))
}

pub(crate) async fn update_appearance(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
    Valid(form): Valid<UpdateWidgetAppearance>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelProjectAppearance {
        workspace_id: workspace.owner_workspace_id()?,
    };
    let appearance = WidgetAppearance {
        button_label_en: form.button_label_en,
        button_label_es: form.button_label_es,
        button_background_color: form.button_background_color,
        button_text_color: form.button_text_color,
        button_radius: form.button_radius,
        button_position: form.button_position,
        panel_background_color: form.panel_background_color,
        panel_text_color: form.panel_text_color,
        panel_accent_color: form.panel_accent_color,
        panel_width: form.panel_width,
    };
    let project_id = match save_widget_appearance(&store, params.project_id, appearance).await? {
        AppearanceWrite::Saved(project_id) => project_id,
        AppearanceWrite::Invalid(issues) => {
            let mut errors = laravel::validation::InvalidInput::new();
            for issue in issues {
                let message = match issue.kind {
                    AppearanceIssueKind::LabelLength => "The button label must not exceed 40 characters.",
                    AppearanceIssueKind::Color => "Choose a six-digit hexadecimal color.",
                    AppearanceIssueKind::Radius => "Choose a supported button corner radius.",
                    AppearanceIssueKind::Position => "Choose a supported button position.",
                    AppearanceIssueKind::Width => "Choose a panel width between 320 and 520 pixels.",
                };
                errors.add(issue.field, message);
            }
            return Err(errors.into());
        }
    };

    Ok(Redirect::to(workspace.project_tab_url(
        params.workspace.as_deref(),
        project_id,
        ProjectTab::Appearance,
    )))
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
            canManageTrackers => can_manage_webhooks,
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
    let store = LaravelProjectOrigins {
        workspace_id: workspace.owner_workspace_id()?,
    };
    let project_id = origin_write_id(allow_origin(&store, params.project_id, &form.origin).await?)?;

    Ok(Redirect::to(workspace.project_tab_url(
        params.workspace.as_deref(),
        project_id,
        ProjectTab::Installation,
    )))
}

pub(crate) async fn destroy_origin(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<OriginParams>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelProjectOrigins {
        workspace_id: workspace.owner_workspace_id()?,
    };
    let project_id = revoke_origin(&store, params.project_id, params.origin_id).await?;

    Ok(Redirect::to(workspace.project_tab_url(
        params.workspace.as_deref(),
        project_id,
        ProjectTab::Installation,
    )))
}

fn origin_write_id(outcome: OriginWrite) -> laravel::Result<u64> {
    let OriginWrite::Applied(project_id) = outcome else {
        laravel::validation::invalid!(origin => "Enter an exact HTTP or HTTPS origin without a path.");
    };
    Ok(project_id)
}

pub(crate) async fn update_trackers(
    Authenticated(user): Authenticated<User>,
    Params(params): Params<ProjectParams>,
    Valid(form): Valid<UpdateProjectTrackers>,
) -> laravel::Result<Redirect> {
    let workspace = PrivateWorkspace::for_request(user.id, params.workspace.as_deref()).await?;
    let store = LaravelProjectTrackers {
        workspace_id: workspace.owner_workspace_id()?,
    };
    let trackers = ProjectTrackers {
        github_repository: form.github_repository,
        linear_workspace: form.linear_workspace,
        linear_team_key: form.linear_team_key,
    };
    let project_id = match save_project_trackers(&store, params.project_id, trackers).await? {
        TrackersWrite::Saved(project_id) => project_id,
        TrackersWrite::Invalid(issues) => return Err(tracker_validation_errors(issues).into()),
    };

    Ok(Redirect::to(workspace.project_tab_url(
        params.workspace.as_deref(),
        project_id,
        ProjectTab::Trackers,
    )))
}

fn tracker_validation_errors(
    issues: Vec<crate::projects::domain::trackers::TrackerIssue>,
) -> laravel::validation::InvalidInput {
    issues
        .into_iter()
        .fold(laravel::validation::InvalidInput::new(), |mut errors, issue| {
            let message = match issue.kind {
                TrackerIssueKind::InvalidGithubRepository => {
                    "Enter a GitHub repository in owner/repo format without a URL."
                }
                TrackerIssueKind::InvalidLinearWorkspace => {
                    "Enter a Linear workspace slug using only letters, numbers, hyphens, underscores, or dots."
                }
                TrackerIssueKind::LinearWorkspaceRequired => {
                    "Enter a Linear workspace slug when specifying a team key."
                }
                TrackerIssueKind::InvalidLinearTeamKey => {
                    "Enter a Linear team key using only letters, numbers, hyphens, underscores, or dots."
                }
            };
            errors.add(issue.field, message);
            errors
        })
}
