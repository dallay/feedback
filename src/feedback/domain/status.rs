/// The states a workspace member can choose for a report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FeedbackStatus {
    New,
    InProgress,
    Resolved,
}

impl FeedbackStatus {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "new" => Some(Self::New),
            "in progress" => Some(Self::InProgress),
            "resolved" => Some(Self::Resolved),
            _ => None,
        }
    }

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::InProgress => "in progress",
            Self::Resolved => "resolved",
        }
    }

    /// Compare against the locked persisted value. Keep old values verbatim in history.
    pub(crate) fn changes(self, current: &str) -> bool {
        self.as_str() != current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_supported_statuses_parse_and_round_trip() {
        for value in ["new", "in progress", "resolved"] {
            assert_eq!(FeedbackStatus::parse(value).unwrap().as_str(), value);
        }
        for value in ["", "Resolved", " new", "closed"] {
            assert!(FeedbackStatus::parse(value).is_none());
        }
    }

    #[test]
    fn unchanged_statuses_have_no_transition() {
        assert!(!FeedbackStatus::New.changes("new"));
        assert!(!FeedbackStatus::InProgress.changes("in progress"));
        assert!(!FeedbackStatus::Resolved.changes("resolved"));
        assert!(FeedbackStatus::Resolved.changes("in progress"));
        assert!(FeedbackStatus::New.changes("legacy state"));
    }
}
