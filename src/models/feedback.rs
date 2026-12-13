use laravel::model::model;
use laravel::time::Timestamp;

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
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
