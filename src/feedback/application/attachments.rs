use std::future::Future;

pub(crate) struct AttachmentBinary {
    pub(crate) mime_type: String,
    pub(crate) bytes: Vec<u8>,
}

pub(crate) trait FeedbackAttachmentStore: Sync {
    type Error;

    fn read_binary(
        &self,
        feedback_id: u64,
    ) -> impl Future<Output = Result<Option<AttachmentBinary>, Self::Error>> + Send;

    fn delete_attachment(&self, feedback_id: u64) -> impl Future<Output = Result<bool, Self::Error>> + Send;
}

pub(crate) trait AttachmentRetentionStore: Sync {
    type Error;

    fn purge_expired(&self) -> impl Future<Output = Result<u64, Self::Error>> + Send;
}

pub(crate) async fn load_feedback_attachment<S: FeedbackAttachmentStore>(
    store: &S,
    feedback_id: u64,
) -> Result<Option<AttachmentBinary>, S::Error> {
    store.read_binary(feedback_id).await
}

pub(crate) async fn delete_feedback_attachment<S: FeedbackAttachmentStore>(
    store: &S,
    feedback_id: u64,
) -> Result<bool, S::Error> {
    store.delete_attachment(feedback_id).await
}

pub(crate) async fn purge_expired_attachments<S: AttachmentRetentionStore>(store: &S) -> Result<u64, S::Error> {
    store.purge_expired().await
}
