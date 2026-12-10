use laravel::http::Redirect;
use laravel::model::update;
use laravel::prelude::*;
use laravel::routing::Params;

use crate::models::{Feedback, Project};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFeedbackStatus {
    #[validate(required)]
    pub status: String,
}

pub async fn update_status(
    Params((project_id, feedback_id)): Params<(u64, u64)>,
    Valid(form): Valid<UpdateFeedbackStatus>,
) -> laravel::Result<Redirect> {
    if !matches!(form.status.as_str(), "new" | "in progress" | "resolved") {
        laravel::validation::invalid!(status => "Choose new, in progress, or resolved.");
    }

    Project::find_or_fail(project_id).await?;
    let mut feedback = Feedback::find_or_fail(feedback_id).await?;
    if feedback.project_id != project_id {
        return Err(laravel::abort(404));
    }
    update!(feedback { status: &form.status }).await?;

    Ok(Redirect::back())
}
