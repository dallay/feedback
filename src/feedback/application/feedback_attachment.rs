use std::future::Future;

pub(crate) struct PrivateAttachment {
    pub(crate) content_type: String,
    pub(crate) bytes: Vec<u8>,
}

pub(crate) trait FeedbackAttachmentReader: Sync {
    type Error;

    fn read(&self, feedback_id: u64) -> impl Future<Output = Result<PrivateAttachment, Self::Error>> + Send;
}

pub(crate) trait FeedbackAttachmentDeleter: Sync {
    type Error;

    fn delete(&self, feedback_id: u64) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

pub(crate) async fn load_feedback_attachment<R: FeedbackAttachmentReader>(
    reader: &R,
    feedback_id: u64,
) -> Result<PrivateAttachment, R::Error> {
    reader.read(feedback_id).await
}

pub(crate) async fn delete_feedback_attachment<D: FeedbackAttachmentDeleter>(
    deleter: &D,
    feedback_id: u64,
) -> Result<(), D::Error> {
    deleter.delete(feedback_id).await
}
