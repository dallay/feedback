use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct FeedbackNote {
    pub id: u64,
    pub feedback_id: u64,
    #[serde(skip)]
    pub workspace_id: Option<u64>,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
