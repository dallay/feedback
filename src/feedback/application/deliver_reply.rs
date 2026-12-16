use std::future::Future;
use std::pin::Pin;

pub type ReplyTransportFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Option<String>, ReplyTransportError>> + Send + 'a>>;

/// Provider port. An error is ambiguous; the use case must not resend after it.
pub trait ReplyTransport: Send + Sync + 'static {
    fn send<'a>(&'a self, to: &'a str, subject: &'a str, body: &'a str) -> ReplyTransportFuture<'a>;
}

#[derive(Clone, Copy, Debug)]
pub struct ReplyTransportError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyDeliveryOutcome {
    Complete,
    LeaseActive,
}

pub(crate) enum Claim<L> {
    Claimed {
        lease: L,
        to: String,
        subject: String,
        body: String,
    },
    Complete,
    LeaseActive,
}

/// Persistence port. Keep a claim's implementation-specific token opaque to the use case.
pub(crate) trait ReplyDeliveryStore: Sync {
    type Lease: Send;
    type Error;

    fn claim(
        &self,
        reply_id: u64,
        workspace_id: Option<u64>,
    ) -> impl Future<Output = Result<Claim<Self::Lease>, Self::Error>> + Send;
    fn can_send(&self, lease: &Self::Lease) -> impl Future<Output = Result<bool, Self::Error>> + Send;
    fn finalize(
        &self,
        lease: Self::Lease,
        outcome: Result<Option<String>, ReplyTransportError>,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

/// Claim and finalize in separate store calls so provider I/O never runs in their transactions.
pub(crate) async fn deliver_reply<S: ReplyDeliveryStore>(
    store: &S,
    transport: &dyn ReplyTransport,
    reply_id: u64,
    workspace_id: Option<u64>,
) -> Result<ReplyDeliveryOutcome, S::Error> {
    match store.claim(reply_id, workspace_id).await? {
        Claim::Complete => Ok(ReplyDeliveryOutcome::Complete),
        Claim::LeaseActive => Ok(ReplyDeliveryOutcome::LeaseActive),
        Claim::Claimed {
            lease,
            to,
            subject,
            body,
        } => {
            if !store.can_send(&lease).await? {
                return Ok(ReplyDeliveryOutcome::Complete);
            }
            let outcome = transport.send(&to, &subject, &body).await;
            store.finalize(lease, outcome).await?;
            Ok(ReplyDeliveryOutcome::Complete)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::{Arc, Mutex};

    use super::*;

    struct FakeStore {
        active: bool,
        events: Arc<Mutex<Vec<&'static str>>>,
    }

    impl ReplyDeliveryStore for FakeStore {
        type Lease = u64;
        type Error = Infallible;

        async fn claim(&self, reply_id: u64, workspace_id: Option<u64>) -> Result<Claim<u64>, Infallible> {
            assert_eq!(workspace_id, Some(99));
            self.events.lock().unwrap().push("claim");
            if self.active {
                return Ok(Claim::LeaseActive);
            }
            Ok(Claim::Claimed {
                lease: reply_id,
                to: "visitor@example.test".into(),
                subject: "Reply".into(),
                body: "Thank you".into(),
            })
        }

        async fn can_send(&self, _lease: &u64) -> Result<bool, Infallible> {
            Ok(true)
        }

        async fn finalize(
            &self,
            lease: u64,
            outcome: Result<Option<String>, ReplyTransportError>,
        ) -> Result<(), Infallible> {
            assert_eq!(lease, 12);
            assert!(outcome.is_err());
            self.events.lock().unwrap().push("finalize");
            Ok(())
        }
    }

    struct FailingTransport(Arc<Mutex<Vec<&'static str>>>);

    impl ReplyTransport for FailingTransport {
        fn send<'a>(&'a self, to: &'a str, _: &'a str, _: &'a str) -> ReplyTransportFuture<'a> {
            Box::pin(async move {
                assert_eq!(to, "visitor@example.test");
                self.0.lock().unwrap().push("send");
                Err(ReplyTransportError)
            })
        }
    }

    #[tokio::test]
    async fn provider_error_is_finalized_without_a_second_send() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let store = FakeStore {
            active: false,
            events: events.clone(),
        };
        let transport = FailingTransport(events.clone());
        assert_eq!(
            deliver_reply(&store, &transport, 12, Some(99)).await,
            Ok(ReplyDeliveryOutcome::Complete)
        );
        assert_eq!(*events.lock().unwrap(), ["claim", "send", "finalize"]);
    }

    #[tokio::test]
    async fn an_active_lease_never_calls_the_provider() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let store = FakeStore {
            active: true,
            events: events.clone(),
        };
        let transport = FailingTransport(events.clone());
        assert_eq!(
            deliver_reply(&store, &transport, 12, Some(99)).await,
            Ok(ReplyDeliveryOutcome::LeaseActive)
        );
        assert_eq!(*events.lock().unwrap(), ["claim"]);
    }
}
