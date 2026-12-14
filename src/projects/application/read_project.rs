use crate::feedback::application::load_dashboard::InboxFilters;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DeliveryHistory {
    Recent,
    Failed,
}

impl DeliveryHistory {
    pub(crate) fn from_query(filter: Option<&str>) -> Self {
        match filter {
            Some("failed") => Self::Failed,
            _ => Self::Recent,
        }
    }
}

pub(crate) trait ProjectDetailReader {
    type Project;
    type Webhooks;
    type Error;

    async fn read_project(&self, id: u64, filters: &InboxFilters<'_>) -> Result<Self::Project, Self::Error>;
    async fn read_webhooks(&self, id: u64, history: DeliveryHistory) -> Result<Self::Webhooks, Self::Error>;
}

pub(crate) struct ProjectDetail<P, W> {
    pub(crate) project: P,
    pub(crate) webhook_panel: Option<W>,
}

/// Only a successfully loaded project can have an owner-only webhook panel.
pub(crate) async fn load_project_detail<R: ProjectDetailReader>(
    reader: &R,
    project_id: u64,
    filters: &InboxFilters<'_>,
    owner_history: Option<DeliveryHistory>,
) -> Result<ProjectDetail<R::Project, R::Webhooks>, R::Error> {
    let project = reader.read_project(project_id, filters).await?;
    let webhook_panel = match owner_history {
        Some(history) => Some(reader.read_webhooks(project_id, history).await?),
        None => None,
    };
    Ok(ProjectDetail { project, webhook_panel })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Default)]
    struct Reader(RefCell<Vec<&'static str>>);

    impl ProjectDetailReader for Reader {
        type Project = u64;
        type Webhooks = DeliveryHistory;
        type Error = &'static str;

        async fn read_project(&self, id: u64, _: &InboxFilters<'_>) -> Result<u64, &'static str> {
            self.0.borrow_mut().push("project");
            if id == 42 { Ok(id) } else { Err("not found") }
        }

        async fn read_webhooks(&self, id: u64, history: DeliveryHistory) -> Result<DeliveryHistory, &'static str> {
            assert_eq!(id, 42);
            self.0.borrow_mut().push("webhooks");
            Ok(history)
        }
    }

    #[tokio::test]
    async fn members_never_load_webhook_data_even_for_visible_projects() {
        let reader = Reader::default();
        let filters = InboxFilters::from_query(None, None, None);
        let detail = load_project_detail(&reader, 42, &filters, None).await.unwrap();
        assert_eq!(detail.project, 42);
        assert!(detail.webhook_panel.is_none());
        assert_eq!(*reader.0.borrow(), ["project"]);
    }

    #[tokio::test]
    async fn webhook_lookup_follows_a_successful_scoped_project_read() {
        let filters = InboxFilters::from_query(None, None, None);
        let reader = Reader::default();
        let failed = DeliveryHistory::from_query(Some("failed"));
        assert!(matches!(
            load_project_detail(&reader, 7, &filters, Some(failed)).await,
            Err("not found")
        ));
        assert_eq!(*reader.0.borrow(), ["project"]);

        let reader = Reader::default();
        let detail = load_project_detail(&reader, 42, &filters, Some(failed)).await.unwrap();
        assert_eq!(detail.webhook_panel, Some(DeliveryHistory::Failed));
        assert_eq!(DeliveryHistory::from_query(Some("other")), DeliveryHistory::Recent);
        assert_eq!(*reader.0.borrow(), ["project", "webhooks"]);
    }
}
