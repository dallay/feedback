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

/// Fixed subject, shared by the preview and the queued reply. The visitor's
/// message must never control it: the address is self-declared and unverified,
/// so echoing visitor text into a subject line sent from the owner's domain
/// would let anyone put words in that domain's mouth.
pub(crate) const REPLY_SUBJECT: &str = "A reply to your feedback / Una respuesta a tu comentario";

/// Informational footer appended when the reply is queued, so the history
/// shows exactly what was sent. There is no opt-out mechanism yet; this only
/// explains why the mail arrived, mirroring the invitation email.
pub(crate) const REPLY_FOOTER: &str = "\n\n--\nYou're receiving this because this address was given when feedback was submitted. If that wasn't you, you can ignore this email. / Recibes este correo porque esta dirección se facilitó al enviar un comentario. Si no fuiste tú, puedes ignorarlo.";

pub(crate) fn reply_body(body: &str) -> String {
    format!("{body}{REPLY_FOOTER}")
}

/// Lifetime cap of queued/sent replies per feedback item. A reply goes to an
/// unverified address, so repeated sends to the same item are bounded even
/// for a legitimate owner; failed deliveries do not consume the cap.
pub(crate) const MAX_REPLIES_PER_FEEDBACK: u64 = 3;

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
    fn subject_is_fixed_and_never_visitor_controlled() {
        assert_eq!(
            REPLY_SUBJECT,
            "A reply to your feedback / Una respuesta a tu comentario"
        );
    }

    #[test]
    fn body_carries_the_informational_footer() {
        let body = reply_body("Thanks for reporting this.");
        assert!(body.starts_with("Thanks for reporting this.\n\n--\n"));
        assert!(body.contains("If that wasn't you, you can ignore this email."));
    }
}
