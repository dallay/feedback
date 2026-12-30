use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use laravel::config::filesystems::{DiskConfig, Filesystems, LocalDisk};
use laravel::config::{self, Env, Section};

const MIN_RETENTION_DAYS: i64 = 1;
const MAX_RETENTION_DAYS: i64 = 3650;

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);
    // Override the framework's default mounted `local` disk with an unmounted
    // private local disk (`mount: None, public: false`) so attachments cannot be
    // reached through any framework HTTP mount or signed-URL route.
    filesystems.add_disk("local", LocalDisk::new("storage/app/private"));
    filesystems
}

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

fn normalize_local_path(path: &Path) -> Option<PathBuf> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => return None,
            Component::Normal(part) => normalized.push(part),
            Component::RootDir | Component::Prefix(_) => normalized.push(component.as_os_str()),
        }
    }
    if normalized.as_os_str().is_empty() {
        return None;
    }
    Some(normalized)
}

fn paths_overlap(left: &Path, right: &Path) -> bool {
    left == right || left.starts_with(right) || right.starts_with(left)
}

fn is_web_root_or_public_alias(normalized: &Path) -> bool {
    let web_root = Path::new("public");
    let public_storage = Path::new("storage/app/public");
    if paths_overlap(normalized, web_root) || paths_overlap(normalized, public_storage) {
        return true;
    }

    // Also guard absolute paths that point into a `public` or `storage/app/public` subtree.
    let components: Vec<&str> = normalized
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();
    if components
        .first()
        .is_some_and(|first| first.eq_ignore_ascii_case("public"))
    {
        return true;
    }
    components.windows(3).any(|window| {
        window[0].eq_ignore_ascii_case("storage")
            && window[1].eq_ignore_ascii_case("app")
            && window[2].eq_ignore_ascii_case("public")
    })
}

fn is_verified_private_local_disk(name: &str, local: &LocalDisk, disks: &BTreeMap<String, DiskConfig>) -> bool {
    if local.public || local.mount.is_some() {
        return false;
    }

    let Some(normalized_root) = normalize_local_path(&local.root) else {
        return false;
    };

    if is_web_root_or_public_alias(&normalized_root) {
        return false;
    }

    // Fail closed if any other configured local disk that is public or HTTP-mounted
    // shares or aliases this disk's root directory.
    for (other_name, other_config) in disks {
        if other_name == name {
            continue;
        }
        if let DiskConfig::Local(other_local) = other_config
            && (other_local.public || other_local.mount.is_some())
        {
            let Some(other_root) = normalize_local_path(&other_local.root) else {
                return false;
            };
            if paths_overlap(&normalized_root, &other_root) {
                return false;
            }
        }
    }

    true
}

/// Fail-closed check that the resolved `DiskConfig` is a verified local private disk
/// (`!public`, `mount.is_none()`, and no web-root or public/mounted disk alias).
///
/// Remote object storage (`S3`, `LaravelCloud`) and ambiguous `ReadThrough` disks
/// fail closed until real remote bucket-policy/ACL verification is implemented.
pub(crate) fn is_private_disk_config(name: &str, disks: &BTreeMap<String, DiskConfig>) -> bool {
    let Some(config) = disks.get(name) else {
        return false;
    };

    match config {
        DiskConfig::Local(local) => is_verified_private_local_disk(name, local, disks),
        DiskConfig::S3(_) | DiskConfig::LaravelCloud(_) | DiskConfig::ReadThrough(_) => false,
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
    fn accepts_only_verified_unmounted_local_private_disks_and_fails_closed_otherwise() {
        let mut disks = BTreeMap::new();
        disks.insert("local".into(), DiskConfig::Local(LocalDisk::new("storage/app/private")));
        disks.insert(
            "public".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/public").mount("/storage").public()),
        );
        disks.insert(
            "mounted_private".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/mounted").mount("/storage/private/mounted")),
        );
        disks.insert(
            "custom_public".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/uploads").public()),
        );
        disks.insert(
            "web_root_alias".into(),
            DiskConfig::Local(LocalDisk::new("public/screenshots")),
        );
        disks.insert(
            "public_storage_alias".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/public/nested")),
        );
        disks.insert(
            "traversal_root".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/private/../public")),
        );
        disks.insert(
            "shares_mounted_root".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/mounted/sub")),
        );
        disks.insert(
            "private_s3".into(),
            DiskConfig::S3(S3Disk::new("private-bucket", "us-east-1")),
        );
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
            "rt_local".into(),
            DiskConfig::ReadThrough(ReadThroughDisk::new("local", "local")),
        );

        assert!(is_private_disk_config("local", &disks));
        assert!(!is_private_disk_config("public", &disks));
        assert!(!is_private_disk_config("mounted_private", &disks));
        assert!(!is_private_disk_config("custom_public", &disks));
        assert!(!is_private_disk_config("web_root_alias", &disks));
        assert!(!is_private_disk_config("public_storage_alias", &disks));
        assert!(!is_private_disk_config("traversal_root", &disks));
        assert!(!is_private_disk_config("shares_mounted_root", &disks));
        assert!(!is_private_disk_config("private_s3", &disks));
        assert!(!is_private_disk_config("private_cloud", &disks));
        assert!(!is_private_disk_config("rt_local", &disks));
        assert!(!is_private_disk_config("unknown", &disks));
    }
}
