use laravel::model::model;
use laravel::time::Timestamp;

use crate::feedback::domain::reproduction_context::{ReproductionContext, Viewport};

#[model]
pub struct Feedback {
    pub id: u64,
    pub project_id: u64,
    pub canonical_feedback_id: Option<u64>,
    #[serde(skip)]
    pub workspace_id: Option<u64>,
    pub message: String,
    pub category: Option<String>,
    pub email: Option<String>,
    pub reply_consent_at: Option<Timestamp>,
    pub external_issue_url: Option<String>,
    #[serde(skip)]
    pub reproduction_path: Option<String>,
    #[serde(skip)]
    pub reproduction_app_version: Option<String>,
    #[serde(skip)]
    pub reproduction_viewport_width: Option<i32>,
    #[serde(skip)]
    pub reproduction_viewport_height: Option<i32>,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Feedback {
    pub fn reproduction_context(&self) -> Option<ReproductionContext> {
        let viewport = match (self.reproduction_viewport_width, self.reproduction_viewport_height) {
            (Some(width), Some(height)) => Some(Viewport {
                width: u16::try_from(width).ok()?,
                height: u16::try_from(height).ok()?,
            }),
            (None, None) => None,
            _ => return None,
        };
        let context = ReproductionContext {
            page_path: self.reproduction_path.clone(),
            app_version: self.reproduction_app_version.clone(),
            viewport,
        };

        (!context.is_empty() && context.is_valid()).then_some(context)
    }
}
