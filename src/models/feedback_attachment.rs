use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct FeedbackAttachment {
    pub id: u64,
    pub feedback_id: u64,
    #[serde(skip)]
    pub workspace_id: Option<u64>,
    #[serde(skip)]
    pub disk: String,
    #[serde(skip)]
    pub storage_key: String,
    pub content_type: String,
    pub size_bytes: u64,
    pub width: u32,
    pub height: u32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
