use laravel::config::Section;
use laravel::http::client;
use laravel::time::ToSpan;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use url::Url;

const SITEVERIFY: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
const ACTION: &str = "widget_feedback";

#[derive(Clone, Section)]
struct WidgetTurnstile {
    #[env("WIDGET_TURNSTILE_SITE_KEY", default = "")]
    site_key: String,
    #[env("WIDGET_TURNSTILE_SECRET", default = "")]
    secret: String,
}

pub(crate) enum VerificationError {
    Rejected,
    Unavailable,
}

fn configuration(settings: &WidgetTurnstile) -> Result<Option<&WidgetTurnstile>, VerificationError> {
    match (settings.site_key.trim().is_empty(), settings.secret.trim().is_empty()) {
        (true, true) => Ok(None),
        (false, false) => Ok(Some(settings)),
        _ => Err(VerificationError::Unavailable),
    }
}

/// Only the public key belongs in the iframe props.
pub(crate) fn site_key() -> Result<Option<String>, VerificationError> {
    let config = laravel::config();
    configuration(config.section::<WidgetTurnstile>())
        .map(|settings| settings.map(|settings| settings.site_key.trim().to_owned()))
}

#[derive(Deserialize)]
struct Verification {
    success: bool,
    hostname: Option<String>,
    action: Option<String>,
}

/// Follow the browser-origin and rate-limit checks, but run before any feedback write.
pub(crate) async fn verify(token: Option<&str>) -> Result<(), VerificationError> {
    let config = laravel::config();
    let Some(settings) = configuration(config.section::<WidgetTurnstile>())? else {
        return Ok(());
    };
    let token = token
        .filter(|value| !value.trim().is_empty() && value.len() <= 2048)
        .ok_or(VerificationError::Rejected)?;
    let application_url = Url::parse(&config.app.url).map_err(|_| VerificationError::Unavailable)?;
    let hostname = application_url.host_str().ok_or(VerificationError::Unavailable)?;

    let response = client::post(SITEVERIFY)
        .configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()))
        .timeout(4.seconds())
        .json(json!({ "secret": settings.secret.trim(), "response": token }))
        .await
        .map_err(|_| VerificationError::Unavailable)?;
    if !response.successful() {
        return Err(VerificationError::Unavailable);
    }
    let proof: Verification = response.json().map_err(|_| VerificationError::Unavailable)?;
    if !proof.success
        || proof.action.as_deref() != Some(ACTION)
        || !proof
            .hostname
            .as_deref()
            .is_some_and(|host| host.eq_ignore_ascii_case(hostname))
    {
        return Err(VerificationError::Rejected);
    }

    // Siteverify's replay detection is eventually consistent. Claim a digest atomically
    // in the configured cache (shared across replicas in production) before persisting.
    let key = format!("widget-turnstile:{}", hex::encode(Sha256::digest(token)));
    if !laravel::cache::add(&key, true, 5.minutes())
        .await
        .map_err(|_| VerificationError::Unavailable)?
    {
        return Err(VerificationError::Rejected);
    }
    Ok(())
}
