#[derive(Debug, Default, Eq, PartialEq)]
pub(crate) struct ProjectTrackers {
    pub(crate) github_repository: Option<String>,
    pub(crate) linear_workspace: Option<String>,
    pub(crate) linear_team_key: Option<String>,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum TrackerIssueKind {
    InvalidGithubRepository,
    InvalidLinearWorkspace,
    LinearWorkspaceRequired,
    InvalidLinearTeamKey,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct TrackerIssue {
    pub(crate) field: &'static str,
    pub(crate) kind: TrackerIssueKind,
}

pub(crate) struct ValidatedProjectTrackers(ProjectTrackers);

impl ValidatedProjectTrackers {
    pub(crate) fn into_trackers(self) -> ProjectTrackers {
        self.0
    }
}

impl ProjectTrackers {
    pub(crate) fn validate(self) -> Result<ValidatedProjectTrackers, Vec<TrackerIssue>> {
        let github_repository = normalize_optional(self.github_repository);
        let linear_workspace = normalize_optional(self.linear_workspace);
        let linear_team_key = normalize_optional(self.linear_team_key);

        let mut issues = Vec::new();

        if let Some(repository) = github_repository.as_deref()
            && !is_valid_github_repository(repository)
        {
            issues.push(TrackerIssue {
                field: "github_repository",
                kind: TrackerIssueKind::InvalidGithubRepository,
            });
        }

        if let Some(workspace) = linear_workspace.as_deref() {
            if !is_valid_segment(workspace, 100) {
                issues.push(TrackerIssue {
                    field: "linear_workspace",
                    kind: TrackerIssueKind::InvalidLinearWorkspace,
                });
            }
        } else if linear_team_key.is_some() {
            issues.push(TrackerIssue {
                field: "linear_workspace",
                kind: TrackerIssueKind::LinearWorkspaceRequired,
            });
        }

        if let Some(team_key) = linear_team_key.as_deref()
            && !is_valid_segment(team_key, 32)
        {
            issues.push(TrackerIssue {
                field: "linear_team_key",
                kind: TrackerIssueKind::InvalidLinearTeamKey,
            });
        }

        if !issues.is_empty() {
            return Err(issues);
        }

        Ok(ValidatedProjectTrackers(Self {
            github_repository,
            linear_workspace,
            linear_team_key,
        }))
    }
}

fn normalize_optional(value: Option<String>) -> Option<String> {
    value
        .map(|raw| raw.trim().to_owned())
        .filter(|trimmed| !trimmed.is_empty())
}

fn is_valid_github_repository(value: &str) -> bool {
    if value.len() > 200 {
        return false;
    }
    let Some((owner, repository)) = value.split_once('/') else {
        return false;
    };
    if repository.contains('/') {
        return false;
    }
    is_valid_segment(owner, 100) && is_valid_segment(repository, 100)
}

fn is_valid_segment(value: &str, max_length: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_length
        && value != "."
        && value != ".."
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_targets_and_trims_or_clears_blank_values() {
        let valid = ProjectTrackers {
            github_repository: Some("  acme/web-app.2_0  ".into()),
            linear_workspace: Some(" acme-eng ".into()),
            linear_team_key: Some(" ENG ".into()),
        }
        .validate()
        .unwrap()
        .into_trackers();

        assert_eq!(valid.github_repository.as_deref(), Some("acme/web-app.2_0"));
        assert_eq!(valid.linear_workspace.as_deref(), Some("acme-eng"));
        assert_eq!(valid.linear_team_key.as_deref(), Some("ENG"));

        let cleared = ProjectTrackers {
            github_repository: Some("   ".into()),
            linear_workspace: Some(String::new()),
            linear_team_key: None,
        }
        .validate()
        .unwrap()
        .into_trackers();

        assert_eq!(cleared, ProjectTrackers::default());
    }

    #[test]
    fn accepts_linear_workspace_without_team_key() {
        let valid = ProjectTrackers {
            github_repository: None,
            linear_workspace: Some("acme".into()),
            linear_team_key: None,
        }
        .validate()
        .unwrap()
        .into_trackers();

        assert_eq!(valid.linear_workspace.as_deref(), Some("acme"));
        assert_eq!(valid.linear_team_key, None);
    }

    #[test]
    fn rejects_invalid_github_repositories_including_urls_credentials_and_queries() {
        for invalid in [
            "acme",
            "/acme/repo",
            "acme/repo/",
            "acme/repo/issues",
            "https://github.com/acme/repo",
            "http://github.com/acme/repo",
            "user:pass@github.com/acme/repo",
            "acme/repo?title=bug",
            "acme/repo#section",
            "acme/repo name",
            "acme%2Fgroup/repo",
            "./repo",
            "acme/..",
            &format!("{}/repo", "a".repeat(101)),
        ] {
            let Err(issues) = (ProjectTrackers {
                github_repository: Some(invalid.into()),
                ..ProjectTrackers::default()
            })
            .validate() else {
                panic!("expected invalid github_repository to fail: {invalid}");
            };
            assert_eq!(
                issues,
                vec![TrackerIssue {
                    field: "github_repository",
                    kind: TrackerIssueKind::InvalidGithubRepository,
                }]
            );
        }
    }

    #[test]
    fn rejects_invalid_linear_workspace_and_team_key_and_requires_workspace_for_team() {
        for invalid in [
            "https://linear.app/acme",
            "user:pass@acme",
            "acme/team",
            "acme?foo=bar",
            "acme#frag",
            "acme corp",
            "..",
            &"w".repeat(101),
        ] {
            let Err(issues) = (ProjectTrackers {
                linear_workspace: Some(invalid.into()),
                ..ProjectTrackers::default()
            })
            .validate() else {
                panic!("expected invalid linear_workspace to fail: {invalid}");
            };
            assert_eq!(
                issues,
                vec![TrackerIssue {
                    field: "linear_workspace",
                    kind: TrackerIssueKind::InvalidLinearWorkspace,
                }]
            );
        }

        let Err(missing_workspace) = (ProjectTrackers {
            github_repository: None,
            linear_workspace: None,
            linear_team_key: Some("ENG".into()),
        })
        .validate() else {
            panic!("expected missing linear_workspace with team key to fail");
        };
        assert_eq!(
            missing_workspace,
            vec![TrackerIssue {
                field: "linear_workspace",
                kind: TrackerIssueKind::LinearWorkspaceRequired,
            }]
        );

        for invalid_team in ["ENG/sub", "ENG?x=1", "ENG#1", "ENG 1", "..", &"T".repeat(33)] {
            let Err(issues) = (ProjectTrackers {
                github_repository: None,
                linear_workspace: Some("acme".into()),
                linear_team_key: Some(invalid_team.into()),
            })
            .validate() else {
                panic!("expected invalid linear_team_key to fail: {invalid_team}");
            };
            assert_eq!(
                issues,
                vec![TrackerIssue {
                    field: "linear_team_key",
                    kind: TrackerIssueKind::InvalidLinearTeamKey,
                }]
            );
        }
    }
}
