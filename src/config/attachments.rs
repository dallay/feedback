use std::collections::{BTreeMap, HashSet};

use laravel::config::Section;
use laravel::config::filesystems::DiskConfig;

const MIN_RETENTION_DAYS: i64 = 1;
const MAX_RETENTION_DAYS: i64 = 3650;

#[derive(Debug, Clone, Section)]
pub(crate) struct AttachmentConfig {
    #[env("FEEDBACK_ATTACHMENTS_DISK", default = "")]
    disk: String,
    #[env("FEEDBACK_ATTACHMENTS_VISIBILITY", default = "private")]
    visibility: String,
    #[env("FEEDBACK_ATTACHMENT_RETENTION_DAYS", default = 90)]
    retention_days: i64,
}

pub(crate) fn configured_disk() -> laravel::Result<String> {
    let config = laravel::config();
    let section = config.section::<AttachmentConfig>();
    validate_visibility(&section.visibility)?;

    let configured = section.disk.trim().to_owned();
    let disk = if configured.is_empty() {
        config.filesystems.default.trim().to_owned()
    } else {
        configured
    };

    validate_private_disk_name(&disk)?;
    Ok(disk)
}

pub(crate) fn validate_private_disk_name(name: &str) -> laravel::Result<()> {
    let config = laravel::config();
    let section = config.section::<AttachmentConfig>();
    validate_visibility(&section.visibility)?;

    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(laravel::abort(500));
    }

    if !is_private_disk_config(trimmed, &config.filesystems.disks) {
        return Err(laravel::abort(500));
    }

    Ok(())
}

fn validate_visibility(visibility: &str) -> laravel::Result<()> {
    if visibility.trim().eq_ignore_ascii_case("private") {
        Ok(())
    } else {
        Err(laravel::abort(500))
    }
}

/// Fail-closed check that the resolved `DiskConfig` (not merely its name) is configured
/// for private-only storage with no public mount or public CDN/bucket URL.
pub(crate) fn is_private_disk_config(name: &str, disks: &BTreeMap<String, DiskConfig>) -> bool {
    let mut visited = HashSet::new();
    is_private_disk_recursive(name, disks, &mut visited)
}

fn is_private_disk_recursive<'a>(
    name: &'a str,
    disks: &'a BTreeMap<String, DiskConfig>,
    visited: &mut HashSet<&'a str>,
) -> bool {
    if !visited.insert(name) {
        return false;
    }

    let Some(config) = disks.get(name) else {
        return false;
    };

    match config {
        DiskConfig::Local(local) => !local.public,
        DiskConfig::S3(s3) => {
            !s3.bucket.trim().is_empty() && s3.public_url.as_deref().is_none_or(|url| url.trim().is_empty())
        }
        DiskConfig::LaravelCloud(cloud) => {
            !cloud.bucket.trim().is_empty() && cloud.public_url.as_deref().is_none_or(|url| url.trim().is_empty())
        }
        DiskConfig::ReadThrough(rt) => {
            is_private_disk_recursive(&rt.primary, disks, visited)
                && is_private_disk_recursive(&rt.fallback, disks, visited)
        }
    }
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use laravel::config::filesystems::{DiskConfig, LaravelCloudDisk, LocalDisk, ReadThroughDisk, S3Disk};

    use super::{is_private_disk_config, validate_visibility};

    #[test]
    fn rejects_unsupported_visibility_values() {
        assert!(validate_visibility("private").is_ok());
        assert!(validate_visibility(" PRIVATE ").is_ok());
        assert!(validate_visibility("public").is_err());
        assert!(validate_visibility("public-read").is_err());
        assert!(validate_visibility("").is_err());
    }

    #[test]
    fn validates_actual_disk_config_not_just_name() {
        let mut disks = BTreeMap::new();
        disks.insert("local".into(), DiskConfig::Local(LocalDisk::new("storage/app/private")));
        disks.insert(
            "custom_public".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/uploads").mount("/uploads").public()),
        );
        disks.insert(
            "private_s3".into(),
            DiskConfig::S3(S3Disk::new("private-bucket", "us-east-1")),
        );
        disks.insert(
            "public_s3".into(),
            DiskConfig::S3(S3Disk::new("public-bucket", "us-east-1").public_url("https://cdn.example.com")),
        );
        disks.insert("empty_bucket_s3".into(), DiskConfig::S3(S3Disk::new("", "us-east-1")));
        disks.insert(
            "private_cloud".into(),
            DiskConfig::LaravelCloud(LaravelCloudDisk::new(
                "priv-bucket",
                "https://r2.example.com",
                "ak",
                "sk",
            )),
        );
        disks.insert(
            "public_cloud".into(),
            DiskConfig::LaravelCloud(
                LaravelCloudDisk::new("pub-bucket", "https://r2.example.com", "ak", "sk")
                    .public_url("https://pub.example.com"),
            ),
        );
        disks.insert(
            "rt_private".into(),
            DiskConfig::ReadThrough(ReadThroughDisk::new("private_s3", "local")),
        );
        disks.insert(
            "rt_leaks".into(),
            DiskConfig::ReadThrough(ReadThroughDisk::new("private_s3", "custom_public")),
        );
        disks.insert(
            "rt_cycle_a".into(),
            DiskConfig::ReadThrough(ReadThroughDisk::new("rt_cycle_b", "local")),
        );
        disks.insert(
            "rt_cycle_b".into(),
            DiskConfig::ReadThrough(ReadThroughDisk::new("rt_cycle_a", "local")),
        );

        assert!(is_private_disk_config("local", &disks));
        assert!(!is_private_disk_config("custom_public", &disks));
        assert!(is_private_disk_config("private_s3", &disks));
        assert!(!is_private_disk_config("public_s3", &disks));
        assert!(!is_private_disk_config("empty_bucket_s3", &disks));
        assert!(is_private_disk_config("private_cloud", &disks));
        assert!(!is_private_disk_config("public_cloud", &disks));
        assert!(is_private_disk_config("rt_private", &disks));
        assert!(!is_private_disk_config("rt_leaks", &disks));
        assert!(!is_private_disk_config("rt_cycle_a", &disks));
        assert!(!is_private_disk_config("unknown", &disks));
    }
}
