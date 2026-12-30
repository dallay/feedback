use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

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
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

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
    app.delete(&attachment_path).acting_as(&owner).await.assert_status(503);

    // Tombstoned attachment is immediately hidden from GET and Feedback/Show while queued for retry.
    app.get(&attachment_path).acting_as(&owner).await.assert_not_found();
    app.get(format!(
        "/w/att-del-fail/projects/{}/feedback/{feedback_id}",
        project.id
    ))
    .acting_as(&owner)
    .await
    .assert_ok()
    .assert_inertia()
    .component("Feedback/Show")
    .equals("attachment", serde_json::Value::Null);
    app.assert_database_has("attachment_deletions", json!({ "storage_path": key }))
        .await;
    fake_disk.assert_exists(&key).await;

    // Restore disk availability and advance past backoff window; scheduled recovery cleans object + tombstone + outbox.
    db::table("attachment_deletions")
        .filter(col("storage_path").eq(key.as_str()))
        .update(values! { disk: "local" })
        .await?;
    app.travel(5.minutes());

    app.command("attachments:purge-expired").await.assert_successful();

    fake_disk.assert_missing(&key).await;
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": feedback_id }))
        .await;
    app.assert_database_missing("attachment_deletions", json!({ "storage_path": key }))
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
            disk: "local",
            storage_path: orphan_key,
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

#[derive(Default)]
struct DisposableS3State {
    objects: HashMap<String, Vec<u8>>,
    put_acls: Vec<Option<String>>,
    authenticated_puts: usize,
    anonymous_denials: usize,
}

async fn start_disposable_private_s3_server() -> (String, Arc<Mutex<DisposableS3State>>) {
    let listener = match TcpListener::bind("127.0.0.1:0").await {
        Ok(listener) => listener,
        Err(error) => unreachable!("failed to bind disposable S3 listener: {error}"),
    };
    let addr = match listener.local_addr() {
        Ok(addr) => addr,
        Err(error) => unreachable!("failed to read listener addr: {error}"),
    };
    let state = Arc::new(Mutex::new(DisposableS3State::default()));
    let server_state = Arc::clone(&state);

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let state = Arc::clone(&server_state);
            tokio::spawn(async move {
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let mut header_end = None;
                let mut content_length = 0usize;

                loop {
                    let Ok(n) = stream.read(&mut buf).await else {
                        return;
                    };
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    if header_end.is_none()
                        && let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        header_end = Some(pos + 4);
                        let headers_str = String::from_utf8_lossy(&raw[..pos]);
                        for line in headers_str.lines() {
                            if let Some((k, v)) = line.split_once(':')
                                && k.trim().eq_ignore_ascii_case("content-length")
                            {
                                content_length = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    if let Some(end) = header_end
                        && raw.len() >= end + content_length
                    {
                        break;
                    }
                }

                let Some(end) = header_end else {
                    return;
                };
                let head = String::from_utf8_lossy(&raw[..end - 4]);
                let mut lines = head.lines();
                let Some(request_line) = lines.next() else {
                    return;
                };
                let parts: Vec<&str> = request_line.split_whitespace().collect();
                if parts.len() < 2 {
                    return;
                }
                let method = parts[0];
                let path = parts[1].split('?').next().unwrap_or(parts[1]).to_owned();

                let mut auth_header = None::<String>;
                let mut acl_header = None::<String>;
                for line in lines {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("authorization") {
                            auth_header = Some(v.trim().to_owned());
                        } else if k.trim().eq_ignore_ascii_case("x-amz-acl") {
                            acl_header = Some(v.trim().to_owned());
                        }
                    }
                }

                let is_sigv4 = auth_header
                    .as_deref()
                    .is_some_and(|h| h.starts_with("AWS4-HMAC-SHA256 "));
                if !is_sigv4 {
                    if let Ok(mut guard) = state.lock() {
                        guard.anonymous_denials += 1;
                    }
                    let body = b"<Error><Code>AccessDenied</Code><Message>Anonymous access denied</Message></Error>";
                    let resp = format!(
                        "HTTP/1.1 403 Forbidden\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                    let _ = stream.write_all(body).await;
                    return;
                }

                let body = raw[end..].to_vec();
                match method {
                    "PUT" => {
                        if let Ok(mut guard) = state.lock() {
                            guard.authenticated_puts += 1;
                            guard.put_acls.push(acl_header);
                            guard.objects.insert(path, body);
                        }
                        let resp = "HTTP/1.1 200 OK\r\nETag: \"disposable-etag\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                        let _ = stream.write_all(resp.as_bytes()).await;
                    }
                    "GET" => {
                        let found = state.lock().ok().and_then(|guard| guard.objects.get(&path).cloned());
                        if let Some(bytes) = found {
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nETag: \"disposable-etag\"\r\nConnection: close\r\n\r\n",
                                bytes.len()
                            );
                            let _ = stream.write_all(resp.as_bytes()).await;
                            let _ = stream.write_all(&bytes).await;
                        } else {
                            let err_body = b"<Error><Code>NoSuchKey</Code></Error>";
                            let resp = format!(
                                "HTTP/1.1 404 Not Found\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                err_body.len()
                            );
                            let _ = stream.write_all(resp.as_bytes()).await;
                            let _ = stream.write_all(err_body).await;
                        }
                    }
                    "DELETE" => {
                        if let Ok(mut guard) = state.lock() {
                            guard.objects.remove(&path);
                        }
                        let resp = "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                        let _ = stream.write_all(resp.as_bytes()).await;
                    }
                    _ => {
                        let resp = "HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                        let _ = stream.write_all(resp.as_bytes()).await;
                    }
                }
            });
        }
    });

    (format!("http://{addr}"), state)
}

#[tokio::test]
async fn disposable_s3_compatible_storage_enforces_private_acl_and_denies_anonymous_access() -> laravel::Result<()> {
    let (s3_endpoint, s3_state) = start_disposable_private_s3_server().await;

    let app = app::testing::configure()
        .with_envs([
            ("FEEDBACK_ATTACHMENTS_DISK", "s3"),
            ("FEEDBACK_ATTACHMENTS_VISIBILITY", "private"),
            ("AWS_BUCKET", "disposable-private-bucket"),
            ("AWS_DEFAULT_REGION", "us-east-1"),
            ("AWS_ENDPOINT", s3_endpoint.as_str()),
            ("AWS_USE_PATH_STYLE_ENDPOINT", "true"),
            ("AWS_ACCESS_KEY_ID", "test-access-key"),
            ("AWS_SECRET_ACCESS_KEY", "test-secret-key"),
        ])
        .create();

    app.scope(async || {
        let owner = User::factory().create().await?;
        let (_workspace_id, project) = workspace_project("att-s3-priv", &owner).await?;

        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", ALLOWED_ORIGIN)
            .attach(
                "screenshot",
                Attachment::from_data(sample_png_with_text_metadata(), "s3-bug.png").mime("image/png"),
            )
            .form([("message", "S3 private screenshot"), ("category", "bug")])
            .await
            .assert_created();

        let feedback_id = latest_feedback_id(project.id).await?;
        let key = attachment_storage_key(feedback_id)
            .await?
            .ok_or_else(|| laravel::abort(500))?;

        // 1. Verify S3 PUT used SigV4 and never requested a public ACL.
        if let Ok(guard) = s3_state.lock() {
            assert_eq!(guard.authenticated_puts, 1);
            assert!(
                guard
                    .put_acls
                    .iter()
                    .all(|acl| acl.is_none() || acl.as_deref() == Some("private")),
                "S3 upload must never request a public ACL"
            );
        }

        // 2. Direct anonymous HTTP GET to the disposable S3 bucket URL must be denied with 403.
        let direct_url = format!("{s3_endpoint}/disposable-private-bucket/{key}");
        let anon_response = reqwest::get(&direct_url).await.map_err(|_| laravel::abort(500))?;
        assert_eq!(anon_response.status(), reqwest::StatusCode::FORBIDDEN);
        if let Ok(guard) = s3_state.lock() {
            assert!(guard.anonymous_denials >= 1);
        }

        // 3. Authenticated workspace owner receives the screenshot through the private app route.
        let attachment_path = format!(
            "/w/att-s3-priv/projects/{}/feedback/{feedback_id}/attachment",
            project.id
        );
        app.get(&attachment_path)
            .acting_as(&owner)
            .await
            .assert_ok()
            .assert_header("content-type", "image/png")
            .assert_header("cache-control", "private, no-store")
            .assert_header("x-content-type-options", "nosniff");

        // 4. Owner deletion removes the object from the disposable S3 server.
        app.delete(&attachment_path).acting_as(&owner).await.assert_redirect();
        if let Ok(guard) = s3_state.lock() {
            assert!(guard.objects.is_empty());
        }
        app.get(&attachment_path).acting_as(&owner).await.assert_not_found();

        Ok(())
    })
    .await
}

#[tokio::test]
async fn s3_disk_with_public_url_or_unsupported_visibility_fails_closed() -> laravel::Result<()> {
    let (s3_endpoint, s3_state) = start_disposable_private_s3_server().await;

    let app_public_url = app::testing::configure()
        .with_envs([
            ("FEEDBACK_ATTACHMENTS_DISK", "s3"),
            ("FEEDBACK_ATTACHMENTS_VISIBILITY", "private"),
            ("AWS_BUCKET", "disposable-public-bucket"),
            ("AWS_DEFAULT_REGION", "us-east-1"),
            ("AWS_ENDPOINT", s3_endpoint.as_str()),
            ("AWS_USE_PATH_STYLE_ENDPOINT", "true"),
            ("AWS_URL", "https://cdn.example.test"),
            ("AWS_ACCESS_KEY_ID", "test-access-key"),
            ("AWS_SECRET_ACCESS_KEY", "test-secret-key"),
        ])
        .create();

    app_public_url
        .scope(async || {
            let owner = User::factory().create().await?;
            let (_workspace_id, project) = workspace_project("att-s3-pub-fail", &owner).await?;

            app_public_url
                .post(format!("/api/feedback/{}", project.id))
                .header("origin", ALLOWED_ORIGIN)
                .attach(
                    "screenshot",
                    Attachment::from_data(sample_png_with_text_metadata(), "fail.png").mime("image/png"),
                )
                .form([("message", "Must fail closed"), ("category", "bug")])
                .await
                .assert_status(500);

            assert_eq!(db::table("feedback_attachments").count().await?, 0);
            Ok::<(), laravel::Error>(())
        })
        .await?;

    if let Ok(guard) = s3_state.lock() {
        assert_eq!(guard.authenticated_puts, 0);
    }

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
    let (_north_ws, north_project) = workspace_project("rls-att-pub", &north_owner).await?;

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

    connection.query("RESET ROLE").unprepared().await?;
    let feedback_id = latest_feedback_id(north_project.id).await?;
    let key = attachment_storage_key(feedback_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    fake_disk.assert_exists(&key).await;
    assert_eq!(db::table("attachment_deletions").count().await?, 0);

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
    let (_south_ws, _south_project) = workspace_project("rls-att-south", &south_owner).await?;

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
    app.assert_database_has(
        "feedbacks",
        json!({ "id": feedback_id, "message": "RLS private screenshot" }),
    )
    .await;

    Ok(())
}
