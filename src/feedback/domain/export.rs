use std::borrow::Cow;

use serde::Serialize;

pub(crate) const MAX_EXPORT_ROWS: u64 = 10_000;

const CSV_HEADERS: [&str; 15] = [
    "id",
    "project_id",
    "project_name",
    "created_at",
    "updated_at",
    "status",
    "category",
    "email",
    "message",
    "external_issue_url",
    "canonical_feedback_id",
    "page_path",
    "app_version",
    "viewport_width",
    "viewport_height",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExportFormat {
    Csv,
    Json,
}

impl ExportFormat {
    pub(crate) fn parse(raw: Option<&str>) -> Option<Self> {
        match raw?.trim().to_ascii_lowercase().as_str() {
            "csv" => Some(Self::Csv),
            "json" => Some(Self::Json),
            _ => None,
        }
    }

    pub(crate) const fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }

    pub(crate) const fn content_type(self) -> &'static str {
        match self {
            Self::Csv => "text/csv; charset=utf-8",
            Self::Json => "application/json; charset=utf-8",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct ExportRecord {
    pub(crate) id: u64,
    pub(crate) project_id: u64,
    pub(crate) project_name: String,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) status: String,
    pub(crate) category: Option<String>,
    pub(crate) email: Option<String>,
    pub(crate) message: String,
    pub(crate) external_issue_url: Option<String>,
    pub(crate) canonical_feedback_id: Option<u64>,
    pub(crate) page_path: Option<String>,
    pub(crate) app_version: Option<String>,
    pub(crate) viewport_width: Option<u16>,
    pub(crate) viewport_height: Option<u16>,
}

pub(crate) fn export_filename(scope_prefix: &str, utc_date: &str, format: ExportFormat) -> String {
    format!("margindrop-{scope_prefix}-{utc_date}.{}", format.extension())
}

/// Prefixes a single quote on cells starting with spreadsheet formula triggers
/// (`=`, `+`, `-`, `@`, `\t`, `\r`) to neutralize CSV formula injection.
pub(crate) fn sanitize_csv_cell(value: &str) -> Cow<'_, str> {
    if matches!(value.chars().next(), Some('=' | '+' | '-' | '@' | '\t' | '\r')) {
        let mut sanitized = String::with_capacity(value.len() + 1);
        sanitized.push('\'');
        sanitized.push_str(value);
        Cow::Owned(sanitized)
    } else {
        Cow::Borrowed(value)
    }
}

fn push_csv_field(out: &mut String, field: &str) {
    let needs_quoting = field.contains([',', '"', '\r', '\n']);
    if !needs_quoting {
        out.push_str(field);
        return;
    }

    out.push('"');
    for ch in field.chars() {
        if ch == '"' {
            out.push_str("\"\"");
        } else {
            out.push(ch);
        }
    }
    out.push('"');
}

fn push_csv_text(out: &mut String, value: &str) {
    let sanitized = sanitize_csv_cell(value);
    push_csv_field(out, sanitized.as_ref());
}

fn push_csv_opt_text(out: &mut String, value: Option<&str>) {
    if let Some(value) = value {
        push_csv_text(out, value);
    }
}

pub(crate) fn serialize_csv(records: &[ExportRecord]) -> String {
    let mut out = String::with_capacity(CSV_HEADERS.len() * 16 + records.len() * 192);
    for (index, header) in CSV_HEADERS.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(header);
    }
    out.push_str("\r\n");

    for record in records {
        out.push_str(&record.id.to_string());
        out.push(',');
        out.push_str(&record.project_id.to_string());
        out.push(',');
        push_csv_text(&mut out, &record.project_name);
        out.push(',');
        push_csv_field(&mut out, &record.created_at);
        out.push(',');
        push_csv_field(&mut out, &record.updated_at);
        out.push(',');
        push_csv_text(&mut out, &record.status);
        out.push(',');
        push_csv_opt_text(&mut out, record.category.as_deref());
        out.push(',');
        push_csv_opt_text(&mut out, record.email.as_deref());
        out.push(',');
        push_csv_text(&mut out, &record.message);
        out.push(',');
        push_csv_opt_text(&mut out, record.external_issue_url.as_deref());
        out.push(',');
        if let Some(canonical_id) = record.canonical_feedback_id {
            out.push_str(&canonical_id.to_string());
        }
        out.push(',');
        push_csv_opt_text(&mut out, record.page_path.as_deref());
        out.push(',');
        push_csv_opt_text(&mut out, record.app_version.as_deref());
        out.push(',');
        if let Some(width) = record.viewport_width {
            out.push_str(&width.to_string());
        }
        out.push(',');
        if let Some(height) = record.viewport_height {
            out.push_str(&height.to_string());
        }
        out.push_str("\r\n");
    }

    out
}

pub(crate) fn serialize_json(records: &[ExportRecord]) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record() -> ExportRecord {
        ExportRecord {
            id: 42,
            project_id: 7,
            project_name: "Core App".to_owned(),
            created_at: "2026-12-31T10:00:00Z".to_owned(),
            updated_at: "2026-12-31T10:05:00Z".to_owned(),
            status: "in progress".to_owned(),
            category: Some("bug".to_owned()),
            email: Some("maya@acme.io".to_owned()),
            message: "Button \"Save\", broken\non Safari".to_owned(),
            external_issue_url: Some("https://github.com/acme/app/issues/12".to_owned()),
            canonical_feedback_id: Some(10),
            page_path: Some("/billing".to_owned()),
            app_version: Some("2.4.1".to_owned()),
            viewport_width: Some(1440),
            viewport_height: Some(900),
        }
    }

    #[test]
    fn parses_supported_export_formats_case_insensitively() {
        assert_eq!(ExportFormat::parse(Some("csv")), Some(ExportFormat::Csv));
        assert_eq!(ExportFormat::parse(Some(" JSON ")), Some(ExportFormat::Json));
        assert_eq!(ExportFormat::parse(Some("xml")), None);
        assert_eq!(ExportFormat::parse(Some("")), None);
        assert_eq!(ExportFormat::parse(None), None);
    }

    #[test]
    fn sanitizes_formula_prefixes_for_spreadsheet_safety() {
        assert_eq!(
            sanitize_csv_cell("=HYPERLINK(\"http://evil\")"),
            "'=HYPERLINK(\"http://evil\")"
        );
        assert_eq!(sanitize_csv_cell("+1+1"), "'+1+1");
        assert_eq!(sanitize_csv_cell("-2+3"), "'-2+3");
        assert_eq!(sanitize_csv_cell("@SUM(A1:A2)"), "'@SUM(A1:A2)");
        assert_eq!(sanitize_csv_cell("\tcmd"), "'\tcmd");
        assert_eq!(sanitize_csv_cell("\rcmd"), "'\rcmd");
        assert_eq!(sanitize_csv_cell("Normal text"), "Normal text");
        assert_eq!(sanitize_csv_cell(""), "");
    }

    #[test]
    fn serializes_rfc4180_csv_with_headers_and_formula_escaping() {
        let mut formula_record = sample_record();
        formula_record.message = "=cmd|' /C calc'!A0".to_owned();
        formula_record.project_name = "+Acme, Inc.".to_owned();

        let csv = serialize_csv(&[sample_record(), formula_record]);
        let expected_header = "id,project_id,project_name,created_at,updated_at,status,category,email,message,external_issue_url,canonical_feedback_id,page_path,app_version,viewport_width,viewport_height\r\n";
        assert!(csv.starts_with(expected_header));
        assert!(csv.contains("\"Button \"\"Save\"\", broken\non Safari\""));
        assert!(csv.contains("\"' +Acme, Inc.\"".replace("' +", "'+").as_str()));
        assert!(csv.contains("'=cmd|' /C calc'!A0"));
    }

    #[test]
    fn serializes_json_array_with_core_triage_fields() {
        let bytes = serialize_json(&[sample_record()]).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let rows = value.as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["id"], 42);
        assert_eq!(rows[0]["project_name"], "Core App");
        assert_eq!(rows[0]["page_path"], "/billing");
        assert_eq!(rows[0]["viewport_width"], 1440);
        assert_eq!(rows[0].get("workspace_id"), None);
    }

    #[test]
    fn formats_descriptive_filenames() {
        assert_eq!(
            export_filename("inbox", "2026-12-31", ExportFormat::Csv),
            "margindrop-inbox-2026-12-31.csv"
        );
        assert_eq!(
            export_filename("project-7", "2026-12-31", ExportFormat::Json),
            "margindrop-project-7-2026-12-31.json"
        );
    }
}
