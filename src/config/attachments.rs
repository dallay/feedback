use laravel::config::Section;

const MIN_RETENTION_DAYS: i64 = 1;
const MAX_RETENTION_DAYS: i64 = 3650;

#[derive(Debug, Clone, Section)]
pub(crate) struct AttachmentConfig {
    #[env("FEEDBACK_ATTACHMENTS_DISK", default = "")]
    disk: String,
    #[env("FEEDBACK_ATTACHMENT_RETENTION_DAYS", default = 90)]
    retention_days: i64,
}

pub(crate) fn configured_disk() -> laravel::Result<String> {
    let configured = laravel::config().section::<AttachmentConfig>().disk.trim().to_owned();
    let disk = if configured.is_empty() {
        laravel::config().filesystems.default.trim().to_owned()
    } else {
        configured
    };

    if disk.is_empty() || disk.eq_ignore_ascii_case("public") {
        return Err(laravel::abort(500));
    }

    Ok(disk)
}

pub(crate) fn retention_days() -> i64 {
    laravel::config()
        .section::<AttachmentConfig>()
        .retention_days
        .clamp(MIN_RETENTION_DAYS, MAX_RETENTION_DAYS)
}

pub(crate) fn retention_seconds() -> i64 {
    retention_days().saturating_mul(24 * 60 * 60)
}
