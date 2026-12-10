use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct Project {
    pub id: u64,
    pub name: String,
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
