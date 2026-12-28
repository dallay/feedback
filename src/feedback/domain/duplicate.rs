#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DuplicateCandidateSearch {
    pub(crate) text: Option<String>,
    pub(crate) exact_id: Option<u64>,
}

impl DuplicateCandidateSearch {
    pub(crate) const MAX_RESULTS: u64 = 20;

    pub(crate) fn parse(raw: Option<&str>) -> Self {
        let Some(trimmed) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
            return Self {
                text: None,
                exact_id: None,
            };
        };

        let id_candidate = trimmed.strip_prefix('#').unwrap_or(trimmed);
        let exact_id = id_candidate.parse::<u64>().ok().filter(|id| *id >= 1);

        Self {
            text: Some(trimmed.to_owned()),
            exact_id,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DuplicateAction {
    Group,
    Ungroup,
}

#[derive(Clone, Copy)]
pub(crate) struct DuplicateEdit {
    pub(crate) canonical_id: u64,
    pub(crate) related_id: u64,
    pub(crate) action: DuplicateAction,
}

impl DuplicateEdit {
    /// Grouping a report into itself fails before reading the related report.
    pub(crate) fn is_self_group(self) -> bool {
        self.action == DuplicateAction::Group && self.canonical_id == self.related_id
    }

    pub(crate) fn allows_current_parents(self, canonical_parent: Option<u64>, related_parent: Option<u64>) -> bool {
        canonical_parent.is_none()
            && match self.action {
                DuplicateAction::Group => related_parent.is_none(),
                DuplicateAction::Ungroup => related_parent == Some(self.canonical_id),
            }
    }

    pub(crate) fn new_parent(self) -> Option<u64> {
        (self.action == DuplicateAction::Group).then_some(self.canonical_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouping_requires_two_roots_and_sets_the_canonical_parent() {
        let group = DuplicateEdit {
            canonical_id: 15,
            related_id: 18,
            action: DuplicateAction::Group,
        };
        assert!(!group.is_self_group());
        assert!(
            DuplicateEdit {
                related_id: 15,
                ..group
            }
            .is_self_group()
        );
        assert!(group.allows_current_parents(None, None));
        assert!(!group.allows_current_parents(Some(2), None));
        assert!(!group.allows_current_parents(None, Some(15)));
        assert_eq!(group.new_parent(), Some(15));
    }

    #[test]
    fn ungrouping_requires_the_current_canonical_parent_and_clears_the_link() {
        let ungroup = DuplicateEdit {
            canonical_id: 15,
            related_id: 18,
            action: DuplicateAction::Ungroup,
        };
        assert!(!ungroup.is_self_group());
        assert!(ungroup.allows_current_parents(None, Some(15)));
        assert!(!ungroup.allows_current_parents(None, Some(5)));
        assert!(!ungroup.allows_current_parents(None, None));
        assert!(!ungroup.allows_current_parents(Some(5), Some(15)));
        assert_eq!(ungroup.new_parent(), None);
    }

    #[test]
    fn candidate_search_parses_empty_text_and_hash_prefixed_ids() {
        assert_eq!(
            DuplicateCandidateSearch::parse(None),
            DuplicateCandidateSearch {
                text: None,
                exact_id: None,
            }
        );
        assert_eq!(
            DuplicateCandidateSearch::parse(Some("   ")),
            DuplicateCandidateSearch {
                text: None,
                exact_id: None,
            }
        );
        assert_eq!(
            DuplicateCandidateSearch::parse(Some("  blank screen  ")),
            DuplicateCandidateSearch {
                text: Some("blank screen".to_owned()),
                exact_id: None,
            }
        );
        assert_eq!(
            DuplicateCandidateSearch::parse(Some("42")),
            DuplicateCandidateSearch {
                text: Some("42".to_owned()),
                exact_id: Some(42),
            }
        );
        assert_eq!(
            DuplicateCandidateSearch::parse(Some(" #42 ")),
            DuplicateCandidateSearch {
                text: Some("#42".to_owned()),
                exact_id: Some(42),
            }
        );
        assert_eq!(
            DuplicateCandidateSearch::parse(Some("#0")),
            DuplicateCandidateSearch {
                text: Some("#0".to_owned()),
                exact_id: None,
            }
        );
        assert_eq!(
            DuplicateCandidateSearch::parse(Some("#")),
            DuplicateCandidateSearch {
                text: Some("#".to_owned()),
                exact_id: None,
            }
        );
    }
}
