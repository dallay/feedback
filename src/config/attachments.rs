use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use laravel::config::filesystems::{DiskConfig, Filesystems, LocalDisk};
use laravel::config::{self, Env, Section};

const MIN_RETENTION_DAYS: i64 = 1;
const MAX_RETENTION_DAYS: i64 = 3650;
const PRIVATE_LOCAL_ROOT: &str = "storage/app/private";

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);
    // Override the framework's default mounted `local` disk with an unmounted
    // private local disk (`mount: None, public: false`) so attachments cannot be
    // reached through any framework HTTP mount or signed-URL route.
    filesystems.add_disk("local", LocalDisk::new(PRIVATE_LOCAL_ROOT));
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

/// Screenshot attachments remain disabled (fail-closed) in production until a
/// separate reviewed rollout provisions distinct restricted PostgreSQL roles,
/// scoped RLS policies, and durable shared private storage across web replicas
/// and background workers.
pub(crate) fn enabled() -> bool {
    enabled_for_env(laravel::config().app.env.is_production())
}

fn enabled_for_env(is_production: bool) -> bool {
    !is_production
}

pub(crate) fn configured_disk() -> laravel::Result<String> {
    if !enabled() {
        return Err(laravel::abort(503));
    }

    let config = laravel::config();
    let section = config.section::<AttachmentConfig>();
    validate_visibility(&section.visibility)?;

    let configured = section.disk.trim().to_owned();
    let disk = if configured.is_empty() {
        config.filesystems.default.trim().to_owned()
    } else {
        configured
    };

    validate_private_disk_for_cleanup(&disk)?;
    Ok(disk)
}

/// Validates both feature enablement and private-disk safety.
/// Used for new uploads and reads, which remain fail-closed in production.
pub(crate) fn validate_private_disk_name(name: &str) -> laravel::Result<()> {
    if !enabled() {
        return Err(laravel::abort(503));
    }

    validate_private_disk_for_cleanup(name)
}

/// Validates private-disk safety and authoritative storage identity independently
/// of feature enablement so authorized cleanup (owner deletion, retention purge,
/// and workspace erasure) can remove pre-existing objects/tombstones only when a
/// verified private durable backend is available, while failing closed whenever
/// storage identity/durability cannot be verified (including unverified local
/// container roots in production).
pub(crate) fn validate_private_disk_for_cleanup(name: &str) -> laravel::Result<()> {
    let config = laravel::config();
    let section = config.section::<AttachmentConfig>();
    validate_visibility(&section.visibility)?;

    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(laravel::abort(500));
    }

    let is_production = config.app.env.is_production();
    if !is_private_disk_config_for_env(trimmed, &config.filesystems.disks, is_production) {
        if is_production {
            return Err(laravel::abort(503));
        }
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

/// Resolves a local disk root to its real filesystem identity relative to a
/// canonical `base_dir`, resolving symlinks on all existing path components.
///
/// Fails closed (`None`) on:
/// - empty paths or `..` traversal components,
/// - dangling symlinks, symlink loops, or permission errors,
/// - existing non-directory targets when `require_dir_if_exists` is true.
fn resolve_real_path(path: &Path, canonical_base: &Path, require_dir_if_exists: bool) -> Option<PathBuf> {
    let normalized = normalize_local_path(path)?;
    let abs = if normalized.is_absolute() {
        normalized
    } else {
        canonical_base.join(normalized)
    };

    let mut current = abs.as_path();
    let mut tail: Vec<OsString> = Vec::new();
    let resolved_ancestor = loop {
        match fs::symlink_metadata(current) {
            Ok(_) => {
                // `current` exists (or is a symlink). Canonicalize it directly so
                // dangling symlinks or unreadable links fail closed instead of
                // silently falling back to a parent directory.
                let canonical = fs::canonicalize(current).ok()?;
                if tail.is_empty() && require_dir_if_exists && !canonical.is_dir() {
                    return None;
                }
                break canonical;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let file_name = current.file_name()?.to_os_string();
                tail.push(file_name);
                current = current.parent()?;
            }
            Err(_) => return None,
        }
    };

    let mut resolved = resolved_ancestor;
    for part in tail.into_iter().rev() {
        resolved.push(part);
    }
    Some(resolved)
}

fn paths_overlap(left: &Path, right: &Path) -> bool {
    left == right || left.starts_with(right) || right.starts_with(left)
}

fn is_web_root_or_public_alias(resolved: &Path, canonical_base: &Path) -> bool {
    let Some(web_root) = resolve_real_path(Path::new("public"), canonical_base, false) else {
        return true;
    };
    let Some(public_storage) = resolve_real_path(Path::new("storage/app/public"), canonical_base, false) else {
        return true;
    };
    if paths_overlap(resolved, &web_root) || paths_overlap(resolved, &public_storage) {
        return true;
    }

    // Also guard paths that point into a `storage/app/public` subtree outside `canonical_base`.
    let components: Vec<&str> = resolved
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();
    components.windows(3).any(|window| {
        window[0].eq_ignore_ascii_case("storage")
            && window[1].eq_ignore_ascii_case("app")
            && window[2].eq_ignore_ascii_case("public")
    })
}

fn is_verified_private_local_disk(
    name: &str,
    local: &LocalDisk,
    disks: &BTreeMap<String, DiskConfig>,
    base_dir: &Path,
) -> bool {
    if local.public || local.mount.is_some() {
        return false;
    }

    let Ok(canonical_base) = fs::canonicalize(base_dir) else {
        return false;
    };

    let Some(resolved_root) = resolve_real_path(&local.root, &canonical_base, true) else {
        return false;
    };

    // Restrict to the known safe canonical private root (`<canonical_base>/storage/app/private`).
    // Any symlink escaping this directory (e.g., pointing to `public`, `storage/app/public`,
    // a mounted disk, or an arbitrary host directory) resolves outside `expected_private_root`
    // and fails closed.
    let expected_private_root = canonical_base.join(PRIVATE_LOCAL_ROOT);
    if !resolved_root.starts_with(&expected_private_root) {
        return false;
    }

    if is_web_root_or_public_alias(&resolved_root, &canonical_base) {
        return false;
    }

    // Fail closed if any other configured local disk that is public or HTTP-mounted
    // resolves to a real filesystem path overlapping this private root (catching
    // relative-vs-absolute aliases and symlinks in either direction).
    for (other_name, other_config) in disks {
        if other_name == name {
            continue;
        }
        if let DiskConfig::Local(other_local) = other_config
            && (other_local.public || other_local.mount.is_some())
        {
            let Some(other_resolved) = resolve_real_path(&other_local.root, &canonical_base, false) else {
                return false;
            };
            if paths_overlap(&resolved_root, &other_resolved) {
                return false;
            }
        }
    }

    true
}

/// Fail-closed check that the resolved `DiskConfig` is a verified private disk
/// for the given environment:
/// - Outside production, accepts a verified local private disk (`!public`,
///   `mount.is_none()`, canonical real path under `<cwd>/storage/app/private`,
///   and no real-path or symlink overlap with web-root or any public/mounted disk).
/// - In production, `Local` disks fail closed because multi-replica deployments
///   without a verified shared durable attachment mount cannot establish that a
///   `NotFound` object is absent from authoritative storage.
/// - Remote object storage (`S3`, `LaravelCloud`) and ambiguous `ReadThrough`
///   disks fail closed until real remote bucket-policy/ACL verification is added.
pub(crate) fn is_private_disk_config_for_env(
    name: &str,
    disks: &BTreeMap<String, DiskConfig>,
    is_production: bool,
) -> bool {
    let Ok(cwd) = std::env::current_dir() else {
        return false;
    };
    is_private_disk_config_in_base_dir(name, disks, &cwd, is_production)
}

fn is_private_disk_config_in_base_dir(
    name: &str,
    disks: &BTreeMap<String, DiskConfig>,
    base_dir: &Path,
    is_production: bool,
) -> bool {
    let Some(config) = disks.get(name) else {
        return false;
    };

    match config {
        DiskConfig::Local(local) => {
            if is_production {
                return false;
            }
            is_verified_private_local_disk(name, local, disks, base_dir)
        }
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
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use laravel::config::filesystems::{DiskConfig, LaravelCloudDisk, LocalDisk, ReadThroughDisk, S3Disk};

    use super::{
        enabled_for_env, is_private_disk_config_for_env, is_private_disk_config_in_base_dir, validate_visibility,
    };

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "feedback-attachments-path-test-{label}-{}-{unique}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create disposable test dir");
            Self(path)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn attachments_are_disabled_in_production_and_enabled_elsewhere() {
        assert!(!enabled_for_env(true));
        assert!(enabled_for_env(false));
    }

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

        assert!(is_private_disk_config_for_env("local", &disks, false));
        assert!(
            !is_private_disk_config_for_env("local", &disks, true),
            "production local disk must fail closed until storage identity/durability is explicitly verified"
        );
        assert!(!is_private_disk_config_for_env("public", &disks, false));
        assert!(!is_private_disk_config_for_env("mounted_private", &disks, false));
        assert!(!is_private_disk_config_for_env("custom_public", &disks, false));
        assert!(!is_private_disk_config_for_env("web_root_alias", &disks, false));
        assert!(!is_private_disk_config_for_env("public_storage_alias", &disks, false));
        assert!(!is_private_disk_config_for_env("traversal_root", &disks, false));
        assert!(!is_private_disk_config_for_env("shares_mounted_root", &disks, false));
        assert!(!is_private_disk_config_for_env("private_s3", &disks, false));
        assert!(!is_private_disk_config_for_env("private_cloud", &disks, false));
        assert!(!is_private_disk_config_for_env("rt_local", &disks, false));
        assert!(!is_private_disk_config_for_env("unknown", &disks, false));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_real_filesystem_absolute_aliases_and_symlinks_fail_closed() {
        use std::os::unix::fs::symlink;

        let sandbox = TempDirGuard::new("aliases");
        let base = fs::canonicalize(&sandbox.0).expect("canonicalize sandbox");
        fs::create_dir_all(base.join("storage/app/private")).expect("create private dir");
        fs::create_dir_all(base.join("storage/app/public")).expect("create public dir");
        fs::create_dir_all(base.join("storage/app/mounted")).expect("create mounted dir");
        fs::create_dir_all(base.join("public")).expect("create web root");
        fs::create_dir_all(base.join("outside")).expect("create outside dir");
        fs::write(base.join("storage/app/private/regular_file"), b"not a dir").expect("create regular file");

        symlink(
            base.join("storage/app/public"),
            base.join("storage/app/private/link_to_public"),
        )
        .expect("symlink to public");
        symlink(
            base.join("storage/app/mounted"),
            base.join("storage/app/private/link_to_mounted"),
        )
        .expect("symlink to mounted");
        symlink(base.join("public"), base.join("storage/app/private/link_to_web_root")).expect("symlink to web root");
        symlink(
            base.join("storage/app/nonexistent_target"),
            base.join("storage/app/private/dangling_link"),
        )
        .expect("dangling symlink");

        let mut disks = BTreeMap::new();
        disks.insert("local".into(), DiskConfig::Local(LocalDisk::new("storage/app/private")));
        disks.insert(
            "abs_private".into(),
            DiskConfig::Local(LocalDisk::new(base.join("storage/app/private"))),
        );
        disks.insert(
            "public".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/public").mount("/storage").public()),
        );
        disks.insert(
            "mounted".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/mounted").mount("/storage/mounted")),
        );
        // Absolute paths aliasing relative public/web-root/mounted directories.
        disks.insert(
            "abs_public_alias".into(),
            DiskConfig::Local(LocalDisk::new(base.join("storage/app/public"))),
        );
        disks.insert(
            "abs_web_root_alias".into(),
            DiskConfig::Local(LocalDisk::new(base.join("public"))),
        );
        disks.insert(
            "abs_mounted_alias".into(),
            DiskConfig::Local(LocalDisk::new(base.join("storage/app/mounted"))),
        );
        // Symlinks inside `storage/app/private` escaping to public/mounted/web-root or dangling.
        disks.insert(
            "symlink_public".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/private/link_to_public")),
        );
        disks.insert(
            "symlink_public_nested".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/private/link_to_public/nested")),
        );
        disks.insert(
            "symlink_mounted".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/private/link_to_mounted")),
        );
        disks.insert(
            "symlink_web_root".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/private/link_to_web_root")),
        );
        disks.insert(
            "dangling_symlink".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/private/dangling_link")),
        );
        disks.insert(
            "regular_file_root".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/private/regular_file")),
        );
        disks.insert("outside_root".into(), DiskConfig::Local(LocalDisk::new("outside")));

        assert!(is_private_disk_config_in_base_dir("local", &disks, &base, false));
        assert!(!is_private_disk_config_in_base_dir("local", &disks, &base, true));
        assert!(is_private_disk_config_in_base_dir("abs_private", &disks, &base, false));
        assert!(!is_private_disk_config_in_base_dir("abs_private", &disks, &base, true));
        assert!(!is_private_disk_config_in_base_dir(
            "abs_public_alias",
            &disks,
            &base,
            false
        ));
        assert!(!is_private_disk_config_in_base_dir(
            "abs_web_root_alias",
            &disks,
            &base,
            false
        ));
        assert!(!is_private_disk_config_in_base_dir(
            "abs_mounted_alias",
            &disks,
            &base,
            false
        ));
        assert!(!is_private_disk_config_in_base_dir(
            "symlink_public",
            &disks,
            &base,
            false
        ));
        assert!(!is_private_disk_config_in_base_dir(
            "symlink_public_nested",
            &disks,
            &base,
            false
        ));
        assert!(!is_private_disk_config_in_base_dir(
            "symlink_mounted",
            &disks,
            &base,
            false
        ));
        assert!(!is_private_disk_config_in_base_dir(
            "symlink_web_root",
            &disks,
            &base,
            false
        ));
        assert!(!is_private_disk_config_in_base_dir(
            "dangling_symlink",
            &disks,
            &base,
            false
        ));
        assert!(!is_private_disk_config_in_base_dir(
            "regular_file_root",
            &disks,
            &base,
            false
        ));
        assert!(!is_private_disk_config_in_base_dir(
            "outside_root",
            &disks,
            &base,
            false
        ));

        // Reverse alias: a mounted disk whose root is a symlink pointing into `storage/app/private`
        // MUST cause `"local"` itself to fail closed.
        symlink(
            base.join("storage/app/private"),
            base.join("storage/app/mounted_escape"),
        )
        .expect("symlink mounted escape");
        disks.insert(
            "mounted_escape".into(),
            DiskConfig::Local(LocalDisk::new("storage/app/mounted_escape").mount("/leak")),
        );
        assert!(!is_private_disk_config_in_base_dir("local", &disks, &base, false));

        // Direct private-root symlink: if `storage/app/private` itself is a symlink to `storage/app/public`,
        // `"local"` MUST fail closed.
        let symlinked_sandbox = TempDirGuard::new("symlinked-private-root");
        let symlinked_base = fs::canonicalize(&symlinked_sandbox.0).expect("canonicalize second sandbox");
        fs::create_dir_all(symlinked_base.join("storage/app/public")).expect("create public dir");
        symlink(
            symlinked_base.join("storage/app/public"),
            symlinked_base.join("storage/app/private"),
        )
        .expect("symlink private root to public");
        let mut minimal = BTreeMap::new();
        minimal.insert("local".into(), DiskConfig::Local(LocalDisk::new("storage/app/private")));
        assert!(!is_private_disk_config_in_base_dir(
            "local",
            &minimal,
            &symlinked_base,
            false
        ));
    }
}
