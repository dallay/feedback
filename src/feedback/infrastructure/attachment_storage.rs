use laravel::storage::{self, NotFound};

use crate::feedback::domain::screenshot::{DEFAULT_ATTACHMENT_RETENTION_DAYS, ValidatedScreenshot};

const MAX_RETENTION_DAYS: u64 = 3_650;

pub(crate) struct StoredAttachmentObject {
    pub(crate) disk: String,
    pub(crate) storage_key: String,
}

pub(crate) fn configured_disk_name() -> String {
    for env_key in ["FEEDBACK_ATTACHMENTS_DISK", "FILESYSTEM_DISK"] {
        if let Ok(value) = std::env::var(env_key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return trimmed.to_owned();
            }
        }
    }
    "local".to_owned()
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
    let disk_name = configured_disk_name();
    let storage_key = generate_storage_key(workspace_id, project_id, screenshot.extension())?;
    let disk = storage::disk(&disk_name)?;
    disk.put(&storage_key, screenshot.bytes.clone()).await?;
    Ok(StoredAttachmentObject {
        disk: disk_name,
        storage_key,
    })
}

pub(crate) async fn read_object(disk_name: &str, storage_key: &str) -> laravel::Result<Vec<u8>> {
    let disk = storage::disk(disk_name)?;
    match disk.get(storage_key).await {
        Ok(bytes) => Ok(bytes.to_vec()),
        Err(error) if error.downcast_ref::<NotFound>().is_some() => Err(laravel::abort(404)),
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
