use std::future::Future;

use super::super::domain::submission::{InvalidSubmission, Submission, ValidatedSubmission};

pub(crate) trait FeedbackIntakeStore: Sync {
    type Error;

    /// Persist the submission and any delivery record together for the authorized project.
    fn persist(&self, submission: ValidatedSubmission) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

pub(crate) enum SubmitFeedbackError<E> {
    Invalid(InvalidSubmission),
    Store(E),
}

pub(crate) async fn submit_feedback<S: FeedbackIntakeStore>(
    store: &S,
    submission: Submission,
) -> Result<(), SubmitFeedbackError<S::Error>> {
    let submission = submission.validate().map_err(SubmitFeedbackError::Invalid)?;
    store.persist(submission).await.map_err(SubmitFeedbackError::Store)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::feedback::domain::reproduction_context::ReproductionContext;
    use crate::feedback::domain::screenshot::RawScreenshot;

    #[derive(Default)]
    struct RecordingStore {
        writes: Mutex<Vec<ValidatedSubmission>>,
        unavailable: bool,
    }

    impl FeedbackIntakeStore for RecordingStore {
        type Error = &'static str;

        async fn persist(&self, submission: ValidatedSubmission) -> Result<(), Self::Error> {
            if self.unavailable {
                return Err("unavailable");
            }
            self.writes.lock().unwrap().push(submission);
            Ok(())
        }
    }

    fn submission() -> Submission {
        Submission {
            message: "Show me the installation page.".into(),
            category: Some("bug".into()),
            email: None,
            reply_consent: false,
            reproduction_context: None,
            screenshot: None,
        }
    }

    #[tokio::test]
    async fn normalizes_optional_fields_before_persisting() {
        let store = RecordingStore::default();
        let input = Submission {
            email: Some(String::new()),
            reproduction_context: Some(ReproductionContext {
                page_path: None,
                app_version: None,
                viewport: None,
            }),
            ..submission()
        };

        assert!(submit_feedback(&store, input).await.is_ok());
        let writes = store.writes.lock().unwrap();
        assert_eq!(writes.len(), 1);
        assert!(writes[0].email.is_none());
        assert!(writes[0].reproduction_context.is_none());
    }

    #[tokio::test]
    async fn passes_valid_consent_and_bug_context_to_persistence() {
        let store = RecordingStore::default();
        let input = Submission {
            email: Some("tester@example.invalid".into()),
            reply_consent: true,
            reproduction_context: Some(ReproductionContext {
                page_path: Some("/settings".into()),
                app_version: None,
                viewport: None,
            }),
            ..submission()
        };

        assert!(submit_feedback(&store, input).await.is_ok());
        let writes = store.writes.lock().unwrap();
        assert_eq!(writes.len(), 1);
        let saved = &writes[0];
        assert!(saved.reply_consent);
        assert_eq!(saved.email.as_deref(), Some("tester@example.invalid"));
        assert_eq!(
            saved
                .reproduction_context
                .as_ref()
                .and_then(|context| context.page_path.as_deref()),
            Some("/settings")
        );
    }

    #[tokio::test]
    async fn rejects_invalid_submissions_without_a_write() {
        let store = RecordingStore::default();
        let cases = [
            (
                Submission {
                    category: Some("other".into()),
                    ..submission()
                },
                InvalidSubmission::Category,
            ),
            (
                Submission {
                    reply_consent: true,
                    ..submission()
                },
                InvalidSubmission::MissingReplyEmail,
            ),
            (
                Submission {
                    category: Some("feature".into()),
                    reproduction_context: Some(ReproductionContext {
                        page_path: Some("/settings".into()),
                        app_version: None,
                        viewport: None,
                    }),
                    ..submission()
                },
                InvalidSubmission::ReproductionContext,
            ),
            (
                Submission {
                    reproduction_context: Some(ReproductionContext {
                        page_path: Some("/settings?token=synthetic".into()),
                        app_version: None,
                        viewport: None,
                    }),
                    ..submission()
                },
                InvalidSubmission::ReproductionContext,
            ),
            (
                Submission {
                    category: Some("feature".into()),
                    screenshot: Some(RawScreenshot {
                        bytes: vec![0x89, b'P', b'N', b'G'],
                        client_content_type: Some("image/png".into()),
                        client_filename: Some("capture.png".into()),
                    }),
                    ..submission()
                },
                InvalidSubmission::Screenshot,
            ),
        ];

        for (input, expected) in cases {
            match submit_feedback(&store, input).await {
                Err(SubmitFeedbackError::Invalid(actual)) => assert_eq!(actual, expected),
                _ => panic!("expected application validation error"),
            }
        }
        assert!(store.writes.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn does_not_report_success_when_the_write_fails() {
        let store = RecordingStore {
            unavailable: true,
            ..RecordingStore::default()
        };
        assert!(matches!(
            submit_feedback(&store, submission()).await,
            Err(SubmitFeedbackError::Store("unavailable"))
        ));
    }
}
