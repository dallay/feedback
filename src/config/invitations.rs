use laravel::config::Section;

#[derive(Clone, Section)]
pub(crate) struct Invitations {
    #[env("WORKSPACE_INVITATIONS_ENABLED", default = false)]
    pub(crate) enabled: bool,
}

pub(crate) fn enabled() -> bool {
    laravel::config().section::<Invitations>().enabled
}
