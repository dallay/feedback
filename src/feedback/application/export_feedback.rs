use crate::feedback::application::load_dashboard::InboxFilters;
use crate::feedback::domain::export::{
    ExportFormat, ExportRecord, MAX_EXPORT_ROWS, export_filename, serialize_csv, serialize_json,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExportScope {
    WorkspaceInbox,
    Project(u64),
}

impl ExportScope {
    fn filename_prefix(self) -> String {
        match self {
            Self::WorkspaceInbox => "inbox".to_owned(),
            Self::Project(project_id) => format!("project-{project_id}"),
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ExportRead {
    Records(Vec<ExportRecord>),
    LimitExceeded { total: u64, max: u64 },
    NotFound,
}

pub(crate) trait FeedbackExportReader {
    type Error;

    async fn read_export(
        &self,
        scope: ExportScope,
        filters: &InboxFilters<'_>,
        max_rows: u64,
    ) -> Result<ExportRead, Self::Error>;
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ExportOutcome {
    Ready {
        filename: String,
        content_type: &'static str,
        body: Vec<u8>,
    },
    InvalidFormat,
    LimitExceeded {
        total: u64,
        max: u64,
    },
    NotFound,
    SerializationFailed,
}

pub(crate) async fn export_feedback<R: FeedbackExportReader>(
    reader: &R,
    scope: ExportScope,
    format: Option<&str>,
    status: Option<&str>,
    category: Option<&str>,
    search: Option<&str>,
    utc_date: &str,
) -> Result<ExportOutcome, R::Error> {
    let Some(format) = ExportFormat::parse(format) else {
        return Ok(ExportOutcome::InvalidFormat);
    };

    let filters = InboxFilters::from_query(status, category, search);
    let records = match reader.read_export(scope, &filters, MAX_EXPORT_ROWS).await? {
        ExportRead::Records(records) => records,
        ExportRead::LimitExceeded { total, max } => return Ok(ExportOutcome::LimitExceeded { total, max }),
        ExportRead::NotFound => return Ok(ExportOutcome::NotFound),
    };

    let body = match format {
        ExportFormat::Csv => serialize_csv(&records).into_bytes(),
        ExportFormat::Json => match serialize_json(&records) {
            Ok(bytes) => bytes,
            Err(_) => return Ok(ExportOutcome::SerializationFailed),
        },
    };

    Ok(ExportOutcome::Ready {
        filename: export_filename(&scope.filename_prefix(), utc_date, format),
        content_type: format.content_type(),
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feedback::application::load_dashboard::InboxCategory;
    use crate::feedback::domain::status::FeedbackStatus;

    struct FakeReader {
        result: fn(ExportScope, &InboxFilters<'_>, u64) -> ExportRead,
    }

    impl FeedbackExportReader for FakeReader {
        type Error = &'static str;

        async fn read_export(
            &self,
            scope: ExportScope,
            filters: &InboxFilters<'_>,
            max_rows: u64,
        ) -> Result<ExportRead, Self::Error> {
            Ok((self.result)(scope, filters, max_rows))
        }
    }

    fn sample_record() -> ExportRecord {
        ExportRecord {
            id: 1,
            project_id: 9,
            project_name: "Docs".to_owned(),
            created_at: "2026-12-31T08:00:00Z".to_owned(),
            updated_at: "2026-12-31T08:00:00Z".to_owned(),
            status: "new".to_owned(),
            category: Some("bug".to_owned()),
            email: None,
            message: "Broken link".to_owned(),
            external_issue_url: None,
            canonical_feedback_id: None,
            page_path: None,
            app_version: None,
            viewport_width: None,
            viewport_height: None,
        }
    }

    #[tokio::test]
    async fn rejects_invalid_format_without_reading() {
        let reader = FakeReader {
            result: |_, _, _| ExportRead::NotFound,
        };
        let outcome = export_feedback(
            &reader,
            ExportScope::WorkspaceInbox,
            Some("xlsx"),
            None,
            None,
            None,
            "2026-12-31",
        )
        .await
        .unwrap();

        assert_eq!(outcome, ExportOutcome::InvalidFormat);
    }

    #[tokio::test]
    async fn normalizes_filters_and_serializes_csv() {
        let reader = FakeReader {
            result: |scope, filters, max_rows| {
                assert_eq!(scope, ExportScope::Project(9));
                assert_eq!(filters.status, Some(FeedbackStatus::New));
                assert_eq!(filters.category, InboxCategory::Named("bug"));
                assert_eq!(filters.search, Some("link"));
                assert_eq!(max_rows, MAX_EXPORT_ROWS);
                ExportRead::Records(vec![sample_record()])
            },
        };
        let outcome = export_feedback(
            &reader,
            ExportScope::Project(9),
            Some("csv"),
            Some("new"),
            Some("bug"),
            Some(" link "),
            "2026-12-31",
        )
        .await
        .unwrap();

        let ExportOutcome::Ready {
            filename,
            content_type,
            body,
        } = outcome
        else {
            panic!("expected ready export");
        };
        assert_eq!(filename, "margindrop-project-9-2026-12-31.csv");
        assert_eq!(content_type, "text/csv; charset=utf-8");
        let text = String::from_utf8(body).unwrap();
        assert!(text.contains("Broken link"));
    }

    #[tokio::test]
    async fn propagates_row_limit_exceeded() {
        let reader = FakeReader {
            result: |_, _, max| ExportRead::LimitExceeded { total: max + 1, max },
        };
        let outcome = export_feedback(
            &reader,
            ExportScope::WorkspaceInbox,
            Some("json"),
            None,
            None,
            None,
            "2026-12-31",
        )
        .await
        .unwrap();

        assert_eq!(
            outcome,
            ExportOutcome::LimitExceeded {
                total: MAX_EXPORT_ROWS + 1,
                max: MAX_EXPORT_ROWS
            }
        );
    }
}
