#[derive(Debug)]
pub(crate) struct WidgetAppearance {
    pub(crate) button_label_en: Option<String>,
    pub(crate) button_label_es: Option<String>,
    pub(crate) button_background_color: String,
    pub(crate) button_text_color: String,
    pub(crate) button_radius: String,
    pub(crate) button_position: String,
    pub(crate) panel_background_color: Option<String>,
    pub(crate) panel_text_color: Option<String>,
    pub(crate) panel_accent_color: Option<String>,
    pub(crate) panel_width: i64,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum AppearanceIssueKind {
    LabelLength,
    Color,
    Radius,
    Position,
    Width,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct AppearanceIssue {
    pub(crate) field: &'static str,
    pub(crate) kind: AppearanceIssueKind,
}

pub(crate) struct ValidatedAppearance(WidgetAppearance);

impl ValidatedAppearance {
    pub(crate) fn into_appearance(self) -> WidgetAppearance {
        self.0
    }
}

impl WidgetAppearance {
    pub(crate) fn validate(mut self) -> Result<ValidatedAppearance, Vec<AppearanceIssue>> {
        let mut issues = Vec::new();
        for (field, label) in [
            ("button_label_en", self.button_label_en.as_deref()),
            ("button_label_es", self.button_label_es.as_deref()),
        ] {
            if label.is_some_and(|label| label.chars().count() > 40) {
                issues.push(AppearanceIssue {
                    field,
                    kind: AppearanceIssueKind::LabelLength,
                });
            }
        }

        for (field, color) in [
            ("button_background_color", self.button_background_color.as_str()),
            ("button_text_color", self.button_text_color.as_str()),
        ] {
            if !is_hex_color(color) {
                issues.push(AppearanceIssue {
                    field,
                    kind: AppearanceIssueKind::Color,
                });
            }
        }

        for (field, color) in [
            ("panel_background_color", self.panel_background_color.as_deref()),
            ("panel_text_color", self.panel_text_color.as_deref()),
            ("panel_accent_color", self.panel_accent_color.as_deref()),
        ] {
            if color.is_some_and(|color| !is_hex_color(color)) {
                issues.push(AppearanceIssue {
                    field,
                    kind: AppearanceIssueKind::Color,
                });
            }
        }

        if !matches!(self.button_radius.as_str(), "0" | "8" | "16" | "24" | "pill") {
            issues.push(AppearanceIssue {
                field: "button_radius",
                kind: AppearanceIssueKind::Radius,
            });
        }
        if !matches!(
            self.button_position.as_str(),
            "bottom-right" | "bottom-left" | "top-right" | "top-left"
        ) {
            issues.push(AppearanceIssue {
                field: "button_position",
                kind: AppearanceIssueKind::Position,
            });
        }
        if !(320..=520).contains(&self.panel_width) {
            issues.push(AppearanceIssue {
                field: "panel_width",
                kind: AppearanceIssueKind::Width,
            });
        }

        if !issues.is_empty() {
            return Err(issues);
        }
        self.button_label_en = self.button_label_en.filter(|label| !label.is_empty());
        self.button_label_es = self.button_label_es.filter(|label| !label.is_empty());
        Ok(ValidatedAppearance(self))
    }
}

fn is_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn appearance() -> WidgetAppearance {
        WidgetAppearance {
            button_label_en: Some(String::new()),
            button_label_es: Some("é".repeat(40)),
            button_background_color: "#112233".into(),
            button_text_color: "#AABBcc".into(),
            button_radius: "pill".into(),
            button_position: "top-left".into(),
            panel_background_color: None,
            panel_text_color: None,
            panel_accent_color: None,
            panel_width: 520,
        }
    }

    #[test]
    fn valid_appearance_keeps_optional_tokens_and_normalizes_empty_labels() {
        let valid = appearance().validate().unwrap().into_appearance();
        assert_eq!(valid.button_label_en, None);
        assert_eq!(valid.button_label_es.unwrap().chars().count(), 40);
        assert_eq!(valid.panel_background_color, None);
        assert_eq!(valid.panel_width, 520);
    }

    #[test]
    fn validation_reports_each_invalid_field_without_returning_a_writeable_draft() {
        let invalid = WidgetAppearance {
            button_label_es: Some("é".repeat(41)),
            panel_text_color: Some("transparent".into()),
            button_radius: "99".into(),
            button_position: "center".into(),
            panel_width: 319,
            ..appearance()
        };
        let Err(issues) = invalid.validate() else {
            panic!("invalid appearance was accepted");
        };
        assert_eq!(
            issues.iter().map(|issue| issue.field).collect::<Vec<_>>(),
            [
                "button_label_es",
                "panel_text_color",
                "button_radius",
                "button_position",
                "panel_width"
            ]
        );
    }
}
