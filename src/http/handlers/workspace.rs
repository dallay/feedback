use laravel::auth::Authenticated;
use laravel::http::{Middleware, Next, Redirect, Request, Response};
use laravel::inertia::{self, Page, props};
use laravel::validation::Valid;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub(super) const LAST_WORKSPACE: &str = "last_workspace";

use crate::config::workspace_provisioning;
use crate::models::User;
use crate::services::workspaces::LaravelWorkspaceProvisioning;
use crate::workspace_provisioning::{
    application::{Creation, WorkspaceProvisioningStore},
    domain::{InvalidDraft, WorkspaceDraft},
    laravel_membership::LaravelMembershipReader,
    membership::{self, Membership},
};

#[derive(Deserialize)]
pub(crate) struct WorkspaceParams {
    pub(super) workspace: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct ProjectParams {
    pub(super) workspace: Option<String>,
    pub(super) project_id: u64,
}

pub(super) enum ProjectTab {
    Installation,
    Appearance,
    Trackers,
    Webhooks,
}

impl ProjectTab {
    const fn query_value(self) -> &'static str {
        match self {
            Self::Installation => "installation",
            Self::Appearance => "appearance",
            Self::Trackers => "trackers",
            Self::Webhooks => "webhooks",
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct OriginParams {
    pub(super) workspace: Option<String>,
    pub(super) project_id: u64,
    pub(super) origin_id: u64,
}

#[derive(Deserialize)]
pub(crate) struct FeedbackParams {
    pub(super) workspace: Option<String>,
    pub(super) project_id: u64,
    pub(super) feedback_id: u64,
}

#[derive(Deserialize)]
pub(crate) struct DuplicateFeedbackParams {
    pub(super) workspace: Option<String>,
    pub(super) project_id: u64,
    pub(super) feedback_id: u64,
    pub(super) related_feedback_id: u64,
}

#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct PrivateWorkspace(Membership);

pub(crate) async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let workspaces = PrivateWorkspace::listed(user.id).await?;
    share_navigation(&user, None, &workspaces)?;
    let invitation_workspaces = if crate::config::invitations::enabled() {
        workspaces
            .iter()
            .filter(|workspace| workspace.can_manage_invitations())
            .map(|workspace| workspace.0.slug.as_str())
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    Ok(inertia::render(
        "Workspaces/Index",
        props! {
            workspaces, invitationWorkspaces => invitation_workspaces,
            canManageBeta => workspace_provisioning::allowed(user.id) && crate::beta_waitlist::pages::enabled(),
        },
    ))
}

pub(super) async fn listed_for_beta(user: &User) -> laravel::Result<Vec<serde_json::Value>> {
    let workspaces = PrivateWorkspace::listed(user.id).await?;
    share_navigation(user, None, &workspaces)?;
    Ok(workspaces
        .iter()
        .filter(|workspace| workspace.can_manage_invitations())
        .map(
            |workspace| json!({ "id": workspace.0.id.to_string(), "slug": workspace.0.slug, "name": workspace.0.name }),
        )
        .collect())
}

pub(super) async fn share_index_navigation(user: &User) -> laravel::Result<()> {
    share_navigation(user, None, &PrivateWorkspace::listed(user.id).await?)
}

pub(super) async fn has_active_membership(user_id: u64) -> laravel::Result<bool> {
    Ok(!PrivateWorkspace::listed(user_id).await?.is_empty())
}

fn share_navigation(user: &User, active: Option<&PrivateWorkspace>, items: &[PrivateWorkspace]) -> laravel::Result<()> {
    inertia::share(
        "workspaceNavigation",
        json!({
            "active": active,
            "items": items,
        "canCreate": workspace_provisioning::allowed(user.id),
            "canManageInvitations": active.is_some_and(PrivateWorkspace::can_manage_invitations)
                && crate::config::invitations::enabled(),
            "account": { "name": user.name, "email": user.email },
            "appVersion": env!("CARGO_PKG_VERSION"),
        }),
    )
}

impl PrivateWorkspace {
    async fn listed(user_id: u64) -> laravel::Result<Vec<Self>> {
        Ok(membership::visible(&LaravelMembershipReader, user_id)
            .await?
            .into_iter()
            .map(Self)
            .collect())
    }

    pub(super) async fn remembered_path(user_id: u64, slug: &str) -> laravel::Result<Option<String>> {
        Ok(membership::select(&LaravelMembershipReader, user_id, Some(slug))
            .await?
            .map(|workspace| format!("/w/{}/dashboard", workspace.slug)))
    }

    pub(super) async fn has_multiple(user_id: u64) -> laravel::Result<bool> {
        membership::multiple(&LaravelMembershipReader, user_id).await
    }

    /// The URL identifies a workspace, never grants membership.
    pub(super) async fn for_request(user_id: u64, slug: Option<&str>) -> laravel::Result<Self> {
        membership::select(&LaravelMembershipReader, user_id, slug)
            .await?
            .map(Self)
            .ok_or_else(|| laravel::abort(404))
    }

    fn base(&self, slug: Option<&str>) -> String {
        if slug.is_some() {
            format!("/w/{}", self.0.slug)
        } else {
            String::new()
        }
    }

    pub(super) async fn share(&self, user: &User, slug: Option<&str>) -> laravel::Result<()> {
        inertia::share("workspaceBase", self.base(slug))?;
        share_navigation(user, Some(self), &Self::listed(user.id).await?)
    }

    pub(super) fn project_tab_url(&self, slug: Option<&str>, project_id: u64, tab: ProjectTab) -> String {
        format!("{}/projects/{project_id}?tab={}", self.base(slug), tab.query_value())
    }

    pub(super) fn can_manage_invitations(&self) -> bool {
        self.is_owner() && !self.0.personal
    }

    pub(super) fn invitation_workspace_id(&self) -> laravel::Result<u64> {
        if self.can_manage_invitations() {
            Ok(self.0.id)
        } else {
            Err(laravel::abort(404))
        }
    }

    pub(super) fn owner_workspace_id(&self) -> laravel::Result<u64> {
        if self.is_owner() {
            Ok(self.0.id)
        } else {
            Err(laravel::abort(404))
        }
    }

    /// Only available after resolving a membership from the authenticated account.
    pub(super) fn verified_id(&self) -> u64 {
        self.0.id
    }

    pub(super) fn is_owner(&self) -> bool {
        self.0.is_owner()
    }
}

pub(crate) struct WorkspaceCreatorOnly;

impl Middleware for WorkspaceCreatorOnly {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if !request
            .user::<User>()
            .await?
            .is_some_and(|user| workspace_provisioning::allowed(user.id))
        {
            return Err(laravel::abort(404));
        }
        Ok(next.run(request).await)
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateWorkspace {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, max_length(80))]
    pub slug: String,
}

pub(crate) async fn create_form(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    share_navigation(&user, None, &PrivateWorkspace::listed(user.id).await?)?;
    Ok(inertia::render("Workspaces/Create", props! {}))
}

pub(crate) async fn create(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<CreateWorkspace>,
) -> laravel::Result<Redirect> {
    let draft = match WorkspaceDraft::new(&form.name, &form.slug) {
        Ok(draft) => draft,
        Err(InvalidDraft::Name) => laravel::validation::invalid!(name => "Enter a workspace name."),
        Err(InvalidDraft::Slug) => laravel::validation::invalid!(slug => "Use lowercase letters, numbers and hyphens."),
    };
    match LaravelWorkspaceProvisioning.create_with_owner(&draft, user.id).await? {
        Creation::Created => Ok(Redirect::to(format!("/w/{}/dashboard", draft.slug))),
        Creation::SlugTaken => laravel::validation::invalid!(slug => "Choose a different workspace slug."),
    }
}
