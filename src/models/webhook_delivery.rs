use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct WebhookDelivery {
    pub id: u64,
    #[serde(skip)]
    pub workspace_id: Option<u64>,
    pub project_webhook_id: u64,
    pub project_id: u64,
    pub feedback_id: u64,
    pub event_type: String,
    pub category: Option<String>,
    pub previous_status: Option<String>,
    pub status: String,
    pub delivery_status: String,
    #[serde(skip)]
    pub dispatch_generation: i64,
    pub attempts: i32,
    pub failure_detail: Option<String>,
    pub delivery_started_at: Option<Timestamp>,
    pub delivered_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
