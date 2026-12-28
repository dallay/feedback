use laravel::storage::{self, NotFound};
use tracing::warn;

use crate::config::attachments;
use crate::feedback::domain::attachment::{MAX_SCREENSHOT_BYTES, SanitizedScreenshot};

#[derive(Debug, Clone)]
pub(crate) struct StoredObject {
    pub(crate) disk: String,
    pub(crate) path: String,
}

fn generate_object_key(workspace_id: u64, project_id: u64, extension: &str) -> laravel::Result<String> {
    let mut random = [0u8; 20];
    getrandom::fill(&mut random).map_err(|_| laravel::abort(500))?;
    let token = hex::encode(random);
    Ok(format!(
        "feedback-attachments/{workspace_id}/{project_id}/{token}.{extension}"
    ))
}

fn open_private_disk(name: &str) -> laravel::Result<storage::Disk> {
    if name.is_empty() || name.eq_ignore_ascii_case("public") {
        return Err(laravel::abort(500));
    }
    storage::disk(name)
}

pub(crate) async fn put_screenshot(
    workspace_id: u64,
    project_id: u64,
    screenshot: &SanitizedScreenshot,
) -> laravel::Result<StoredObject> {
    let disk_name = attachments::configured_disk()?;
    let disk = open_private_disk(&disk_name)?;
    let path = generate_object_key(workspace_id, project_id, screenshot.format.extension())?;
    disk.put(&path, screenshot.bytes.clone()).await?;
    Ok(StoredObject { disk: disk_name, path })
}

pub(crate) async fn get_bytes(disk_name: &str, path: &str) -> laravel::Result<Option<Vec<u8>>> {
    let disk = open_private_disk(disk_name)?;
    match disk.get_with_limit(path, MAX_SCREENSHOT_BYTES as u64).await {
        Ok(bytes) => Ok(Some(bytes.to_vec())),
        Err(error) if error.is::<NotFound>() => Ok(None),
        Err(error) => Err(error),
    }
}

pub(crate) async fn delete_object(disk_name: &str, path: &str) -> laravel::Result<()> {
    let disk = open_private_disk(disk_name)?;
    match disk.delete(path).await {
        Ok(_) => Ok(()),
        Err(error) if error.is::<NotFound>() => Ok(()),
        Err(error) => Err(error),
    }
}

pub(crate) async fn delete_best_effort(objects: &[(String, String)]) {
    for (disk, path) in objects {
        if let Err(error) = delete_object(disk, path).await {
            warn!(disk = %disk, path = %path, error = %error, "failed to delete attachment object from storage");
        }
    }
}
