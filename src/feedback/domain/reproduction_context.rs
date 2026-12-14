use serde::{Deserialize, Serialize};

const MAX_PAGE_PATH_LENGTH: usize = 512;
const MAX_APP_VERSION_LENGTH: usize = 64;
const MAX_VIEWPORT_DIMENSION: u16 = 10_000;
const MIN_VIEWPORT_DIMENSION: u16 = 100;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReproductionContext {
    pub page_path: Option<String>,
    pub app_version: Option<String>,
    pub viewport: Option<Viewport>,
}

impl ReproductionContext {
    pub fn is_empty(&self) -> bool {
        self.page_path.is_none() && self.app_version.is_none() && self.viewport.is_none()
    }

    pub fn is_valid(&self) -> bool {
        self.page_path.as_deref().is_none_or(is_safe_page_path)
            && self.app_version.as_deref().is_none_or(is_safe_app_version)
            && self.viewport.as_ref().is_none_or(Viewport::is_valid)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Viewport {
    pub width: u16,
    pub height: u16,
}

impl Viewport {
    fn is_valid(&self) -> bool {
        [self.width, self.height].into_iter().all(|dimension| {
            (MIN_VIEWPORT_DIMENSION..=MAX_VIEWPORT_DIMENSION).contains(&dimension) && dimension % 100 == 0
        })
    }
}

fn is_safe_page_path(value: &str) -> bool {
    if value.len() > MAX_PAGE_PATH_LENGTH
        || !value.starts_with('/')
        || value.starts_with("//")
        || value.contains(['?', '#', '\\', '%'])
        || value.chars().any(char::is_control)
    {
        return false;
    }

    if value == "/" {
        return true;
    }

    let path = value.strip_suffix('/').unwrap_or(value);
    path[1..].split('/').all(is_safe_path_segment)
}

fn is_safe_path_segment(value: &str) -> bool {
    if let Some(parameter) = value.strip_prefix(':') {
        let mut characters = parameter.chars();
        characters
            .next()
            .is_some_and(|character| character.is_ascii_alphabetic())
            && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
    } else {
        !value.is_empty()
            && value
                .chars()
                .all(|character| character.is_ascii_alphabetic() || matches!(character, '-' | '_'))
    }
}

fn is_safe_app_version(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_APP_VERSION_LENGTH
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_' | '+'))
}
