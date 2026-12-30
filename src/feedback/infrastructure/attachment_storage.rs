use laravel::storage::{self, NotFound, TooLarge};

use crate::feedback::domain::screenshot::{
    DEFAULT_ATTACHMENT_RETENTION_DAYS, MAX_SCREENSHOT_BYTES, ValidatedScreenshot,
};

const MAX_RETENTION_DAYS: u64 = 3_650;

pub(crate) struct StoredAttachmentObject {
    pub(crate) disk: String,
    pub(crate) storage_key: String,
}

fn validate_private_disk_name(name: &str) -> Result<String, &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Ok("local".to_owned());
    }
    if trimmed.eq_ignore_ascii_case("public") {
        return Err("feedback attachments cannot use the public storage disk");
    }
    Ok(trimmed.to_owned())
}

fn resolve_private_disk_name(
    attachments_disk: Option<&str>,
    filesystem_disk: Option<&str>,
) -> Result<String, &'static str> {
    for candidate in [attachments_disk, filesystem_disk].into_iter().flatten() {
        let trimmed = candidate.trim();
        if !trimmed.is_empty() {
            return validate_private_disk_name(trimmed);
        }
    }
    Ok("local".to_owned())
}

pub(crate) fn configured_disk_name() -> laravel::Result<String> {
    let attachments_disk = std::env::var("FEEDBACK_ATTACHMENTS_DISK").ok();
    let filesystem_disk = std::env::var("FILESYSTEM_DISK").ok();
    resolve_private_disk_name(attachments_disk.as_deref(), filesystem_disk.as_deref()).map_err(|reason| {
        tracing::error!(%reason, "invalid feedback attachment storage disk configuration");
        laravel::abort(500)
    })
}

pub(crate) fn retention_days() -> u64 {
    std::env::var("FEEDBACK_ATTACHMENT_RETENTION_DAYS")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|&days| (1..=MAX_RETENTION_DAYS).contains(&days))
        .unwrap_or(DEFAULT_ATTACHMENT_RETENTION_DAYS)
}

pub(crate) fn generate_storage_key(workspace_id: u64, project_id: u64, extension: &str) -> laravel::Result<String> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| laravel::abort(500))?;
    Ok(format!(
        "feedback-attachments/w{workspace_id}/p{project_id}/{}.{extension}",
        hex::encode(random)
    ))
}

pub(crate) async fn put_screenshot(
    workspace_id: u64,
    project_id: u64,
    screenshot: &ValidatedScreenshot,
) -> laravel::Result<StoredAttachmentObject> {
    let disk_name = configured_disk_name()?;
    let storage_key = generate_storage_key(workspace_id, project_id, screenshot.extension())?;
    let disk = storage::disk(&disk_name)?;
    disk.put(&storage_key, screenshot.bytes.clone()).await?;
    Ok(StoredAttachmentObject {
        disk: disk_name,
        storage_key,
    })
}

pub(crate) async fn read_object(disk_name: &str, storage_key: &str) -> laravel::Result<Vec<u8>> {
    let disk_name = validate_private_disk_name(disk_name).map_err(|reason| {
        tracing::error!(disk = %disk_name, %reason, "refusing to read feedback attachment from public disk");
        laravel::abort(500)
    })?;
    let disk = storage::disk(&disk_name)?;
    let limit = u64::try_from(MAX_SCREENSHOT_BYTES).unwrap_or(5 * 1024 * 1024);
    match disk.get_with_limit(storage_key, limit).await {
        Ok(bytes) => Ok(bytes.to_vec()),
        Err(error) if error.downcast_ref::<NotFound>().is_some() => Err(laravel::abort(404)),
        Err(error) if error.downcast_ref::<TooLarge>().is_some() => {
            tracing::error!(disk = %disk_name, %storage_key, limit, "stored feedback attachment exceeds byte cap");
            Err(laravel::abort(500))
        }
        Err(error) => Err(error),
    }
}

pub(crate) async fn delete_object(disk_name: &str, storage_key: &str) -> laravel::Result<()> {
    let disk = storage::disk(disk_name)?;
    match disk.delete(storage_key).await {
        Ok(()) => Ok(()),
        Err(error) if error.downcast_ref::<NotFound>().is_some() => Ok(()),
        Err(error) => Err(error),
    }
}

pub(crate) async fn delete_objects_best_effort(objects: &[(String, String)]) {
    for (disk, storage_key) in objects {
        if let Err(error) = delete_object(disk, storage_key).await {
            tracing::warn!(%disk, %storage_key, %error, "failed to delete feedback attachment object");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_private_disk_name;

    #[test]
    fn resolves_default_local_disk_when_env_vars_are_empty() {
        assert_eq!(resolve_private_disk_name(None, None), Ok("local".to_owned()));
        assert_eq!(resolve_private_disk_name(Some("  "), Some("")), Ok("local".to_owned()));
    }

    #[test]
    fn prefers_explicit_private_attachments_disk_over_filesystem_disk() {
        assert_eq!(
            resolve_private_disk_name(Some("s3"), Some("public")),
            Ok("s3".to_owned())
        );
        assert_eq!(resolve_private_disk_name(None, Some("s3")), Ok("s3".to_owned()));
    }

    #[test]
    fn rejects_public_disk_from_either_attachments_or_fallback_filesystem_disk() {
        assert!(resolve_private_disk_name(Some("public"), None).is_err());
        assert!(resolve_private_disk_name(Some(" PUBLIC "), Some("local")).is_err());
        assert!(resolve_private_disk_name(None, Some("public")).is_err());
        assert!(resolve_private_disk_name(Some(""), Some("Public")).is_err());
    }
}
