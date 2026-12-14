use super::super::domain::reply_request::{reply_recipient, reply_subject};

pub(crate) struct ReplyPreview<'a> {
    pub(crate) message: &'a str,
    pub(crate) recipient: Option<&'a str>,
    pub(crate) consent: bool,
}

pub(crate) trait FeedbackDetailSnapshot {
    fn related_count(&self) -> usize;
    fn reply_preview(&self) -> ReplyPreview<'_>;
}

/// A reader bound by its adapter to an authorized workspace and project.
pub(crate) trait FeedbackDetailReader {
    type Snapshot: FeedbackDetailSnapshot;
    type Error;

    async fn read(&self, feedback_id: u64) -> Result<Self::Snapshot, Self::Error>;
}

pub(crate) struct FeedbackDetail<S> {
    pub(crate) snapshot: S,
    pub(crate) duplicate_count: usize,
    pub(crate) reply_subject: Option<String>,
}

pub(crate) async fn load_feedback_detail<R: FeedbackDetailReader>(
    reader: &R,
    feedback_id: u64,
) -> Result<FeedbackDetail<R::Snapshot>, R::Error> {
    let snapshot = reader.read(feedback_id).await?;
    let duplicate_count = snapshot.related_count() + 1;
    let preview = snapshot.reply_preview();
    let reply_subject = reply_recipient(preview.consent, preview.recipient)
        .ok()
        .map(|_| reply_subject(preview.message));
    Ok(FeedbackDetail {
        snapshot,
        duplicate_count,
        reply_subject,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Snapshot(bool, Option<&'static str>);

    impl FeedbackDetailSnapshot for Snapshot {
        fn related_count(&self) -> usize {
            2
        }

        fn reply_preview(&self) -> ReplyPreview<'_> {
            ReplyPreview {
                message: "\n First line \n second line",
                recipient: self.1,
                consent: self.0,
            }
        }
    }

    struct Reader(bool, Option<&'static str>);

    impl FeedbackDetailReader for Reader {
        type Snapshot = Snapshot;
        type Error = &'static str;

        async fn read(&self, feedback_id: u64) -> Result<Snapshot, &'static str> {
            if feedback_id != 42 {
                return Err("not found");
            }
            Ok(Snapshot(self.0, self.1))
        }
    }

    #[tokio::test]
    async fn projects_duplicate_count_and_only_previews_a_consented_reply() {
        let detail = load_feedback_detail(&Reader(true, Some("visitor@example.invalid")), 42)
            .await
            .unwrap();
        assert_eq!(detail.duplicate_count, 3);
        assert_eq!(detail.reply_subject.as_deref(), Some("Re: First line"));
        for reader in [
            Reader(false, Some("visitor@example.invalid")),
            Reader(true, Some(" ")),
            Reader(true, None),
        ] {
            assert_eq!(load_feedback_detail(&reader, 42).await.unwrap().reply_subject, None);
        }
        assert!(matches!(
            load_feedback_detail(&Reader(true, None), 7).await,
            Err("not found")
        ));
    }
}
