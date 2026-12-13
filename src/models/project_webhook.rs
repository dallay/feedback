use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct ProjectWebhook {
    pub id: u64,
    #[serde(skip)]
    pub workspace_id: Option<u64>,
    pub project_id: u64,
    pub endpoint_url: String,
    #[serde(skip)]
    pub secret_ciphertext: String,
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
