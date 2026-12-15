use serde::Serialize;

#[derive(Default, Serialize)]
pub(crate) struct WidgetAppearance {
    pub(crate) button_label_en: Option<String>,
    pub(crate) button_label_es: Option<String>,
    pub(crate) button_background_color: Option<String>,
    pub(crate) button_text_color: Option<String>,
    pub(crate) button_radius: Option<String>,
    pub(crate) button_position: Option<String>,
    pub(crate) panel_background_color: Option<String>,
    pub(crate) panel_text_color: Option<String>,
    pub(crate) panel_accent_color: Option<String>,
    pub(crate) panel_width: Option<i64>,
}

pub(crate) struct WidgetConfiguration {
    pub(crate) project_id: u64,
    pub(crate) allowed_origins: Vec<String>,
    pub(crate) appearance: WidgetAppearance,
}

impl WidgetConfiguration {
    pub(crate) fn frame_ancestors(&self) -> String {
        if self.allowed_origins.is_empty() {
            "frame-ancestors 'none'".to_owned()
        } else {
            format!("frame-ancestors {}", self.allowed_origins.join(" "))
        }
    }
}

pub(crate) trait WidgetConfigurationReader {
    type Error;

    async fn read(&self, project_id: u64) -> Result<WidgetConfiguration, Self::Error>;
}

pub(crate) async fn load_widget<R: WidgetConfigurationReader>(
    reader: &R,
    project_id: u64,
) -> Result<WidgetConfiguration, R::Error> {
    reader.read(project_id).await
}

pub(crate) trait WidgetPresenceStore {
    type Error;

    async fn record(&self) -> Result<(), Self::Error>;
}

pub(crate) async fn record_widget_presence<S: WidgetPresenceStore>(store: &S) -> Result<(), S::Error> {
    store.record().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framing_uses_the_exact_saved_origins_or_denies_all() {
        let mut config = WidgetConfiguration {
            project_id: 7,
            allowed_origins: Vec::new(),
            appearance: WidgetAppearance::default(),
        };
        assert_eq!(config.frame_ancestors(), "frame-ancestors 'none'");
        config.allowed_origins = vec!["https://a.example".into(), "http://b.example:8080".into()];
        assert_eq!(
            config.frame_ancestors(),
            "frame-ancestors https://a.example http://b.example:8080"
        );
    }
}
