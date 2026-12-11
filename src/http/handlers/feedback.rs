use laravel::http::Redirect;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::routing::Params;
use url::Url;

use crate::models::{Feedback, FeedbackNote, FeedbackStatusEvent, Project};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFeedbackStatus {
    #[validate(required)]
    pub status: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreFeedbackNote {
    #[validate(required, max_length(2000))]
    pub body: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFeedbackIssueLink {
    #[validate(max_length(512))]
    pub external_issue_url: Option<String>,
}

pub async fn show(Params((project_id, feedback_id)): Params<(u64, u64)>) -> laravel::Result<Page> {
    let project = Project::find_or_fail(project_id).await?;
    let feedback = feedback_in_project(project_id, feedback_id).await?;
    let notes = FeedbackNote::query()
        .filter(FeedbackNote::feedback_id.eq(feedback.id))
        .order_by(FeedbackNote::created_at.asc())
        .order_by(FeedbackNote::id.asc())
        .get()
        .await?;
    let status_events = FeedbackStatusEvent::query()
        .filter(FeedbackStatusEvent::feedback_id.eq(feedback.id))
        .order_by(FeedbackStatusEvent::created_at.asc())
        .order_by(FeedbackStatusEvent::id.asc())
        .get()
        .await?;
    Ok(inertia::render(
        "Feedback/Show",
        props! {
            projectName => project.name,
            feedback,
            notes,
            statusEvents => status_events,
        },
    ))
}

pub async fn store_note(
    Params((project_id, feedback_id)): Params<(u64, u64)>,
    Valid(form): Valid<StoreFeedbackNote>,
) -> laravel::Result<Redirect> {
    let feedback = feedback_in_project(project_id, feedback_id).await?;
    let body = form.body.trim();
    if body.is_empty() {
        laravel::validation::invalid!(body => "Enter a private note.");
    }

    create!(FeedbackNote {
        feedback_id: feedback.id,
        body,
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn update_issue_link(
    Params((project_id, feedback_id)): Params<(u64, u64)>,
    Valid(form): Valid<UpdateFeedbackIssueLink>,
) -> laravel::Result<Redirect> {
    let mut feedback = feedback_in_project(project_id, feedback_id).await?;

    if let Some(issue_url) = form.external_issue_url.as_deref()
        && !is_supported_issue_url(issue_url)
    {
        laravel::validation::invalid!(external_issue_url => "Enter a valid HTTPS GitHub or Linear issue URL.");
    }

    update!(feedback {
        external_issue_url: &form.external_issue_url
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn update_status(
    Params((project_id, feedback_id)): Params<(u64, u64)>,
    Valid(form): Valid<UpdateFeedbackStatus>,
) -> laravel::Result<Redirect> {
    if !matches!(form.status.as_str(), "new" | "in progress" | "resolved") {
        laravel::validation::invalid!(status => "Choose new, in progress, or resolved.");
    }

    let mut feedback = feedback_in_project(project_id, feedback_id).await?;
    if feedback.status != form.status {
        let previous_status = feedback.status.clone();
        update!(feedback { status: &form.status }).await?;
        create!(FeedbackStatusEvent {
            feedback_id: feedback.id,
            previous_status: &previous_status,
            new_status: &form.status,
        })
        .await?;
    }

    Ok(Redirect::back())
}

async fn feedback_in_project(project_id: u64, feedback_id: u64) -> laravel::Result<Feedback> {
    Project::find_or_fail(project_id).await?;
    let feedback = Feedback::find_or_fail(feedback_id).await?;
    if feedback.project_id != project_id {
        return Err(laravel::abort(404));
    }

    Ok(feedback)
}

fn is_supported_issue_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };

    if url.scheme() != "https"
        || url.username() != ""
        || url.password().is_some()
        || url.port().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return false;
    }

    let Some(segments) = url.path_segments() else {
        return false;
    };
    let segments = segments.collect::<Vec<_>>();

    match (url.host_str(), segments.as_slice()) {
        (Some("github.com"), [owner, repository, "issues", number]) => {
            is_url_segment(owner) && is_url_segment(repository) && number.parse::<u64>().is_ok_and(|number| number > 0)
        }
        (Some("linear.app"), [workspace, "issue", identifier])
        | (Some("linear.app"), [workspace, "issue", identifier, _]) => {
            is_url_segment(workspace) && is_linear_issue_identifier(identifier)
        }
        _ => false,
    }
}

fn is_url_segment(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
}

fn is_linear_issue_identifier(value: &str) -> bool {
    let Some((team, number)) = value.split_once('-') else {
        return false;
    };

    is_url_segment(team) && !number.is_empty() && number.parse::<u64>().is_ok_and(|number| number > 0)
}
