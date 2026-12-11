use laravel::http::Redirect;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::routing::Params;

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
