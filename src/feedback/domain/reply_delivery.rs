/// What a stored reply permits the delivery worker to do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplyEligibility {
    Complete,
    WaitForLease,
    MarkUnconfirmed,
    CheckConsent,
}

/// An expired claim cannot distinguish a successful delivery from a crash before sending.
pub fn reply_eligibility(queued: bool, active_lease: bool, delivery_attempts: i32) -> ReplyEligibility {
    if !queued {
        ReplyEligibility::Complete
    } else if active_lease {
        ReplyEligibility::WaitForLease
    } else if delivery_attempts > 0 {
        ReplyEligibility::MarkUnconfirmed
    } else {
        ReplyEligibility::CheckConsent
    }
}

/// A reply can only go to the recipient who granted consent and has not changed their address.
pub fn reply_authorized(consent: bool, visitor_email: Option<&str>, recipient: &str) -> bool {
    consent && visitor_email.map(str::trim).filter(|email| !email.is_empty()) == Some(recipient)
}

#[cfg(test)]
mod tests {
    use super::{ReplyEligibility, reply_authorized, reply_eligibility};

    #[test]
    fn only_a_fresh_queued_reply_can_proceed_to_consent() {
        assert_eq!(reply_eligibility(false, true, 1), ReplyEligibility::Complete);
        assert_eq!(reply_eligibility(true, true, 1), ReplyEligibility::WaitForLease);
        assert_eq!(reply_eligibility(true, false, 1), ReplyEligibility::MarkUnconfirmed);
        assert_eq!(reply_eligibility(true, false, 0), ReplyEligibility::CheckConsent);
    }

    #[test]
    fn consent_is_bound_to_the_same_nonempty_address() {
        assert!(reply_authorized(
            true,
            Some(" visitor@example.test "),
            "visitor@example.test"
        ));
        assert!(!reply_authorized(
            false,
            Some("visitor@example.test"),
            "visitor@example.test"
        ));
        assert!(!reply_authorized(
            true,
            Some("different@example.test"),
            "visitor@example.test"
        ));
        assert!(!reply_authorized(true, Some(" "), ""));
        assert!(!reply_authorized(true, None, "visitor@example.test"));
    }
}
