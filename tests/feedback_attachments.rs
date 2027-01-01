use std::io::Cursor;

use app::models::{Feedback, Project, ProjectOrigin, User};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageBuffer, ImageFormat, Rgb, Rgba};
use laravel::db::{self, col, values};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt as _;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const ALLOWED_ORIGIN: &str = "https://customer.example";
const MAX_SCREENSHOT_BYTES: usize = 5 * 1024 * 1024;

fn crc32(chunk_type: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in chunk_type.iter().chain(data.iter()) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn png_chunk(chunk_type: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    let len = u32::try_from(data.len()).unwrap_or(0);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(chunk_type, data).to_be_bytes());
    out
}

fn sample_png_with_text_metadata() -> Vec<u8> {
    let img = ImageBuffer::from_pixel(4, 3, Rgba([16u8, 64, 128, 255]));
    let mut base = Vec::new();
    let encoded = DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut base), ImageFormat::Png);
    assert!(encoded.is_ok());

    let ihdr_end = 8 + 12 + 13;
    let mut out = Vec::new();
    out.extend_from_slice(&base[..ihdr_end]);
    out.extend_from_slice(&png_chunk(b"tEXt", b"Comment\0GPS=secret-location"));
    out.extend_from_slice(&png_chunk(b"eXIf", b"Exif\0\0CAMERA-SECRET"));
    out.extend_from_slice(&base[ihdr_end..]);
    out
}

fn sample_jpeg_with_exif() -> Vec<u8> {
    let img = ImageBuffer::from_pixel(4, 3, Rgb([100u8, 150, 200]));
    let mut base = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut base, 90);
    assert!(encoder.encode_image(&img).is_ok());

    let exif_payload = b"Exif\0\0GPS-SECRET-COORDS";
    let app1_len = u16::try_from(exif_payload.len() + 2).unwrap_or(2);
    let mut out = Vec::new();
    out.extend_from_slice(&base[..2]);
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&app1_len.to_be_bytes());
    out.extend_from_slice(exif_payload);
    out.extend_from_slice(&base[2..]);
    out
}

fn sample_webp_with_exif() -> Vec<u8> {
    let img = ImageBuffer::from_pixel(4, 3, Rgba([20u8, 40, 60, 255]));
    let mut base = Vec::new();
    let encoded = DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut base), ImageFormat::WebP);
    assert!(encoded.is_ok());

    let vp8l_chunk = &base[12..];
    let mut body = Vec::new();
    body.extend_from_slice(b"WEBP");
    body.extend_from_slice(b"VP8X");
    body.extend_from_slice(&10u32.to_le_bytes());
    body.extend_from_slice(&[0x18, 0, 0, 0, 3, 0, 0, 2, 0, 0]);
    body.extend_from_slice(vp8l_chunk);
    if !vp8l_chunk.len().is_multiple_of(2) {
        body.push(0);
    }
    let exif = b"Exif\0\0SECRET-CAMERA-MODEL";
    body.extend_from_slice(b"EXIF");
    let exif_len = u32::try_from(exif.len()).unwrap_or(0);
    body.extend_from_slice(&exif_len.to_le_bytes());
    body.extend_from_slice(exif);
    if !exif.len().is_multiple_of(2) {
        body.push(0);
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    let riff_len = u32::try_from(body.len()).unwrap_or(0);
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

async fn workspace_project(slug: &str, owner: &User) -> laravel::Result<(u64, Project)> {
    let workspace_id = db::table("workspaces")
        .insert_get_id(values! { name: "Attachment Team", slug: slug }, "id")
        .await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: workspace_id, user_id: owner.id, role: "owner" })
        .await?;
    let workspace_id = u64::try_from(workspace_id).map_err(|_| laravel::abort(500))?;
    let project = create!(Project {
        name: "Widget App",
        workspace_id: Some(workspace_id),
    })
    .await?;
    create!(ProjectOrigin {
        project_id: project.id,
        workspace_id: Some(workspace_id),
        origin: ALLOWED_ORIGIN,
    })
    .await?;

    Ok((workspace_id, project))
}

async fn attachment_storage_key(feedback_id: u64) -> laravel::Result<Option<String>> {
    let row = db::table("feedback_attachments")
        .select(["storage_path"])
        .filter(col("feedback_id").eq(feedback_id))
        .first::<(String,)>()
        .await?;

    Ok(row.map(|(key,)| key))
}

async fn latest_feedback_id(project_id: u64) -> laravel::Result<u64> {
    let (id,) = db::table("feedbacks")
        .select(["id"])
        .filter(col("project_id").eq(project_id))
        .order_by(col("id").desc())
        .first::<(u64,)>()
        .await?
        .ok_or_else(|| laravel::abort(500))?;

    Ok(id)
}

#[laravel::test]
async fn bug_report_accepts_png_jpeg_and_webp_strips_metadata_and_serves_privately(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let (_workspace_id, project) = workspace_project("att-owner", &owner).await?;
    let (_other_ws, _other_project) = workspace_project("att-outsider", &outsider).await?;

    let samples = [
        (
            "screen.png",
            "image/png",
            sample_png_with_text_metadata(),
            b"GPS=secret-location".as_slice(),
        ),
        (
            "photo.jpg",
            "image/jpeg",
            sample_jpeg_with_exif(),
            b"GPS-SECRET-COORDS".as_slice(),
        ),
        (
            "capture.webp",
            "image/webp",
            sample_webp_with_exif(),
            b"SECRET-CAMERA-MODEL".as_slice(),
        ),
    ];

    for (index, (filename, mime_type, bytes, forbidden_metadata)) in samples.into_iter().enumerate() {
        let message = format!("Bug with screenshot {index}");
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", ALLOWED_ORIGIN)
            .attach("screenshot", Attachment::from_data(bytes, filename).mime(mime_type))
            .form([
                ("message", message.as_str()),
                ("category", "bug"),
                ("reproduction_context[page_path]", "/settings"),
                ("reproduction_context[viewport][width]", "1200"),
                ("reproduction_context[viewport][height]", "800"),
            ])
            .await
            .assert_created()
            .assert_header("access-control-allow-origin", ALLOWED_ORIGIN)
            .assert_header("vary", "Origin");

        let feedback_id = latest_feedback_id(project.id).await?;
        let key = attachment_storage_key(feedback_id)
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        fake_disk.assert_exists(&key).await;

        // Pre-upload lease row must be atomically cleared on commit.
        assert_eq!(
            db::table("attachment_deletions")
                .filter(col("storage_path").eq(key.as_str()))
                .count()
                .await?,
            0
        );

        let (width, height) = db::table("feedback_attachments")
            .select(["width", "height"])
            .filter(col("feedback_id").eq(feedback_id))
            .first::<(i32, i32)>()
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        assert_eq!((width, height), (4, 3));

        let stored = fake_disk.get(&key).await?;
        assert!(
            !stored
                .windows(forbidden_metadata.len())
                .any(|window| window == forbidden_metadata),
            "stored screenshot for {filename} still contained stripped metadata"
        );

        let attachment_path = format!("/w/att-owner/projects/{}/feedback/{feedback_id}/attachment", project.id);

        // Unauthenticated visitor cannot fetch the screenshot.
        let guest_response = app.get(&attachment_path).await;
        assert_ne!(guest_response.status(), 200);

        // Authenticated member of another workspace gets 404.
        app.get(&attachment_path).acting_as(&outsider).await.assert_not_found();

        // Owning workspace member receives exact sanitized bytes and private headers.
        let owner_response = app.get(&attachment_path).acting_as(&owner).await;
        owner_response
            .assert_ok()
            .assert_header("content-type", mime_type)
            .assert_header("cache-control", "private, no-store")
            .assert_header("x-content-type-options", "nosniff");
        assert_eq!(owner_response.text(), String::from_utf8_lossy(&stored));
    }

    Ok(())
}

#[laravel::test]
async fn rejects_unsupported_spoofed_oversized_and_non_bug_screenshots_with_422(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let (_workspace_id, project) = workspace_project("att-invalid", &owner).await?;
    let path = format!("/api/feedback/{}", project.id);

    // 1. SVG file
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .header("x-forwarded-for", "198.51.100.1")
        .attach(
            "screenshot",
            Attachment::from_data(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>".to_vec(), "xss.svg")
                .mime("image/svg+xml"),
        )
        .form([("message", "SVG upload"), ("category", "bug")])
        .await
        .assert_status(422)
        .assert_invalid(&["screenshot"]);

    // 2. Spoofed .png extension with non-PNG bytes
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .header("x-forwarded-for", "198.51.100.2")
        .attach(
            "screenshot",
            Attachment::from_data(b"<svg>not a png</svg>".to_vec(), "spoofed.png").mime("image/png"),
        )
        .form([("message", "Spoofed PNG"), ("category", "bug")])
        .await
        .assert_status(422)
        .assert_invalid(&["screenshot"]);

    // 3. Unsupported MIME type
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .header("x-forwarded-for", "198.51.100.3")
        .attach(
            "screenshot",
            Attachment::from_data(b"GIF89a...".to_vec(), "anim.gif").mime("image/gif"),
        )
        .form([("message", "GIF upload"), ("category", "bug")])
        .await
        .assert_status(422)
        .assert_invalid(&["screenshot"]);

    // 4. Oversized file (> 5 MiB)
    let mut oversized = sample_png_with_text_metadata();
    oversized.resize(MAX_SCREENSHOT_BYTES + 1, 0);
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .header("x-forwarded-for", "198.51.100.4")
        .attach(
            "screenshot",
            Attachment::from_data(oversized, "huge.png").mime("image/png"),
        )
        .form([("message", "Oversized upload"), ("category", "bug")])
        .await
        .assert_status(422)
        .assert_invalid(&["screenshot"]);

    // 5. Valid PNG attached to a non-bug category
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .header("x-forwarded-for", "198.51.100.5")
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "valid.png").mime("image/png"),
        )
        .form([("message", "Feature with screenshot"), ("category", "feature")])
        .await
        .assert_status(422)
        .assert_invalid(&["screenshot"]);

    assert_eq!(
        db::table("feedbacks")
            .filter(col("project_id").eq(project.id))
            .count()
            .await?,
        0
    );
    assert_eq!(db::table("feedback_attachments").count().await?, 0);
    assert_eq!(db::table("attachment_deletions").count().await?, 0);
    let stored_files: Vec<String> = fake_disk.all_files("").try_collect().await?;
    assert!(stored_files.is_empty());

    Ok(())
}

#[laravel::test]
async fn multipart_upload_enforces_exact_origin_cors_and_five_per_minute_rate_limit(
    app: Application,
) -> laravel::Result<()> {
    let _fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let (_workspace_id, project) = workspace_project("att-cors-rate", &owner).await?;
    let path = format!("/api/feedback/{}", project.id);

    // Disallowed origin is rejected with 403 and writes no feedback or attachment.
    app.post(&path)
        .header("origin", "https://evil.example")
        .header("x-forwarded-for", "203.0.113.10")
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "blocked.png").mime("image/png"),
        )
        .form([("message", "Blocked origin"), ("category", "bug")])
        .await
        .assert_status(403);
    assert_eq!(db::table("feedback_attachments").count().await?, 0);

    // 5 multipart submissions in 1 minute succeed; the 6th is rate-limited (429).
    for index in 0..5 {
        let message = format!("Bug #{index}");
        app.post(&path)
            .header("origin", ALLOWED_ORIGIN)
            .header("x-forwarded-for", "203.0.113.11")
            .attach(
                "screenshot",
                Attachment::from_data(sample_png_with_text_metadata(), "bug.png").mime("image/png"),
            )
            .form([("message", message.as_str()), ("category", "bug")])
            .await
            .assert_created()
            .assert_header("access-control-allow-origin", ALLOWED_ORIGIN);
    }

    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .header("x-forwarded-for", "203.0.113.11")
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "bug6.png").mime("image/png"),
        )
        .form([("message", "Bug #6 throttled"), ("category", "bug")])
        .await
        .assert_status(429)
        .assert_header("access-control-allow-origin", ALLOWED_ORIGIN);

    assert_eq!(db::table("feedback_attachments").count().await?, 5);
    Ok(())
}

#[laravel::test]
async fn owner_can_delete_screenshot_without_deleting_feedback_record(app: Application) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let (_workspace_id, project) = workspace_project("att-delete", &owner).await?;
    let (_other_ws, _other_project) = workspace_project("att-delete-other", &outsider).await?;

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "bug.png").mime("image/png"),
        )
        .form([("message", "Keep this bug report"), ("category", "bug")])
        .await
        .assert_created();

    let feedback_id = latest_feedback_id(project.id).await?;
    let key = attachment_storage_key(feedback_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    fake_disk.assert_exists(&key).await;

    let attachment_path = format!(
        "/w/att-delete/projects/{}/feedback/{feedback_id}/attachment",
        project.id
    );

    // Outsider cannot delete the attachment.
    app.delete(&attachment_path)
        .acting_as(&outsider)
        .await
        .assert_not_found();
    fake_disk.assert_exists(&key).await;

    // Owner deletes the screenshot.
    app.delete(&attachment_path).acting_as(&owner).await.assert_redirect();

    fake_disk.assert_missing(&key).await;
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": feedback_id }))
        .await;
    app.assert_database_missing("attachment_deletions", json!({ "storage_path": key }))
        .await;
    app.assert_database_has(
        "feedbacks",
        json!({ "id": feedback_id, "message": "Keep this bug report" }),
    )
    .await;

    // Subsequent GET returns 404.
    app.get(&attachment_path).acting_as(&owner).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn owner_delete_storage_failure_returns_503_hides_attachment_and_recovers_on_retry(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    app.freeze_time();
    let owner = User::factory().create().await?;
    let (_workspace_id, project) = workspace_project("att-del-fail", &owner).await?;

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "fail.png").mime("image/png"),
        )
        .form([("message", "Storage outage during delete"), ("category", "bug")])
        .await
        .assert_created();

    let feedback_id = latest_feedback_id(project.id).await?;
    let key = attachment_storage_key(feedback_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    fake_disk.assert_exists(&key).await;

    // Simulate an unavailable storage disk during owner delete.
    db::table("feedback_attachments")
        .filter(col("feedback_id").eq(feedback_id))
        .update(values! { disk: "unavailable_disk" })
        .await?;

    let attachment_path = format!(
        "/w/att-del-fail/projects/{}/feedback/{feedback_id}/attachment",
        project.id
    );
    let detail_path = format!("/w/att-del-fail/projects/{}/feedback/{feedback_id}", project.id);

    // First real handler DELETE fails storage removal -> returns 503 and tombstones row.
    app.delete(&attachment_path).acting_as(&owner).await.assert_status(503);

    // Tombstoned attachment is immediately hidden from GET, while Feedback/Show truthfully
    // exposes `pending_deletion: true` after reload so the owner can retry.
    app.get(&attachment_path).acting_as(&owner).await.assert_not_found();
    app.get(&detail_path)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Feedback/Show")
        .equals("attachment.pending_deletion", true);
    app.assert_database_has("attachment_deletions", json!({ "storage_path": key, "attempts": 1 }))
        .await;
    fake_disk.assert_exists(&key).await;

    // Second real handler DELETE while storage is STILL failing MUST keep returning 503
    // (never false success) while preserving object, tombstone, outbox, and parent report.
    app.delete(&attachment_path).acting_as(&owner).await.assert_status(503);
    app.assert_database_has("attachment_deletions", json!({ "storage_path": key, "attempts": 2 }))
        .await;
    app.assert_database_has("feedback_attachments", json!({ "feedback_id": feedback_id }))
        .await;
    fake_disk.assert_exists(&key).await;
    app.assert_database_has(
        "feedbacks",
        json!({ "id": feedback_id, "message": "Storage outage during delete" }),
    )
    .await;

    // Restore storage availability: third real handler DELETE resumes the existing tombstone/outbox,
    // removes real bytes and DB rows, and returns redirect success.
    db::table("feedback_attachments")
        .filter(col("feedback_id").eq(feedback_id))
        .update(values! { disk: "local" })
        .await?;
    db::table("attachment_deletions")
        .filter(col("storage_path").eq(key.as_str()))
        .update(values! { disk: "local" })
        .await?;

    app.delete(&attachment_path).acting_as(&owner).await.assert_redirect();

    fake_disk.assert_missing(&key).await;
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": feedback_id }))
        .await;
    app.assert_database_missing("attachment_deletions", json!({ "storage_path": key }))
        .await;
    app.assert_database_has(
        "feedbacks",
        json!({ "id": feedback_id, "message": "Storage outage during delete" }),
    )
    .await;
    app.get(&detail_path)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Feedback/Show")
        .equals("attachment", serde_json::Value::Null);

    // Fourth DELETE on already-completed deletion is idempotent and returns redirect success.
    app.delete(&attachment_path).acting_as(&owner).await.assert_redirect();

    Ok(())
}

#[laravel::test]
async fn expired_attachment_is_blocked_at_read_boundary_before_purge_runs(app: Application) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    app.freeze_time();
    let owner = User::factory().create().await?;
    let (_workspace_id, project) = workspace_project("att-exp-read", &owner).await?;

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "expiring.png").mime("image/png"),
        )
        .form([("message", "Expiring screenshot report"), ("category", "bug")])
        .await
        .assert_created();

    let feedback_id = latest_feedback_id(project.id).await?;
    let key = attachment_storage_key(feedback_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    let attachment_path = format!(
        "/w/att-exp-read/projects/{}/feedback/{feedback_id}/attachment",
        project.id
    );
    let detail_path = format!("/w/att-exp-read/projects/{}/feedback/{feedback_id}", project.id);

    // Before expiry: binary is readable and detail projection exposes the attachment.
    app.get(&attachment_path).acting_as(&owner).await.assert_ok();
    app.get(&detail_path)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Feedback/Show")
        .equals("attachment.pending_deletion", false);

    // Advance synthetic clock past 90-day retention WITHOUT running scheduled purge.
    app.travel(91.days());

    // Read boundary immediately blocks expired bytes and hides expired metadata from detail view.
    app.get(&attachment_path).acting_as(&owner).await.assert_not_found();
    app.get(&detail_path)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Feedback/Show")
        .equals("attachment", serde_json::Value::Null);
    fake_disk.assert_exists(&key).await;

    // Running scheduled purge then removes the expired object and metadata row.
    app.command("attachments:purge-expired").await.assert_successful();
    fake_disk.assert_missing(&key).await;
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": feedback_id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn upload_crash_lease_reclaims_orphaned_object_when_db_commit_never_happens(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    app.freeze_time();

    // Simulate a process crash after write_object succeeded but before DB transaction committed:
    // the file exists on disk and its pre-upload lease row exists in attachment_deletions.
    let orphan_key = "feedback-attachments/99/1/crashed-upload-orphan.png";
    fake_disk.put(orphan_key, sample_png_with_text_metadata()).await?;
    let now = laravel::now().timestamp();
    let lease_until = now.checked_add(10.minutes()).map_err(|_| laravel::abort(500))?;
    db::table("attachment_deletions")
        .insert(values! {
            workspace_id: 99i64,
            disk: "local",
            storage_path: orphan_key,
            state: "upload_lease",
            claim_token: None::<String>,
            claimed_until: None::<laravel::time::Timestamp>,
            attempts: 0i32,
            next_attempt_at: lease_until,
            created_at: now,
            updated_at: now,
        })
        .await?;

    // Before lease expiry, the in-flight upload is untouched.
    app.command("attachments:purge-expired").await.assert_successful();
    fake_disk.assert_exists(orphan_key).await;

    // After lease expiry, scheduled recovery reclaims the orphaned object and clears the outbox row.
    app.travel(11.minutes());
    app.command("attachments:purge-expired").await.assert_successful();
    fake_disk.assert_missing(orphan_key).await;
    app.assert_database_missing("attachment_deletions", json!({ "storage_path": orphan_key }))
        .await;

    Ok(())
}

#[laravel::test]
async fn retention_cleanup_and_expired_workspace_purge_leave_zero_orphans(app: Application) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    app.freeze_time();
    let owner = User::factory().create().await?;
    let (_workspace_id, project) = workspace_project("att-retention", &owner).await?;

    for message in ["Expired bug report", "Fresh bug report"] {
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", ALLOWED_ORIGIN)
            .attach(
                "screenshot",
                Attachment::from_data(sample_png_with_text_metadata(), "shot.png").mime("image/png"),
            )
            .form([("message", message), ("category", "bug")])
            .await
            .assert_created();
    }

    let fresh_id = latest_feedback_id(project.id).await?;
    let expired_id = fresh_id - 1;
    let expired_key = attachment_storage_key(expired_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    let fresh_key = attachment_storage_key(fresh_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;

    db::table("feedback_attachments")
        .filter(col("feedback_id").eq(expired_id))
        .update(values! { expires_at: "2020-01-01 00:00:00" })
        .await?;

    app.command("attachments:purge-expired")
        .await
        .assert_successful()
        .assert_error_output_contains("Purged 1 expired attachment(s).");

    fake_disk.assert_missing(&expired_key).await;
    fake_disk.assert_exists(&fresh_key).await;
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": expired_id }))
        .await;
    app.assert_database_has("feedback_attachments", json!({ "feedback_id": fresh_id }))
        .await;

    // Archive and expire a separate workspace with an attachment and verify workspaces:purge-expired removes its file.
    let archived_at = laravel::now().timestamp().as_second() - (31 * 86_400);
    let archived_ws = db::table("workspaces")
        .insert_get_id(
            values! { name: "Archived WS", slug: "archived-ws-att", archived_at: archived_at },
            "id",
        )
        .await?;
    let archived_project = db::table("projects")
        .insert_get_id(values! { name: "Archived Project", workspace_id: archived_ws }, "id")
        .await?;
    let archived_feedback = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: archived_project,
                workspace_id: archived_ws,
                message: "Archived bug",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    let archived_key = format!("feedback-attachments/{archived_ws}/{archived_project}/archived.png");
    fake_disk.put(&archived_key, sample_png_with_text_metadata()).await?;
    let now = laravel::now().timestamp();
    let expires_at = now
        .checked_add((90 * 86_400).seconds())
        .map_err(|_| laravel::abort(500))?;
    db::table("feedback_attachments")
        .insert(values! {
            feedback_id: archived_feedback,
            project_id: archived_project,
            workspace_id: archived_ws,
            disk: "local",
            storage_path: archived_key.as_str(),
            mime_type: "image/png",
            byte_size: 128i64,
            width: 4i32,
            height: 3i32,
            expires_at: expires_at,
            created_at: now,
            updated_at: now,
        })
        .await?;
    fake_disk.assert_exists(&archived_key).await;

    app.command("workspaces:purge-expired").await.assert_successful();

    fake_disk.assert_missing(&archived_key).await;
    assert!(
        !db::table("workspaces")
            .filter(col("id").eq(archived_ws))
            .exists()
            .await?
    );
    app.assert_database_missing("attachment_deletions", json!({ "storage_path": archived_key }))
        .await;

    Ok(())
}

#[laravel::test]
async fn workspace_permanent_delete_and_cascade_storage_failure_recover_via_outbox(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    app.freeze_time();
    let owner = User::factory().create().await?;
    let (_deleted_ws, deleted_project) = workspace_project("att-purge-del", &owner).await?;
    let (_kept_ws, kept_project) = workspace_project("att-purge-keep", &owner).await?;

    app.post(format!("/api/feedback/{}", deleted_project.id))
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "del.png").mime("image/png"),
        )
        .form([("message", "To be purged"), ("category", "bug")])
        .await
        .assert_created();
    let deleted_feedback_id = latest_feedback_id(deleted_project.id).await?;
    let deleted_key = attachment_storage_key(deleted_feedback_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;

    app.post(format!("/api/feedback/{}", kept_project.id))
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "keep.png").mime("image/png"),
        )
        .form([("message", "To be kept"), ("category", "bug")])
        .await
        .assert_created();
    let kept_feedback_id = latest_feedback_id(kept_project.id).await?;
    let kept_key = attachment_storage_key(kept_feedback_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;

    // Force storage deletion to fail during workspace cascade so we prove the outbox survives cascade.
    db::table("feedback_attachments")
        .filter(col("feedback_id").eq(deleted_feedback_id))
        .update(values! { disk: "unavailable_disk" })
        .await?;

    app.post("/w/att-purge-del/settings/delete")
        .acting_as(&owner)
        .json(json!({ "password": "password" }))
        .await
        .assert_ok();

    // Workspace and feedback_attachments cascaded, kept workspace untouched, and outbox preserved the object pointer.
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": deleted_feedback_id }))
        .await;
    app.assert_database_has("feedback_attachments", json!({ "feedback_id": kept_feedback_id }))
        .await;
    app.assert_database_has("attachment_deletions", json!({ "storage_path": deleted_key }))
        .await;
    fake_disk.assert_exists(&deleted_key).await;
    fake_disk.assert_exists(&kept_key).await;

    // Restore disk availability and advance past backoff; scheduled recovery removes the cascaded object.
    db::table("attachment_deletions")
        .filter(col("storage_path").eq(deleted_key.as_str()))
        .update(values! { disk: "local" })
        .await?;
    app.travel(5.minutes());

    app.command("attachments:purge-expired").await.assert_successful();

    fake_disk.assert_missing(&deleted_key).await;
    fake_disk.assert_exists(&kept_key).await;
    app.assert_database_missing("attachment_deletions", json!({ "storage_path": deleted_key }))
        .await;

    Ok(())
}

#[laravel::test]
async fn expired_purge_keeps_db_metadata_row_as_retry_pointer_when_object_deletion_fails(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    app.freeze_time();
    let owner = User::factory().create().await?;
    let (workspace_id, project) = workspace_project("att-purge-retry", &owner).await?;
    let now = laravel::now().timestamp();
    let expired_at = now.checked_sub(86_400.seconds()).map_err(|_| laravel::abort(500))?;

    // Row 1: points to an unavailable disk so storage deletion fails.
    let failing_feedback = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: project.id,
                workspace_id: workspace_id,
                message: "Failing storage delete",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    let failing_attachment_id = db::table("feedback_attachments")
        .insert_get_id(
            values! {
                feedback_id: failing_feedback,
                project_id: project.id,
                workspace_id: workspace_id,
                disk: "unavailable_disk",
                storage_path: "feedback-attachments/1/1/failing.png",
                mime_type: "image/png",
                byte_size: 64i64,
                width: 4i32,
                height: 3i32,
                expires_at: expired_at,
                created_at: now,
                updated_at: now,
            },
            "id",
        )
        .await?;

    // Row 2: valid local disk object that should still be purged in the same run.
    let succeeding_feedback = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: project.id,
                workspace_id: workspace_id,
                message: "Succeeding storage delete",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    let succeeding_key = "feedback-attachments/1/1/succeeding.png";
    fake_disk.put(succeeding_key, sample_png_with_text_metadata()).await?;
    let succeeding_attachment_id = db::table("feedback_attachments")
        .insert_get_id(
            values! {
                feedback_id: succeeding_feedback,
                project_id: project.id,
                workspace_id: workspace_id,
                disk: "local",
                storage_path: succeeding_key,
                mime_type: "image/png",
                byte_size: 128i64,
                width: 4i32,
                height: 3i32,
                expires_at: expired_at,
                created_at: now,
                updated_at: now,
            },
            "id",
        )
        .await?;

    app.command("attachments:purge-expired").await.assert_successful();

    app.assert_database_has("feedback_attachments", json!({ "id": failing_attachment_id }))
        .await;
    fake_disk.assert_missing(succeeding_key).await;
    app.assert_database_missing("feedback_attachments", json!({ "id": succeeding_attachment_id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn attachment_read_enforces_byte_cap_and_rejects_public_disk(app: Application) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let (workspace_id, project) = workspace_project("att-read-caps", &owner).await?;
    let now = laravel::now().timestamp();
    let expires_at = now
        .checked_add((90 * 86_400).seconds())
        .map_err(|_| laravel::abort(500))?;

    let oversized_feedback = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: project.id,
                workspace_id: workspace_id,
                message: "Oversized stored attachment",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    let oversized_key = format!("feedback-attachments/{workspace_id}/{}/oversized.png", project.id);
    fake_disk
        .put(&oversized_key, vec![0u8; MAX_SCREENSHOT_BYTES + 1])
        .await?;
    db::table("feedback_attachments")
        .insert(values! {
            feedback_id: oversized_feedback,
            project_id: project.id,
            workspace_id: workspace_id,
            disk: "local",
            storage_path: oversized_key.as_str(),
            mime_type: "image/png",
            byte_size: i64::try_from(MAX_SCREENSHOT_BYTES).unwrap_or(0),
            width: 4i32,
            height: 3i32,
            expires_at: expires_at,
            created_at: now,
            updated_at: now,
        })
        .await?;

    app.get(format!(
        "/w/att-read-caps/projects/{}/feedback/{oversized_feedback}/attachment",
        project.id
    ))
    .acting_as(&owner)
    .await
    .assert_status(500);

    let public_feedback = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: project.id,
                workspace_id: workspace_id,
                message: "Public disk attachment",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    db::table("feedback_attachments")
        .insert(values! {
            feedback_id: public_feedback,
            project_id: project.id,
            workspace_id: workspace_id,
            disk: "public",
            storage_path: "feedback-attachments/public-should-fail.png",
            mime_type: "image/png",
            byte_size: 64i64,
            width: 4i32,
            height: 3i32,
            expires_at: expires_at,
            created_at: now,
            updated_at: now,
        })
        .await?;

    app.get(format!(
        "/w/att-read-caps/projects/{}/feedback/{public_feedback}/attachment",
        project.id
    ))
    .acting_as(&owner)
    .await
    .assert_status(500);

    Ok(())
}

#[laravel::test]
async fn related_duplicate_view_does_not_expose_storage_paths_or_other_attachments(
    app: Application,
) -> laravel::Result<()> {
    let _fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let (workspace_id, project) = workspace_project("att-dup", &owner).await?;

    let canonical = create!(Feedback {
        project_id: project.id,
        workspace_id: Some(workspace_id),
        message: "Canonical report without screenshot",
        category: Some("bug"),
        status: "new",
    })
    .await?;

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "dup.png").mime("image/png"),
        )
        .form([("message", "Duplicate report with screenshot"), ("category", "bug")])
        .await
        .assert_created();
    let duplicate_id = latest_feedback_id(project.id).await?;
    let duplicate_key = attachment_storage_key(duplicate_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;

    app.post(format!(
        "/w/att-dup/projects/{}/feedback/{}/duplicates",
        project.id, canonical.id
    ))
    .acting_as(&owner)
    .json(json!({ "related_feedback_id": duplicate_id.to_string() }))
    .await
    .assert_redirect();

    // Viewing canonical report must NOT include duplicate's storage_key or attachment URL/bytes.
    let canonical_page = app
        .get(format!("/w/att-dup/projects/{}/feedback/{}", project.id, canonical.id))
        .acting_as(&owner)
        .await;
    canonical_page
        .assert_ok()
        .assert_inertia()
        .component("Feedback/Show")
        .missing("relatedFeedback.0.storage_path");
    let canonical_body = canonical_page.text();
    assert!(!canonical_body.contains(&duplicate_key));
    assert!(!canonical_body.contains("storage_path"));
    assert!(!canonical_body.contains(&format!("/feedback/{duplicate_id}/attachment")));

    // Viewing duplicate report includes safe metadata (mime_type, width, height) but NOT storage_path.
    let duplicate_page = app
        .get(format!("/w/att-dup/projects/{}/feedback/{duplicate_id}", project.id))
        .acting_as(&owner)
        .await;
    duplicate_page
        .assert_ok()
        .assert_inertia()
        .component("Feedback/Show")
        .equals("attachment.mime_type", "image/png")
        .equals("attachment.width", 4)
        .equals("attachment.height", 3)
        .missing("attachment.storage_path");
    let duplicate_body = duplicate_page.text();
    assert!(!duplicate_body.contains(&duplicate_key));
    assert!(!duplicate_body.contains("storage_path"));

    Ok(())
}

#[tokio::test]
async fn unverified_remote_s3_and_unsupported_visibility_fail_closed() -> laravel::Result<()> {
    // Remote S3 storage fails closed even without AWS_URL and with visibility=private,
    // because config strings alone cannot verify remote bucket policies/ACLs.
    let app_s3 = app::testing::configure()
        .with_envs([
            ("FEEDBACK_ATTACHMENTS_DISK", "s3"),
            ("FEEDBACK_ATTACHMENTS_VISIBILITY", "private"),
            ("AWS_BUCKET", "unverified-remote-bucket"),
            ("AWS_DEFAULT_REGION", "us-east-1"),
            ("AWS_ACCESS_KEY_ID", "test-access-key"),
            ("AWS_SECRET_ACCESS_KEY", "test-secret-key"),
        ])
        .create();

    app_s3
        .scope(async || {
            let owner = User::factory().create().await?;
            let (_workspace_id, project) = workspace_project("att-s3-fail-closed", &owner).await?;

            app_s3
                .post(format!("/api/feedback/{}", project.id))
                .header("origin", ALLOWED_ORIGIN)
                .attach(
                    "screenshot",
                    Attachment::from_data(sample_png_with_text_metadata(), "fail.png").mime("image/png"),
                )
                .form([("message", "Must fail closed on unverified S3"), ("category", "bug")])
                .await
                .assert_status(500);

            assert_eq!(db::table("feedback_attachments").count().await?, 0);
            assert_eq!(db::table("attachment_deletions").count().await?, 0);
            Ok::<(), laravel::Error>(())
        })
        .await?;

    let app_bad_vis = app::testing::configure()
        .with_envs([
            ("FEEDBACK_ATTACHMENTS_DISK", "local"),
            ("FEEDBACK_ATTACHMENTS_VISIBILITY", "public-read"),
        ])
        .create();

    app_bad_vis
        .scope(async || {
            let _fake_disk = storage::fake("local")?;
            let owner = User::factory().create().await?;
            let (_workspace_id, project) = workspace_project("att-bad-vis", &owner).await?;

            app_bad_vis
                .post(format!("/api/feedback/{}", project.id))
                .header("origin", ALLOWED_ORIGIN)
                .attach(
                    "screenshot",
                    Attachment::from_data(sample_png_with_text_metadata(), "fail.png").mime("image/png"),
                )
                .form([("message", "Unsupported visibility"), ("category", "bug")])
                .await
                .assert_status(500);

            assert_eq!(db::table("feedback_attachments").count().await?, 0);
            Ok(())
        })
        .await
}

#[tokio::test]
async fn attachments_fail_closed_in_production_while_plain_feedback_succeeds() -> laravel::Result<()> {
    let app_prod = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_DEBUG", "false"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
            ("WIDGET_TURNSTILE_ALLOW_DISABLED", "true"),
            ("FEEDBACK_ATTACHMENTS_DISK", "local"),
            ("FEEDBACK_ATTACHMENTS_VISIBILITY", "private"),
        ])
        .create();

    app_prod
        .scope(async || {
            app_prod.command("migrate --force").await.assert_successful();

            let fake_disk = storage::fake("local")?;
            let owner = User::factory().create().await?;
            let unique_slug = format!("att-prod-guard-{}", owner.id);
            let (workspace_id, project) = workspace_project(&unique_slug, &owner).await?;

            // Embed endpoint advertises attachmentsEnabled=false in production.
            let embed = app_prod.get(format!("/embed/{}", project.id)).await;
            embed.assert_ok();
            let embed_body = embed.text();
            assert!(
                embed_body.contains("\"attachmentsEnabled\":false")
                    || embed_body.contains("&quot;attachmentsEnabled&quot;:false"),
                "expected production widget embed to disable attachments UI"
            );

            // Submitting a bug report WITH a screenshot fails closed with 503 and writes nothing.
            app_prod
                .post(format!("/api/feedback/{}", project.id))
                .header("origin", ALLOWED_ORIGIN)
                .attach(
                    "screenshot",
                    Attachment::from_data(sample_png_with_text_metadata(), "prod-fail.png").mime("image/png"),
                )
                .form([
                    ("message", "Screenshot must fail closed in production"),
                    ("category", "bug"),
                ])
                .await
                .assert_status(503);

            assert_eq!(
                db::table("feedbacks")
                    .filter(col("project_id").eq(project.id))
                    .count()
                    .await?,
                0
            );
            assert_eq!(
                db::table("feedback_attachments")
                    .filter(col("workspace_id").eq(workspace_id))
                    .count()
                    .await?,
                0
            );
            assert_eq!(
                db::table("attachment_deletions")
                    .filter(col("workspace_id").eq(workspace_id))
                    .count()
                    .await?,
                0
            );
            let stored_files: Vec<String> = fake_disk.all_files("").try_collect().await?;
            assert!(stored_files.is_empty());

            // Plain bug reports WITHOUT a screenshot continue to work normally in production.
            app_prod
                .post(format!("/api/feedback/{}", project.id))
                .header("origin", ALLOWED_ORIGIN)
                .form([("message", "Plain bug report in production"), ("category", "bug")])
                .await
                .assert_status(201);

            let feedback_id: u64 = db::table("feedbacks")
                .select(["id"])
                .filter(col("project_id").eq(project.id))
                .first::<(u64,)>()
                .await?
                .expect("plain feedback row")
                .0;

            // Authenticated owner attachment read endpoint remains fail-closed with 503 in production.
            let attachment_path = format!(
                "/w/{unique_slug}/projects/{}/feedback/{feedback_id}/attachment",
                project.id
            );
            app_prod
                .get(&attachment_path)
                .acting_as(&owner)
                .await
                .assert_status(503);

            // Synthetic pre-existing legacy tombstone deletion/retry case in production:
            // 1) When no verified private backend is available (e.g., disk = "unavailable_disk"),
            //    both owner DELETE and scheduled retention MUST fail closed, increment attempts,
            //    and preserve existing DB rows and object bytes (never pretend deletion succeeded).
            let now = laravel::now().timestamp();
            let overdue = now.checked_sub(5.minutes()).map_err(|_| laravel::abort(500))?;
            let expires_at = now
                .checked_add((90 * 86_400).seconds())
                .map_err(|_| laravel::abort(500))?;
            let legacy_key = format!(
                "feedback-attachments/{workspace_id}/{}/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.png",
                project.id
            );
            fake_disk.put(&legacy_key, sample_png_with_text_metadata()).await?;
            db::table("feedback_attachments")
                .insert(values! {
                    feedback_id: feedback_id,
                    project_id: project.id,
                    workspace_id: workspace_id,
                    disk: "unavailable_disk",
                    storage_path: legacy_key.as_str(),
                    mime_type: "image/png",
                    byte_size: 128i64,
                    width: 4i32,
                    height: 3i32,
                    expires_at: expires_at,
                    deleted_at: now,
                    created_at: overdue,
                    updated_at: now,
                })
                .await?;
            db::table("attachment_deletions")
                .insert(values! {
                    workspace_id: workspace_id,
                    disk: "unavailable_disk",
                    storage_path: legacy_key.as_str(),
                    state: "pending_delete",
                    claim_token: None::<String>,
                    claimed_until: None::<laravel::time::Timestamp>,
                    attempts: 0i32,
                    next_attempt_at: overdue,
                    created_at: overdue,
                    updated_at: overdue,
                })
                .await?;

            // Owner DELETE on unverified disk fails closed with 503 and preserves tombstone + outbox + file.
            app_prod
                .delete(&attachment_path)
                .acting_as(&owner)
                .await
                .assert_status(503);
            app_prod
                .assert_database_has("feedback_attachments", json!({ "feedback_id": feedback_id }))
                .await;
            app_prod
                .assert_database_has(
                    "attachment_deletions",
                    json!({ "storage_path": legacy_key, "attempts": 1 }),
                )
                .await;
            fake_disk.assert_exists(&legacy_key).await;

            // Scheduled retention on unverified disk also fails closed and preserves rows + file.
            db::table("attachment_deletions")
                .filter(col("storage_path").eq(legacy_key.as_str()))
                .update(values! { next_attempt_at: overdue })
                .await?;
            app_prod
                .command("attachments:purge-expired")
                .await
                .assert_successful()
                .assert_error_output_contains("Purged 0 expired attachment(s).");
            app_prod
                .assert_database_has("feedback_attachments", json!({ "feedback_id": feedback_id }))
                .await;
            app_prod
                .assert_database_has(
                    "attachment_deletions",
                    json!({ "storage_path": legacy_key, "state": "pending_delete", "attempts": 2 }),
                )
                .await;
            fake_disk.assert_exists(&legacy_key).await;

            // 2) Synthetic two-root regression in production:
            //    Root A (original replica) holds the object bytes, while Root B (a different or
            //    replaced replica/worker/scheduler container) reports the object missing (NotFound).
            //    Production local cleanup MUST fail closed so Root B never treats NotFound on an
            //    unverified local root as successful deletion; tombstone, outbox, and Root A's
            //    object MUST all survive for retry.
            let replica_a_disk = fake_disk;
            replica_a_disk.assert_exists(&legacy_key).await;

            // Switch the active "local" disk to a distinct local root (Root B) where the object is absent.
            let replica_b_disk = storage::fake("local")?;
            replica_b_disk.assert_missing(&legacy_key).await;
            assert!(
                replica_b_disk
                    .get(&legacy_key)
                    .await
                    .is_err_and(|err| err.is::<laravel::storage::NotFound>()),
                "Root B must report NotFound for the object held in Root A"
            );

            db::table("feedback_attachments")
                .filter(col("feedback_id").eq(feedback_id))
                .update(values! { disk: "local" })
                .await?;
            db::table("attachment_deletions")
                .filter(col("storage_path").eq(legacy_key.as_str()))
                .update(values! { disk: "local", attempts: 0i32, next_attempt_at: overdue })
                .await?;

            // Owner DELETE on Replica B (Root B) MUST fail closed with 503 and preserve tombstone + outbox.
            app_prod
                .delete(&attachment_path)
                .acting_as(&owner)
                .await
                .assert_status(503);
            app_prod
                .assert_database_has("feedback_attachments", json!({ "feedback_id": feedback_id }))
                .await;
            app_prod
                .assert_database_has(
                    "attachment_deletions",
                    json!({ "storage_path": legacy_key, "state": "pending_delete", "attempts": 1 }),
                )
                .await;
            replica_a_disk.assert_exists(&legacy_key).await;
            replica_b_disk.assert_missing(&legacy_key).await;

            // Scheduled retention/outbox purge on Replica B (Root B) MUST also fail closed,
            // increment attempts for retry, and preserve tombstone + outbox + Root A's object.
            db::table("attachment_deletions")
                .filter(col("storage_path").eq(legacy_key.as_str()))
                .update(values! { next_attempt_at: overdue })
                .await?;
            app_prod
                .command("attachments:purge-expired")
                .await
                .assert_successful()
                .assert_error_output_contains("Purged 0 expired attachment(s).");
            app_prod
                .assert_database_has("feedback_attachments", json!({ "feedback_id": feedback_id }))
                .await;
            app_prod
                .assert_database_has(
                    "attachment_deletions",
                    json!({ "storage_path": legacy_key, "state": "pending_delete", "attempts": 2 }),
                )
                .await;
            replica_a_disk.assert_exists(&legacy_key).await;
            replica_b_disk.assert_missing(&legacy_key).await;
            app_prod
                .assert_database_has(
                    "feedbacks",
                    json!({ "id": feedback_id, "message": "Plain bug report in production" }),
                )
                .await;

            // New screenshot intake and reads remain denied in production.
            app_prod
                .post(format!("/api/feedback/{}", project.id))
                .header("origin", ALLOWED_ORIGIN)
                .attach(
                    "screenshot",
                    Attachment::from_data(sample_png_with_text_metadata(), "prod-still-denied.png").mime("image/png"),
                )
                .form([
                    ("message", "Screenshot still denied after cleanup"),
                    ("category", "bug"),
                ])
                .await
                .assert_status(503);
            app_prod
                .get(&attachment_path)
                .acting_as(&owner)
                .await
                .assert_status(503);

            // Clean up rows because this test intentionally omits refresh_database under APP_ENV=production.
            db::table("attachment_deletions")
                .filter(col("workspace_id").eq(workspace_id))
                .delete()
                .await?;
            db::table("feedback_attachments")
                .filter(col("workspace_id").eq(workspace_id))
                .delete()
                .await?;
            db::table("feedbacks")
                .filter(col("project_id").eq(project.id))
                .delete()
                .await?;
            db::table("project_origins")
                .filter(col("project_id").eq(project.id))
                .delete()
                .await?;
            db::table("projects").filter(col("id").eq(project.id)).delete().await?;
            db::table("workspace_memberships")
                .filter(col("workspace_id").eq(workspace_id))
                .delete()
                .await?;
            db::table("workspaces")
                .filter(col("id").eq(workspace_id))
                .delete()
                .await?;
            db::table("users").filter(col("id").eq(owner.id)).delete().await?;

            Ok(())
        })
        .await
}

#[laravel::test]
async fn idempotent_deletion_succeeds_when_object_already_missing_on_verified_storage(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let (workspace_id, project) = workspace_project("att-idempotent-missing", &owner).await?;

    let now = laravel::now().timestamp();
    let overdue = now.checked_sub(5.minutes()).map_err(|_| laravel::abort(500))?;
    let expires_at = now
        .checked_add((90 * 86_400).seconds())
        .map_err(|_| laravel::abort(500))?;

    // Case 1: Scheduled outbox purge on verified non-production storage treats NotFound as idempotent success.
    let purge_feedback_id = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: project.id,
                workspace_id: workspace_id,
                message: "Verified storage missing-object purge",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    let missing_purge_key = format!(
        "feedback-attachments/{workspace_id}/{}/cccccccccccccccccccccccccccccccccccccccc.png",
        project.id
    );
    fake_disk.assert_missing(&missing_purge_key).await;
    db::table("feedback_attachments")
        .insert(values! {
            feedback_id: purge_feedback_id,
            project_id: project.id,
            workspace_id: workspace_id,
            disk: "local",
            storage_path: missing_purge_key.as_str(),
            mime_type: "image/png",
            byte_size: 128i64,
            width: 4i32,
            height: 3i32,
            expires_at: expires_at,
            deleted_at: now,
            created_at: overdue,
            updated_at: now,
        })
        .await?;
    db::table("attachment_deletions")
        .insert(values! {
            workspace_id: workspace_id,
            disk: "local",
            storage_path: missing_purge_key.as_str(),
            state: "pending_delete",
            claim_token: None::<String>,
            claimed_until: None::<laravel::time::Timestamp>,
            attempts: 0i32,
            next_attempt_at: overdue,
            created_at: overdue,
            updated_at: overdue,
        })
        .await?;

    app.command("attachments:purge-expired")
        .await
        .assert_successful()
        .assert_error_output_contains("Purged 1 expired attachment(s).");
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": purge_feedback_id }))
        .await;
    app.assert_database_missing("attachment_deletions", json!({ "storage_path": missing_purge_key }))
        .await;

    // Case 2: Owner DELETE retry on verified non-production storage also treats NotFound as idempotent success.
    let owner_feedback_id = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: project.id,
                workspace_id: workspace_id,
                message: "Verified storage missing-object owner delete",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    let missing_owner_key = format!(
        "feedback-attachments/{workspace_id}/{}/dddddddddddddddddddddddddddddddddddddddd.png",
        project.id
    );
    fake_disk.assert_missing(&missing_owner_key).await;
    db::table("feedback_attachments")
        .insert(values! {
            feedback_id: owner_feedback_id,
            project_id: project.id,
            workspace_id: workspace_id,
            disk: "local",
            storage_path: missing_owner_key.as_str(),
            mime_type: "image/png",
            byte_size: 128i64,
            width: 4i32,
            height: 3i32,
            expires_at: expires_at,
            deleted_at: now,
            created_at: overdue,
            updated_at: now,
        })
        .await?;
    db::table("attachment_deletions")
        .insert(values! {
            workspace_id: workspace_id,
            disk: "local",
            storage_path: missing_owner_key.as_str(),
            state: "pending_delete",
            claim_token: None::<String>,
            claimed_until: None::<laravel::time::Timestamp>,
            attempts: 0i32,
            next_attempt_at: overdue,
            created_at: overdue,
            updated_at: overdue,
        })
        .await?;

    let owner_attachment_path = format!(
        "/w/att-idempotent-missing/projects/{}/feedback/{owner_feedback_id}/attachment",
        project.id
    );
    app.delete(&owner_attachment_path)
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": owner_feedback_id }))
        .await;
    app.assert_database_missing("attachment_deletions", json!({ "storage_path": missing_owner_key }))
        .await;

    Ok(())
}

#[laravel::test]
async fn restricted_public_widget_postgres_role_enforces_attachment_upload_rls(
    app: Application,
) -> laravel::Result<()> {
    let connection = db::default_connection()?;
    if connection.driver() != laravel::db::Driver::Postgres {
        return Ok(());
    }

    let fake_disk = storage::fake("local")?;
    let north_owner = User::factory().create().await?;
    let south_owner = User::factory().create().await?;
    let (_north_ws, north_project) = workspace_project("rls-att-pub", &north_owner).await?;
    let (south_ws, _south_project) = workspace_project("rls-att-pub-other", &south_owner).await?;

    // Seed an outbox row belonging to another workspace and a quarantined ambiguous row
    // before switching to the restricted role.
    let now = laravel::now().timestamp();
    let other_outbox_path = "feedback-attachments/other/1/protected.png";
    let quarantined_path = "legacy/quarantined-pub.png";
    db::table("attachment_deletions")
        .insert(values! {
            workspace_id: south_ws,
            disk: "local",
            storage_path: other_outbox_path,
            state: "pending_delete",
            claim_token: None::<String>,
            claimed_until: None::<laravel::time::Timestamp>,
            attempts: 0i32,
            next_attempt_at: now,
            created_at: now,
            updated_at: now,
        })
        .await?;
    db::table("attachment_deletions")
        .insert(values! {
            workspace_id: None::<i64>,
            disk: "local",
            storage_path: quarantined_path,
            state: "quarantined",
            claim_token: None::<String>,
            claimed_until: None::<laravel::time::Timestamp>,
            attempts: 0i32,
            next_attempt_at: now,
            created_at: now,
            updated_at: now,
        })
        .await?;

    connection
        .query(include_str!("fixtures/public_widget_role.sql"))
        .unprepared()
        .await?;
    assert_eq!(
        connection
            .query("SELECT current_user::text")
            .scalar::<String>()
            .await?
            .as_deref(),
        Some("feedback_public_widget_test")
    );

    app.post(format!("/api/feedback/{}", north_project.id))
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "rls.png").mime("image/png"),
        )
        .form([("message", "RLS widget screenshot"), ("category", "bug")])
        .await
        .assert_created();

    assert_eq!(
        db::table("feedback_attachments").count().await?,
        0,
        "unscoped read from feedback_attachments must see 0 rows under RLS"
    );
    assert_eq!(
        db::table("attachment_deletions").count().await?,
        0,
        "unscoped read from attachment_deletions must see 0 rows under public widget RLS"
    );
    assert_eq!(
        db::table("attachment_deletions")
            .filter(col("storage_path").eq(other_outbox_path))
            .delete()
            .await?,
        0,
        "public widget role must not delete another workspace's outbox row"
    );
    assert_eq!(
        db::table("attachment_deletions")
            .filter(col("storage_path").eq(quarantined_path))
            .delete()
            .await?,
        0,
        "public widget role must not delete a quarantined outbox row"
    );
    // Public widget role has no UPDATE grant on attachment_deletions at all.
    assert!(
        db::table("attachment_deletions")
            .filter(col("storage_path").eq(other_outbox_path))
            .update(values! { attempts: 99i32 })
            .await
            .is_err()
    );

    connection.query("RESET ROLE").unprepared().await?;
    let feedback_id = latest_feedback_id(north_project.id).await?;
    let key = attachment_storage_key(feedback_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    fake_disk.assert_exists(&key).await;
    // Only the other workspace's protected outbox row and quarantined row remain.
    app.assert_database_has("attachment_deletions", json!({ "storage_path": other_outbox_path }))
        .await;
    app.assert_database_has(
        "attachment_deletions",
        json!({ "storage_path": quarantined_path, "state": "quarantined" }),
    )
    .await;
    app.assert_database_missing("attachment_deletions", json!({ "storage_path": key }))
        .await;

    Ok(())
}

#[laravel::test]
async fn restricted_private_http_postgres_role_enforces_attachment_tenant_isolation(
    app: Application,
) -> laravel::Result<()> {
    let connection = db::default_connection()?;
    if connection.driver() != laravel::db::Driver::Postgres {
        return Ok(());
    }

    let fake_disk = storage::fake("local")?;
    let north_owner = User::factory().create().await?;
    let south_owner = User::factory().create().await?;
    let (_north_ws, north_project) = workspace_project("rls-att-north", &north_owner).await?;
    let (south_ws, _south_project) = workspace_project("rls-att-south", &south_owner).await?;

    app.post(format!("/api/feedback/{}", north_project.id))
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_text_metadata(), "rls.png").mime("image/png"),
        )
        .form([("message", "RLS private screenshot"), ("category", "bug")])
        .await
        .assert_created();

    let feedback_id = latest_feedback_id(north_project.id).await?;
    let key = attachment_storage_key(feedback_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    fake_disk.assert_exists(&key).await;

    let now = laravel::now().timestamp();
    let south_outbox_path = "feedback-attachments/south/1/isolated.png";
    let quarantined_path = "legacy/quarantined-priv.png";
    db::table("attachment_deletions")
        .insert(values! {
            workspace_id: south_ws,
            disk: "local",
            storage_path: south_outbox_path,
            state: "pending_delete",
            claim_token: None::<String>,
            claimed_until: None::<laravel::time::Timestamp>,
            attempts: 0i32,
            next_attempt_at: now,
            created_at: now,
            updated_at: now,
        })
        .await?;
    db::table("attachment_deletions")
        .insert(values! {
            workspace_id: None::<i64>,
            disk: "local",
            storage_path: quarantined_path,
            state: "quarantined",
            claim_token: None::<String>,
            claimed_until: None::<laravel::time::Timestamp>,
            attempts: 0i32,
            next_attempt_at: now,
            created_at: now,
            updated_at: now,
        })
        .await?;

    connection
        .query(include_str!("fixtures/private_http_role.sql"))
        .unprepared()
        .await?;
    assert_eq!(
        connection
            .query("SELECT current_user::text")
            .scalar::<String>()
            .await?
            .as_deref(),
        Some("feedback_private_http_test")
    );
    assert_eq!(
        db::table("feedback_attachments").count().await?,
        0,
        "unscoped read from feedback_attachments must see 0 rows under private HTTP RLS"
    );
    assert_eq!(
        db::table("attachment_deletions").count().await?,
        0,
        "unscoped read from attachment_deletions must see 0 rows under private HTTP RLS"
    );
    assert_eq!(
        db::table("attachment_deletions")
            .filter(col("storage_path").eq(quarantined_path))
            .delete()
            .await?,
        0,
        "private HTTP role must not delete a quarantined outbox row"
    );
    // Private HTTP role cannot UPDATE claim/state columns on attachment_deletions (column-level least privilege).
    assert!(
        db::table("attachment_deletions")
            .update(values! { state: "claimed" })
            .await
            .is_err()
    );

    let north_attachment_url = format!(
        "/w/rls-att-north/projects/{}/feedback/{feedback_id}/attachment",
        north_project.id
    );
    let south_cross_url = format!(
        "/w/rls-att-south/projects/{}/feedback/{feedback_id}/attachment",
        north_project.id
    );

    // Cross-tenant GET and DELETE are denied under restricted RLS role.
    app.get(&north_attachment_url)
        .acting_as(&south_owner)
        .await
        .assert_not_found();
    app.get(&south_cross_url)
        .acting_as(&south_owner)
        .await
        .assert_not_found();
    app.delete(&south_cross_url)
        .acting_as(&south_owner)
        .await
        .assert_not_found();
    fake_disk.assert_exists(&key).await;

    // Owning workspace member can view and delete under restricted RLS role.
    app.get(&north_attachment_url)
        .acting_as(&north_owner)
        .await
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("cache-control", "private, no-store");
    app.delete(&north_attachment_url)
        .acting_as(&north_owner)
        .await
        .assert_redirect();

    connection.query("RESET ROLE").unprepared().await?;
    fake_disk.assert_missing(&key).await;
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": feedback_id }))
        .await;
    app.assert_database_has("attachment_deletions", json!({ "storage_path": south_outbox_path }))
        .await;
    app.assert_database_has(
        "attachment_deletions",
        json!({ "storage_path": quarantined_path, "state": "quarantined" }),
    )
    .await;
    app.assert_database_has(
        "feedbacks",
        json!({ "id": feedback_id, "message": "RLS private screenshot" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn quarantined_outbox_rows_are_preserved_never_reclaimed_and_enforce_db_invariants(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    let now = laravel::now().timestamp();
    let overdue = now.checked_sub(10.minutes()).map_err(|_| laravel::abort(500))?;
    let quarantined_path = "unscoped/ambiguous-legacy-object.png";
    fake_disk.put(quarantined_path, sample_png_with_text_metadata()).await?;

    db::table("attachment_deletions")
        .insert(values! {
            workspace_id: None::<i64>,
            disk: "local",
            storage_path: quarantined_path,
            state: "quarantined",
            claim_token: None::<String>,
            claimed_until: None::<laravel::time::Timestamp>,
            attempts: 0i32,
            next_attempt_at: overdue,
            created_at: overdue,
            updated_at: overdue,
        })
        .await?;

    // Scheduled purge MUST leave quarantined rows and their underlying objects untouched.
    app.command("attachments:purge-expired").await.assert_successful();
    fake_disk.assert_exists(quarantined_path).await;
    app.assert_database_has(
        "attachment_deletions",
        json!({ "storage_path": quarantined_path, "state": "quarantined" }),
    )
    .await;

    // DB-level invariant MUST reject:
    // 1) non-quarantined row without workspace_id,
    // 2) quarantined row with a non-null workspace_id,
    // 3) unknown state value.
    assert!(
        db::table("attachment_deletions")
            .insert(values! {
                workspace_id: None::<i64>,
                disk: "local",
                storage_path: "feedback-attachments/1/1/missing-ws.png",
                state: "pending_delete",
                claim_token: None::<String>,
                claimed_until: None::<laravel::time::Timestamp>,
                attempts: 0i32,
                next_attempt_at: now,
                created_at: now,
                updated_at: now,
            })
            .await
            .is_err()
    );
    assert!(
        db::table("attachment_deletions")
            .insert(values! {
                workspace_id: 1i64,
                disk: "local",
                storage_path: "unscoped/quarantined-with-ws.png",
                state: "quarantined",
                claim_token: None::<String>,
                claimed_until: None::<laravel::time::Timestamp>,
                attempts: 0i32,
                next_attempt_at: now,
                created_at: now,
                updated_at: now,
            })
            .await
            .is_err()
    );
    assert!(
        db::table("attachment_deletions")
            .insert(values! {
                workspace_id: 1i64,
                disk: "local",
                storage_path: "feedback-attachments/1/1/invalid-state.png",
                state: "unknown_state",
                claim_token: None::<String>,
                claimed_until: None::<laravel::time::Timestamp>,
                attempts: 0i32,
                next_attempt_at: now,
                created_at: now,
                updated_at: now,
            })
            .await
            .is_err()
    );

    Ok(())
}

fn database_queue_app() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

#[tokio::test]
async fn workspace_delete_enqueues_outbox_in_one_query_and_drains_asynchronously_via_queue() -> laravel::Result<()> {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    let app = database_queue_app();
    app.scope(async || {
        let fake_disk = storage::fake("local")?;
        let owner = User::factory().create().await?;
        let (workspace_id, project) = workspace_project("att-async-100", &owner).await?;
        let now = laravel::now().timestamp();
        let expires_at = now
            .checked_add((90 * 86_400).seconds())
            .map_err(|_| laravel::abort(500))?;

        let total_screenshots = 100usize;
        let mut keys = Vec::with_capacity(total_screenshots);
        for index in 0..total_screenshots {
            let feedback_id = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: project.id,
                        workspace_id: workspace_id,
                        message: format!("Async delete screenshot {index}"),
                        category: "bug",
                        status: "new",
                    },
                    "id",
                )
                .await?;
            let key = format!("feedback-attachments/{workspace_id}/{}/shot-{index:03}.png", project.id);
            fake_disk.put(&key, sample_png_with_text_metadata()).await?;
            db::table("feedback_attachments")
                .insert(values! {
                    feedback_id: feedback_id,
                    project_id: project.id,
                    workspace_id: workspace_id,
                    disk: "local",
                    storage_path: key.as_str(),
                    mime_type: "image/png",
                    byte_size: 128i64,
                    width: 4i32,
                    height: 3i32,
                    expires_at: expires_at,
                    created_at: now,
                    updated_at: now,
                })
                .await?;
            keys.push(key);
        }

        // Pre-insert one duplicate outbox row to prove ON CONFLICT (storage_path) DO NOTHING
        // handles pre-existing tombstones cleanly without failing the set-based insert.
        db::table("attachment_deletions")
            .insert(values! {
                workspace_id: workspace_id,
                disk: "local",
                storage_path: keys[0].as_str(),
                state: "pending_delete",
                claim_token: None::<String>,
                claimed_until: None::<laravel::time::Timestamp>,
                attempts: 0i32,
                next_attempt_at: now,
                created_at: now,
                updated_at: now,
            })
            .await?;

        let recording = Arc::new(AtomicBool::new(true));
        let outbox_inserts = Arc::new(AtomicUsize::new(0));
        let outbox_selects = Arc::new(AtomicUsize::new(0));
        let total_sql_queries = Arc::new(AtomicUsize::new(0));

        {
            let recording = Arc::clone(&recording);
            let outbox_inserts = Arc::clone(&outbox_inserts);
            let outbox_selects = Arc::clone(&outbox_selects);
            let total_sql_queries = Arc::clone(&total_sql_queries);
            db::listen(move |info| {
                if !recording.load(Ordering::SeqCst) {
                    return;
                }
                total_sql_queries.fetch_add(1, Ordering::SeqCst);
                let sql = info.sql.to_ascii_lowercase();
                if sql.contains("attachment_deletions") {
                    if sql.trim_start().starts_with("insert") {
                        outbox_inserts.fetch_add(1, Ordering::SeqCst);
                    } else if sql.trim_start().starts_with("select") {
                        outbox_selects.fetch_add(1, Ordering::SeqCst);
                    }
                }
            });
        }

        let started = Instant::now();
        app.post("/w/att-async-100/settings/delete")
            .acting_as(&owner)
            .json(json!({ "password": "password" }))
            .await
            .assert_ok()
            .assert_json(json!({ "redirect": "/workspaces" }));
        let http_elapsed = started.elapsed();
        recording.store(false, Ordering::SeqCst);

        // Regression guard: workspace deletion must use one set-based INSERT into attachment_deletions
        // (O(1) queries inside the FOR UPDATE lock), never per-row SELECT EXISTS + INSERT loops.
        assert_eq!(
            outbox_inserts.load(Ordering::SeqCst),
            1,
            "expected exactly 1 set-based INSERT into attachment_deletions for 100 screenshots"
        );
        assert_eq!(
            outbox_selects.load(Ordering::SeqCst),
            0,
            "expected 0 SELECT queries on attachment_deletions during HTTP workspace delete"
        );
        let total_queries = total_sql_queries.load(Ordering::SeqCst);
        assert!(
            total_queries < 40,
            "expected O(1) SQL queries during 100-screenshot workspace delete, got {total_queries}"
        );
        eprintln!(
            "[bench] 100-screenshot HTTP delete: {http_elapsed:?}, total_sql={total_queries}, outbox_inserts={}",
            outbox_inserts.load(Ordering::SeqCst)
        );

        // Workspace cascaded, all 100 outbox rows committed, and ZERO storage calls ran on the HTTP path.
        app.assert_database_missing("workspaces", json!({ "id": workspace_id }))
            .await;
        assert_eq!(
            db::table("attachment_deletions")
                .filter(col("workspace_id").eq(workspace_id))
                .count()
                .await?,
            u64::try_from(total_screenshots).map_err(|_| laravel::abort(500))?
        );
        assert_eq!(db::table("jobs").count().await?, 1);
        for key in &keys {
            fake_disk.assert_exists(key).await;
        }

        // Running the background worker drains all 100 objects and clears attachment_deletions.
        tokio::time::timeout(
            Duration::from_secs(30),
            app.command("queue:work database --stop-when-empty"),
        )
        .await
        .map_err(|_| laravel::abort(500))?
        .assert_successful();

        for key in &keys {
            fake_disk.assert_missing(key).await;
        }
        assert_eq!(
            db::table("attachment_deletions")
                .filter(col("workspace_id").eq(workspace_id))
                .count()
                .await?,
            0
        );

        Ok(())
    })
    .await
}

#[tokio::test]
async fn workspace_delete_succeeds_when_queue_dispatch_fails_and_recovers_via_purge_command() -> laravel::Result<()> {
    let app = database_queue_app();
    app.scope(async || {
        let fake_disk = storage::fake("local")?;
        let owner = User::factory().create().await?;
        let (workspace_id, project) = workspace_project("att-dispatch-fail", &owner).await?;
        let now = laravel::now().timestamp();
        let expires_at = now
            .checked_add((90 * 86_400).seconds())
            .map_err(|_| laravel::abort(500))?;

        let mut keys = Vec::new();
        for index in 0..5usize {
            let feedback_id = db::table("feedbacks")
                .insert_get_id(
                    values! {
                        project_id: project.id,
                        workspace_id: workspace_id,
                        message: format!("Dispatch fail screenshot {index}"),
                        category: "bug",
                        status: "new",
                    },
                    "id",
                )
                .await?;
            let key = format!("feedback-attachments/{workspace_id}/{}/fail-{index}.png", project.id);
            fake_disk.put(&key, sample_png_with_text_metadata()).await?;
            db::table("feedback_attachments")
                .insert(values! {
                    feedback_id: feedback_id,
                    project_id: project.id,
                    workspace_id: workspace_id,
                    disk: "local",
                    storage_path: key.as_str(),
                    mime_type: "image/png",
                    byte_size: 128i64,
                    width: 4i32,
                    height: 3i32,
                    expires_at: expires_at,
                    created_at: now,
                    updated_at: now,
                })
                .await?;
            keys.push(key);
        }

        // Break the database queue table so background job dispatch fails after commit.
        laravel::db::query!("DROP TABLE jobs").statement().await?;

        // Committed workspace deletion MUST succeed even when queue dispatch fails.
        app.post("/w/att-dispatch-fail/settings/delete")
            .acting_as(&owner)
            .json(json!({ "password": "password" }))
            .await
            .assert_ok()
            .assert_json(json!({ "redirect": "/workspaces" }));

        app.assert_database_missing("workspaces", json!({ "id": workspace_id }))
            .await;
        assert_eq!(
            db::table("attachment_deletions")
                .filter(col("workspace_id").eq(workspace_id))
                .count()
                .await?,
            5
        );
        for key in &keys {
            fake_disk.assert_exists(key).await;
        }

        // Hourly scheduled purge reconciles all committed outbox rows.
        app.command("attachments:purge-expired").await.assert_successful();
        for key in &keys {
            fake_disk.assert_missing(key).await;
        }
        assert_eq!(
            db::table("attachment_deletions")
                .filter(col("workspace_id").eq(workspace_id))
                .count()
                .await?,
            0
        );

        Ok(())
    })
    .await
}

#[laravel::test]
async fn batch_purge_uses_bulk_db_deletes_for_outbox_and_expired_attachments(app: Application) -> laravel::Result<()> {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Instant;

    let fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let (workspace_id, project) = workspace_project("att-bulk-purge", &owner).await?;
    let now = laravel::now().timestamp();
    let expired_at = now.checked_sub(86_400.seconds()).map_err(|_| laravel::abort(500))?;
    let future_at = now.checked_add(86_400.seconds()).map_err(|_| laravel::abort(500))?;

    let batch_size = 100usize;
    let mut all_keys = Vec::with_capacity(batch_size * 2);

    // 100 due outbox rows with tombstoned feedback_attachments rows.
    for index in 0..batch_size {
        let feedback_id = db::table("feedbacks")
            .insert_get_id(
                values! {
                    project_id: project.id,
                    workspace_id: workspace_id,
                    message: format!("Outbox tombstone {index}"),
                    category: "bug",
                    status: "new",
                },
                "id",
            )
            .await?;
        let key = format!(
            "feedback-attachments/{workspace_id}/{}/outbox-{index:03}.png",
            project.id
        );
        fake_disk.put(&key, sample_png_with_text_metadata()).await?;
        db::table("feedback_attachments")
            .insert(values! {
                feedback_id: feedback_id,
                project_id: project.id,
                workspace_id: workspace_id,
                disk: "local",
                storage_path: key.as_str(),
                mime_type: "image/png",
                byte_size: 128i64,
                width: 4i32,
                height: 3i32,
                expires_at: future_at,
                deleted_at: Some(expired_at),
                created_at: expired_at,
                updated_at: expired_at,
            })
            .await?;
        db::table("attachment_deletions")
            .insert(values! {
                workspace_id: workspace_id,
                disk: "local",
                storage_path: key.as_str(),
                state: "pending_delete",
                claim_token: None::<String>,
                claimed_until: None::<laravel::time::Timestamp>,
                attempts: 0i32,
                next_attempt_at: expired_at,
                created_at: expired_at,
                updated_at: expired_at,
            })
            .await?;
        all_keys.push(key);
    }

    // 100 expired active feedback_attachments rows.
    for index in 0..batch_size {
        let feedback_id = db::table("feedbacks")
            .insert_get_id(
                values! {
                    project_id: project.id,
                    workspace_id: workspace_id,
                    message: format!("Expired active {index}"),
                    category: "bug",
                    status: "new",
                },
                "id",
            )
            .await?;
        let key = format!(
            "feedback-attachments/{workspace_id}/{}/expired-{index:03}.png",
            project.id
        );
        fake_disk.put(&key, sample_png_with_text_metadata()).await?;
        db::table("feedback_attachments")
            .insert(values! {
                feedback_id: feedback_id,
                project_id: project.id,
                workspace_id: workspace_id,
                disk: "local",
                storage_path: key.as_str(),
                mime_type: "image/png",
                byte_size: 128i64,
                width: 4i32,
                height: 3i32,
                expires_at: expired_at,
                created_at: expired_at,
                updated_at: expired_at,
            })
            .await?;
        all_keys.push(key);
    }

    let recording = Arc::new(AtomicBool::new(true));
    let outbox_deletes = Arc::new(AtomicUsize::new(0));
    let attachment_deletes = Arc::new(AtomicUsize::new(0));
    {
        let recording = Arc::clone(&recording);
        let outbox_deletes = Arc::clone(&outbox_deletes);
        let attachment_deletes = Arc::clone(&attachment_deletes);
        db::listen(move |info| {
            if !recording.load(Ordering::SeqCst) {
                return;
            }
            let sql = info.sql.to_ascii_lowercase();
            if sql.trim_start().starts_with("delete") {
                if sql.contains("attachment_deletions") {
                    outbox_deletes.fetch_add(1, Ordering::SeqCst);
                } else if sql.contains("feedback_attachments") {
                    attachment_deletes.fetch_add(1, Ordering::SeqCst);
                }
            }
        });
    }

    let started = Instant::now();
    app.command("attachments:purge-expired")
        .await
        .assert_successful()
        .assert_error_output_contains("Purged 200 expired attachment(s).");
    let purge_elapsed = started.elapsed();
    recording.store(false, Ordering::SeqCst);

    // Regression guard: each 100-row batch must issue 1 bulk DELETE per table, never per-row DELETE loops.
    assert_eq!(
        outbox_deletes.load(Ordering::SeqCst),
        1,
        "expected 1 bulk DELETE on attachment_deletions for 100-row batch"
    );
    assert_eq!(
        attachment_deletes.load(Ordering::SeqCst),
        2,
        "expected 2 bulk DELETEs on feedback_attachments (1 for outbox tombstones + 1 for expired active batch)"
    );
    eprintln!(
        "[bench] 200-attachment purge-expired: {purge_elapsed:?}, outbox_deletes={}, attachment_deletes={}",
        outbox_deletes.load(Ordering::SeqCst),
        attachment_deletes.load(Ordering::SeqCst)
    );

    for key in &all_keys {
        fake_disk.assert_missing(key).await;
    }
    assert_eq!(db::table("attachment_deletions").count().await?, 0);
    assert_eq!(db::table("feedback_attachments").count().await?, 0);

    Ok(())
}
