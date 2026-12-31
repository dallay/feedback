use std::time::Duration;

use laravel::storage::{self, NotFound};
use tokio::time::timeout;

use crate::config::attachments;
use crate::feedback::domain::attachment::MAX_SCREENSHOT_BYTES;

/// Upper bound on any single storage operation; kept strictly below the outbox
/// worker claim lease (`CLAIM_LEASE_SECONDS = 60`) so an in-flight deletion cannot
/// outlive its exclusive claim.
pub(crate) const STORAGE_OP_TIMEOUT: Duration = Duration::from_secs(15);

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
    attachments::validate_private_disk_name(name)?;
    storage::disk(name)
}

fn open_private_disk_for_cleanup(name: &str) -> laravel::Result<storage::Disk> {
    attachments::validate_private_disk_for_cleanup(name)?;
    storage::disk(name)
}

pub(crate) fn prepare_object_target(
    workspace_id: u64,
    project_id: u64,
    extension: &str,
) -> laravel::Result<StoredObject> {
    let disk_name = attachments::configured_disk()?;
    let path = generate_object_key(workspace_id, project_id, extension)?;
    Ok(StoredObject { disk: disk_name, path })
}

pub(crate) async fn write_object(target: &StoredObject, bytes: Vec<u8>) -> laravel::Result<()> {
    let disk = open_private_disk(&target.disk)?;
    timeout(STORAGE_OP_TIMEOUT, disk.put(&target.path, bytes))
        .await
        .map_err(|_| laravel::abort(503))??;
    Ok(())
}

pub(crate) async fn get_bytes(disk_name: &str, path: &str) -> laravel::Result<Option<Vec<u8>>> {
    let disk = open_private_disk(disk_name)?;
    match timeout(
        STORAGE_OP_TIMEOUT,
        disk.get_with_limit(path, MAX_SCREENSHOT_BYTES as u64),
    )
    .await
    .map_err(|_| laravel::abort(503))?
    {
        Ok(bytes) => Ok(Some(bytes.to_vec())),
        Err(error) if error.is::<NotFound>() => Ok(None),
        Err(error) => Err(error),
    }
}

/// Deletes an attachment object on a verified private cleanup backend.
///
/// Treating `NotFound` as idempotent success is safe only because
/// `open_private_disk_for_cleanup` verifies an authoritative private disk and
/// fails closed on unverified production local roots, preventing a replica or
/// worker with a separate filesystem from falsely clearing tombstones/outbox rows.
pub(crate) async fn delete_object(disk_name: &str, path: &str) -> laravel::Result<()> {
    let disk = open_private_disk_for_cleanup(disk_name)?;
    match timeout(STORAGE_OP_TIMEOUT, disk.delete(path))
        .await
        .map_err(|_| laravel::abort(503))?
    {
        Ok(_) => Ok(()),
        Err(error) if error.is::<NotFound>() => Ok(()),
        Err(error) => Err(error),
    }
}
