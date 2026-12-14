use laravel::config::Section;

#[derive(Clone, Section)]
struct WorkspaceProvisioning {
    #[env("WORKSPACE_CREATOR_USER_ID", default = 0)]
    user_id: u64,
}

pub(crate) fn allowed(user_id: u64) -> bool {
    crate::workspace_provisioning::application::can_provision(
        laravel::config().section::<WorkspaceProvisioning>().user_id,
        user_id,
    )
}
