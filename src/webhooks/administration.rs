use super::domain::EndpointUrl;

pub(crate) struct DeliveryId {
    pub(crate) delivery_id: u64,
    pub(crate) workspace_id: u64,
}

pub(crate) trait WebhookAdmin {
    type Error;

    async fn save(&self, endpoint_url: EndpointUrl) -> Result<Option<String>, Self::Error>;
    async fn rotate(&self) -> Result<String, Self::Error>;
    async fn disable(&self) -> Result<(), Self::Error>;
    // Must return only after committing the updated delivery.
    async fn reserve_retry(&self, delivery_id: u64) -> Result<DeliveryId, Self::Error>;
    async fn dispatch_retry(&self, id: DeliveryId);
}

pub(crate) async fn store_webhook<A: WebhookAdmin>(
    admin: &A,
    endpoint: EndpointUrl,
) -> Result<Option<String>, A::Error> {
    admin.save(endpoint).await
}

pub(crate) async fn rotate_webhook<A: WebhookAdmin>(admin: &A) -> Result<String, A::Error> {
    admin.rotate().await
}

pub(crate) async fn disable_webhook<A: WebhookAdmin>(admin: &A) -> Result<(), A::Error> {
    admin.disable().await
}

pub(crate) async fn retry_webhook<A: WebhookAdmin>(admin: &A, delivery_id: u64) -> Result<(), A::Error> {
    let dispatch = admin.reserve_retry(delivery_id).await?;
    admin.dispatch_retry(dispatch).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    struct Admin {
        reserve: bool,
        events: RefCell<Vec<&'static str>>,
    }

    impl WebhookAdmin for Admin {
        type Error = &'static str;

        async fn save(&self, _: EndpointUrl) -> Result<Option<String>, Self::Error> {
            unreachable!()
        }

        async fn rotate(&self) -> Result<String, Self::Error> {
            unreachable!()
        }

        async fn disable(&self) -> Result<(), Self::Error> {
            unreachable!()
        }

        async fn reserve_retry(&self, delivery_id: u64) -> Result<DeliveryId, Self::Error> {
            self.events.borrow_mut().push("reserve");
            self.reserve
                .then_some(DeliveryId {
                    delivery_id,
                    workspace_id: 7,
                })
                .ok_or("rejected")
        }

        async fn dispatch_retry(&self, id: DeliveryId) {
            assert_eq!((id.delivery_id, id.workspace_id), (42, 7));
            self.events.borrow_mut().push("dispatch");
        }
    }

    #[tokio::test]
    async fn dispatch_runs_only_after_reserving_a_retry_and_uses_its_scoped_identity() {
        let rejected = Admin {
            reserve: false,
            events: RefCell::default(),
        };
        assert_eq!(retry_webhook(&rejected, 42).await, Err("rejected"));
        assert_eq!(*rejected.events.borrow(), ["reserve"]);

        let accepted = Admin {
            reserve: true,
            events: RefCell::default(),
        };
        retry_webhook(&accepted, 42).await.unwrap();
        assert_eq!(*accepted.events.borrow(), ["reserve", "dispatch"]);
    }
}
