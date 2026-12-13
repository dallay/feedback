use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct FeedbackStatusEvent {
    pub id: u64,
    pub feedback_id: u64,
    #[serde(skip)]
    pub workspace_id: Option<u64>,
    pub previous_status: String,
    pub new_status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
