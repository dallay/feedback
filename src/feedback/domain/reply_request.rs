pub(crate) struct ReplyDraft {
    pub(crate) body: String,
    pub(crate) idempotency_key: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InvalidReply {
    MissingConsent,
    MissingRecipient,
    EmptyBody,
    EmptyKey,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PreparedReply<'a> {
    pub(crate) body: &'a str,
    pub(crate) idempotency_key: &'a str,
    pub(crate) recipient: &'a str,
}

impl ReplyDraft {
    pub(crate) fn prepare<'a>(
        &'a self,
        consent: bool,
        recipient: Option<&'a str>,
    ) -> Result<PreparedReply<'a>, InvalidReply> {
        let recipient = reply_recipient(consent, recipient)?;
        let body = self.body.trim();
        if body.is_empty() {
            return Err(InvalidReply::EmptyBody);
        }
        let idempotency_key = self.idempotency_key.trim();
        if idempotency_key.is_empty() {
            return Err(InvalidReply::EmptyKey);
        }
        Ok(PreparedReply {
            body,
            idempotency_key,
            recipient,
        })
    }
}

pub(crate) fn reply_recipient(consent: bool, recipient: Option<&str>) -> Result<&str, InvalidReply> {
    if !consent {
        return Err(InvalidReply::MissingConsent);
    }
    recipient
        .map(str::trim)
        .filter(|email| !email.is_empty())
        .ok_or(InvalidReply::MissingRecipient)
}

/// Keep the subject preview and queued reply in agreement.
pub(crate) fn reply_subject(message: &str) -> String {
    let excerpt = message
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("Feedback")
        .trim()
        .chars()
        .take(80)
        .collect::<String>();

    format!("Re: {excerpt}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_consented_recipient_can_receive_a_normalized_draft() {
        let draft = ReplyDraft {
            body: " Thanks. ".into(),
            idempotency_key: " request-1 ".into(),
        };
        assert_eq!(draft.prepare(false, None), Err(InvalidReply::MissingConsent));
        for email in [None, Some(" ")] {
            assert_eq!(draft.prepare(true, email), Err(InvalidReply::MissingRecipient));
        }
        assert_eq!(
            draft.prepare(true, Some(" visitor@example.invalid ")),
            Ok(PreparedReply {
                body: "Thanks.",
                idempotency_key: "request-1",
                recipient: "visitor@example.invalid"
            })
        );
    }

    #[test]
    fn a_blank_reply_or_key_is_invalid() {
        let email = Some("visitor@example.invalid");
        let blank = ReplyDraft {
            body: " \n ".into(),
            idempotency_key: " ".into(),
        };
        assert_eq!(blank.prepare(true, email), Err(InvalidReply::EmptyBody));
        let blank_key = ReplyDraft {
            body: "Thanks.".into(),
            ..blank
        };
        assert_eq!(blank_key.prepare(true, email), Err(InvalidReply::EmptyKey));
    }

    #[test]
    fn subject_uses_the_first_nonblank_line_and_limits_unicode_scalars() {
        assert_eq!(reply_subject(" \n\t Hello \n ignored"), "Re: Hello");
        assert_eq!(reply_subject("  \n"), "Re: Feedback");
        assert_eq!(reply_subject(&"é".repeat(90)), format!("Re: {}", "é".repeat(80)));
    }
}
