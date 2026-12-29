use crate::feedback::domain::status::FeedbackStatus;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InboxCategory<'a> {
    All,
    Uncategorized,
    Named(&'a str),
}

impl InboxCategory<'_> {
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::All => "all",
            Self::Uncategorized => "uncategorized",
            Self::Named(category) => category,
        }
    }
}

pub(crate) struct InboxFilters<'a> {
    pub(crate) status: Option<FeedbackStatus>,
    pub(crate) category: InboxCategory<'a>,
    pub(crate) search: Option<&'a str>,
}

impl<'a> InboxFilters<'a> {
    pub(crate) fn from_query(status: Option<&str>, category: Option<&'a str>, search: Option<&'a str>) -> Self {
        Self {
            status: status.and_then(FeedbackStatus::parse),
            category: match category {
                Some("uncategorized") => InboxCategory::Uncategorized,
                Some(category @ ("bug" | "feature" | "question" | "praise")) => InboxCategory::Named(category),
                _ => InboxCategory::All,
            },
            search: search.map(str::trim).filter(|search| !search.is_empty()),
        }
    }

    pub(crate) fn selected_status(&self) -> &'static str {
        self.status.map_or("all", FeedbackStatus::as_str)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MetricsRange {
    Week,
    Month,
    Quarter,
}

impl From<Option<&str>> for MetricsRange {
    fn from(value: Option<&str>) -> Self {
        match value {
            Some("7") => Self::Week,
            Some("90") => Self::Quarter,
            _ => Self::Month,
        }
    }
}

impl MetricsRange {
    pub(crate) const fn days(self) -> i32 {
        match self {
            Self::Week => 7,
            Self::Month => 30,
            Self::Quarter => 90,
        }
    }
}

pub(crate) trait DashboardReader {
    type Inbox;
    type Metrics;
    type Error;

    async fn read_inbox(&self, filters: &InboxFilters<'_>) -> Result<Self::Inbox, Self::Error>;
    async fn read_metrics(&self, range: MetricsRange) -> Result<Self::Metrics, Self::Error>;
}

pub(crate) async fn load_dashboard<'a, R: DashboardReader>(
    reader: &R,
    status: Option<&str>,
    category: Option<&'a str>,
    search: Option<&'a str>,
    days: Option<&str>,
) -> Result<(R::Inbox, InboxFilters<'a>, MetricsRange), R::Error> {
    let filters = InboxFilters::from_query(status, category, search);
    let range = MetricsRange::from(days);
    let inbox = reader.read_inbox(&filters).await?;
    Ok((inbox, filters, range))
}

pub(crate) async fn load_dashboard_metrics<R: DashboardReader>(
    reader: &R,
    range: MetricsRange,
) -> Result<R::Metrics, R::Error> {
    reader.read_metrics(range).await
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Reader;

    impl DashboardReader for Reader {
        type Inbox = &'static str;
        type Metrics = i32;
        type Error = &'static str;

        async fn read_inbox(&self, filters: &InboxFilters<'_>) -> Result<&'static str, &'static str> {
            assert_eq!(filters.status, Some(FeedbackStatus::InProgress));
            assert_eq!(filters.category, InboxCategory::Uncategorized);
            assert_eq!(filters.search, Some("café"));
            Ok("inbox")
        }

        async fn read_metrics(&self, range: MetricsRange) -> Result<i32, &'static str> {
            assert_eq!(range, MetricsRange::Quarter);
            Ok(range.days())
        }
    }

    #[tokio::test]
    async fn normalizes_filters_before_calling_the_workspace_reader() {
        let (inbox, filters, range) = load_dashboard(
            &Reader,
            Some("in progress"),
            Some("uncategorized"),
            Some(" café "),
            Some("90"),
        )
        .await
        .unwrap();
        assert_eq!(inbox, "inbox");
        assert_eq!(filters.selected_status(), "in progress");
        assert_eq!(filters.category.as_str(), "uncategorized");
        assert_eq!(load_dashboard_metrics(&Reader, range).await.unwrap(), 90);
    }

    #[tokio::test]
    async fn load_dashboard_does_not_read_metrics() {
        struct InboxOnlyReader;

        impl DashboardReader for InboxOnlyReader {
            type Inbox = &'static str;
            type Metrics = i32;
            type Error = &'static str;

            async fn read_inbox(&self, _filters: &InboxFilters<'_>) -> Result<&'static str, &'static str> {
                Ok("inbox")
            }

            async fn read_metrics(&self, _range: MetricsRange) -> Result<i32, &'static str> {
                Err("metrics should not be read during inbox-only load")
            }
        }

        let (inbox, _, range) = load_dashboard(&InboxOnlyReader, None, None, None, Some("7"))
            .await
            .unwrap();
        assert_eq!(inbox, "inbox");
        assert_eq!(range, MetricsRange::Week);
    }

    #[test]
    fn invalid_or_empty_filters_fall_back_to_the_unfiltered_inbox() {
        let filters = InboxFilters::from_query(Some("invalid"), Some("unknown"), Some("   "));
        assert_eq!(filters.selected_status(), "all");
        assert_eq!(filters.category.as_str(), "all");
        assert_eq!(filters.search, None);
        assert_eq!(MetricsRange::from(Some("0")).days(), 30);
        assert_eq!(MetricsRange::from(Some("7")).days(), 7);
    }
}
