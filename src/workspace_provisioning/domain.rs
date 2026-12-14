/// Validated input for an empty workspace, independent of HTTP and storage.
pub(crate) struct WorkspaceDraft<'a> {
    pub(crate) name: &'a str,
    pub(crate) slug: &'a str,
}

pub(crate) enum InvalidDraft {
    Name,
    Slug,
}

impl<'a> WorkspaceDraft<'a> {
    pub(crate) fn new(name: &'a str, slug: &'a str) -> Result<Self, InvalidDraft> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
            return Err(InvalidDraft::Name);
        }
        if !valid_slug(slug) || slug == "legacy" {
            return Err(InvalidDraft::Slug);
        }
        Ok(Self { name, slug })
    }
}

/// Slugs can be embedded as a single URL path segment without escaping.
pub(crate) fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 80
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}
