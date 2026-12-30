use laravel::config::Section;
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

#[derive(Clone, Section)]
struct ImpeccableLiveConfig {
    #[env("IMPECCABLE_LIVE_TOKEN")]
    token: Option<String>,
}

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let is_local_development = laravel::config().app.env.is_local();
        let live_token = if is_local_development {
            laravel::config().section::<ImpeccableLiveConfig>().token.clone()
        } else {
            None
        };

        let status = if request.path().starts_with("/embed/") {
            None
        } else {
            request
                .session()
                .ok()
                .and_then(|session| session.get::<String>("status"))
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            isLocalDevelopment => is_local_development,
            impeccableLiveToken => live_token,
            status => status,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
