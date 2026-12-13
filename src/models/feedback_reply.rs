use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct FeedbackReply {
    pub id: u64,
    pub feedback_id: u64,
    #[serde(skip)]
    pub workspace_id: Option<u64>,
    pub idempotency_key: String,
    pub to_email: String,
    pub subject: String,
    pub body: String,
    pub status: String,
    pub provider_message_id: Option<String>,
    pub failure_detail: Option<String>,
    pub delivery_attempts: i32,
    pub delivery_started_at: Option<Timestamp>,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
