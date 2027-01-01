use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct Project {
    pub id: u64,
    #[serde(skip)]
    pub workspace_id: Option<u64>,
    pub name: String,
    pub button_label_en: Option<String>,
    pub button_label_es: Option<String>,
    pub button_background_color: Option<String>,
    pub button_text_color: Option<String>,
    pub button_radius: Option<String>,
    pub button_position: Option<String>,
    pub panel_background_color: Option<String>,
    pub panel_text_color: Option<String>,
    pub panel_accent_color: Option<String>,
    pub panel_width: Option<i64>,
    pub github_repository: Option<String>,
    pub linear_workspace: Option<String>,
    pub linear_team_key: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Project)]
pub struct ProjectFactory;

impl ProjectFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Project> {
        create!(Project { name: "Test project" })
    }
}
