use url::Url;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InvalidAnnotation {
    EmptyNote,
    InvalidIssueUrl,
}

pub(crate) enum AnnotationDraft {
    PrivateNote(String),
    IssueLink(Option<String>),
}

impl AnnotationDraft {
    pub(crate) fn validate(&self) -> Result<Annotation<'_>, InvalidAnnotation> {
        match self {
            Self::PrivateNote(body) => Annotation::private_note(body),
            Self::IssueLink(link) => Annotation::issue_link(link.as_deref()),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Annotation<'a> {
    PrivateNote(&'a str),
    IssueLink(Option<&'a str>),
}

impl<'a> Annotation<'a> {
    fn private_note(raw: &'a str) -> Result<Self, InvalidAnnotation> {
        let body = raw.trim();
        if body.is_empty() {
            return Err(InvalidAnnotation::EmptyNote);
        }
        Ok(Self::PrivateNote(body))
    }

    fn issue_link(raw: Option<&'a str>) -> Result<Self, InvalidAnnotation> {
        if raw.is_some_and(|url| !is_supported_issue_url(url)) {
            return Err(InvalidAnnotation::InvalidIssueUrl);
        }
        Ok(Self::IssueLink(raw))
    }
}

fn is_supported_issue_url(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };

    if url.scheme() != "https"
        || url.username() != ""
        || url.password().is_some()
        || url.port().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return false;
    }

    let Some(segments) = url.path_segments() else {
        return false;
    };
    let segments = segments.collect::<Vec<_>>();

    match (url.host_str(), segments.as_slice()) {
        (Some("github.com"), [owner, repository, "issues", number]) => {
            is_url_segment(owner) && is_url_segment(repository) && number.parse::<u64>().is_ok_and(|number| number > 0)
        }
        (Some("linear.app"), [workspace, "issue", identifier])
        | (Some("linear.app"), [workspace, "issue", identifier, _]) => {
            is_url_segment(workspace) && is_linear_issue_identifier(identifier)
        }
        _ => false,
    }
}

fn is_url_segment(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
}

fn is_linear_issue_identifier(value: &str) -> bool {
    let Some((team, number)) = value.split_once('-') else {
        return false;
    };

    is_url_segment(team) && !number.is_empty() && number.parse::<u64>().is_ok_and(|number| number > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_notes_without_changing_internal_text() {
        assert_eq!(
            Annotation::private_note("  Please check  settings.\n"),
            Ok(Annotation::PrivateNote("Please check  settings."))
        );
        assert_eq!(Annotation::private_note(" \t\n "), Err(InvalidAnnotation::EmptyNote));
    }

    #[test]
    fn a_missing_link_removes_it_and_supported_links_keep_the_original() {
        assert_eq!(Annotation::issue_link(None), Ok(Annotation::IssueLink(None)));
        for link in [
            "https://github.com/acme/private_project/issues/3",
            "https://linear.app/acme/issue/BETA-15",
            "https://linear.app/acme/issue/BETA-15/fix-it",
        ] {
            assert_eq!(
                Annotation::issue_link(Some(link)),
                Ok(Annotation::IssueLink(Some(link)))
            );
        }
    }

    #[test]
    fn rejects_non_issue_urls_and_disallowed_parts() {
        for link in [
            "",
            "http://github.com/acme/product/issues/9",
            "https://user:pass@github.com/acme/product/issues/9",
            "https://github.com:8043/acme/product/issues/9",
            "https://github.com/acme/product/issues/9?from=search",
            "https://github.com/acme/product/issues/9#details",
            "https://github.com/acme/product/pull/9",
            "https://github.com/acme/product/issues/0",
            "https://github.com.example/acme/product/issues/9",
            "https://github.com/acme%2Fgroup/product/issues/9",
            "https://linear.app/acme/issue/INVALID",
            "https://linear.app/acme/issue/TEAM-no",
        ] {
            assert_eq!(
                Annotation::issue_link(Some(link)),
                Err(InvalidAnnotation::InvalidIssueUrl)
            );
        }
    }
}
