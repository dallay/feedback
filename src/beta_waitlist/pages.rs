use laravel::config::Section;
use laravel::http::{StatusCode, client};
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const ENDPOINT: &str = "https://feedback.profiletailors.com/api/beta-waitlist-admin";

#[derive(Clone, Section)]
struct Settings {
    #[env("BETA_WAITLIST_ADMIN_TOKEN", default = "")]
    token: String,
}

#[derive(Clone, Copy)]
pub(crate) enum Failure {
    Conflict,
    Unavailable,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Inbox {
    rows: Vec<Entry>,
    counts: Counts,
    truncated: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    email: String,
    requested_at: u64,
    state: State,
    workspace: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Pending,
    Inviting,
    Queued,
    Discarded,
}

#[derive(Deserialize, Serialize)]
struct Counts {
    pending: u64,
    inviting: u64,
    queued: u64,
    discarded: u64,
}

pub(crate) fn enabled() -> bool {
    configured(&laravel::config().section::<Settings>().token)
}

fn configured(token: &str) -> bool {
    (32..=128).contains(&token.len()) && token.bytes().all(|byte| byte.is_ascii_graphic())
}

async fn send(body: Value) -> Result<client::Response, Failure> {
    let settings = laravel::config();
    let token = &settings.section::<Settings>().token;
    if !configured(token) {
        return Err(Failure::Unavailable);
    }
    client::post(ENDPOINT)
        .header("Authorization", format!("Bearer {token}"))
        .configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()))
        .timeout(4.seconds())
        .json(body)
        .await
        .map_err(|_| Failure::Unavailable)
}

pub(crate) async fn list(query: &str, state: Option<&str>) -> Result<Inbox, Failure> {
    let response = send(json!({ "action": "list", "query": query, "state": state })).await?;
    if response.status() != StatusCode::OK {
        return Err(Failure::Unavailable);
    }
    response.json().map_err(|_| Failure::Unavailable)
}

pub(crate) async fn decide(
    action: &str,
    email: &str,
    workspace: Option<u64>,
    requested_at: Option<i64>,
) -> Result<(), Failure> {
    let response =
        send(json!({ "action": action, "email": email, "workspace": workspace.map(|id| id.to_string()), "requestedAt": requested_at })).await?;
    match response.status() {
        StatusCode::NO_CONTENT => Ok(()),
        StatusCode::CONFLICT => Err(Failure::Conflict),
        _ => Err(Failure::Unavailable),
    }
}
