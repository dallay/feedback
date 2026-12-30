use super::attachment::SanitizedScreenshot;
use super::reproduction_context::ReproductionContext;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InvalidSubmission {
    Category,
    MissingReplyEmail,
    ReproductionContext,
    Screenshot,
}

pub(crate) struct Submission {
    pub(crate) message: String,
    pub(crate) category: Option<String>,
    pub(crate) email: Option<String>,
    pub(crate) reply_consent: bool,
    pub(crate) reproduction_context: Option<ReproductionContext>,
    pub(crate) screenshot: Option<SanitizedScreenshot>,
}

impl Submission {
    pub(crate) fn validate(mut self) -> Result<Self, InvalidSubmission> {
        if self
            .category
            .as_deref()
            .is_some_and(|category| !matches!(category, "bug" | "feature" | "question" | "praise"))
        {
            return Err(InvalidSubmission::Category);
        }

        self.email = self.email.filter(|email| !email.is_empty());
        if self.reply_consent && self.email.is_none() {
            return Err(InvalidSubmission::MissingReplyEmail);
        }

        if self
            .reproduction_context
            .as_ref()
            .is_some_and(|context| self.category.as_deref() != Some("bug") || !context.is_valid())
        {
            return Err(InvalidSubmission::ReproductionContext);
        }

        if self.screenshot.is_some() && self.category.as_deref() != Some("bug") {
            return Err(InvalidSubmission::Screenshot);
        }

        self.reproduction_context = self.reproduction_context.filter(|context| !context.is_empty());
        Ok(self)
    }
}
