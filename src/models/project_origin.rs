use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct ProjectOrigin {
    pub id: u64,
    pub project_id: u64,
    #[serde(skip)]
    pub workspace_id: Option<u64>,
    pub origin: String,
    pub last_seen_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
