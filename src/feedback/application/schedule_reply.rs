use std::future::Future;

use super::super::domain::reply_request::ReplyDraft;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QueuedReply {
    pub(crate) reply_id: u64,
    pub(crate) workspace_id: u64,
}

pub(crate) trait ReplySchedulingStore: Sync {
    type Error;

    /// Commit the new reply or recover its existing queued ID before returning.
    fn persist(&self, draft: ReplyDraft) -> impl Future<Output = Result<Option<QueuedReply>, Self::Error>> + Send;
}

pub(crate) trait ReplyDispatcher<E>: Sync {
    fn dispatch(&self, reply: QueuedReply) -> impl Future<Output = Result<(), E>> + Send;
}

pub(crate) async fn schedule_reply<S: ReplySchedulingStore>(
    store: &S,
    dispatcher: &impl ReplyDispatcher<S::Error>,
    draft: ReplyDraft,
) -> Result<(), S::Error> {
    if let Some(reply) = store.persist(draft).await? {
        dispatcher.dispatch(reply).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    const JOB: QueuedReply = QueuedReply {
        reply_id: 7,
        workspace_id: 42,
    };

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Persist,
        Dispatch(QueuedReply),
    }

    struct Ports {
        events: Mutex<Vec<Event>>,
        saved: Result<Option<QueuedReply>, &'static str>,
        dispatched: Result<(), &'static str>,
    }

    impl ReplySchedulingStore for Ports {
        type Error = &'static str;

        async fn persist(&self, _draft: ReplyDraft) -> Result<Option<QueuedReply>, Self::Error> {
            self.events.lock().unwrap().push(Event::Persist);
            self.saved
        }
    }

    impl ReplyDispatcher<&'static str> for Ports {
        async fn dispatch(&self, reply: QueuedReply) -> Result<(), &'static str> {
            self.events.lock().unwrap().push(Event::Dispatch(reply));
            self.dispatched
        }
    }

    fn draft() -> ReplyDraft {
        ReplyDraft {
            body: "Thanks.".into(),
            idempotency_key: "test-request".into(),
        }
    }

    #[tokio::test]
    async fn dispatch_receives_only_the_committed_job_identity_and_surfaces_dispatch_failure() {
        let ports = Ports {
            events: Mutex::default(),
            saved: Ok(Some(JOB)),
            dispatched: Err("queue unavailable"),
        };
        assert_eq!(schedule_reply(&ports, &ports, draft()).await, Err("queue unavailable"));
        assert_eq!(*ports.events.lock().unwrap(), [Event::Persist, Event::Dispatch(JOB)]);
    }

    #[tokio::test]
    async fn no_dispatch_occurs_without_a_queued_reply() {
        for saved in [Ok(None), Err("write failed")] {
            let ports = Ports {
                events: Mutex::default(),
                saved,
                dispatched: Ok(()),
            };
            assert_eq!(schedule_reply(&ports, &ports, draft()).await, saved.map(|_| ()));
            assert_eq!(*ports.events.lock().unwrap(), [Event::Persist]);
        }
    }
}
