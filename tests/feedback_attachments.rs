use app::feedback::domain::screenshot::MAX_SCREENSHOT_BYTES;
use app::models::{Feedback, FeedbackAttachment, Project, ProjectOrigin, User};
use laravel::db::{self, col, values};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

fn push_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    let len = u32::try_from(data.len()).unwrap_or(0);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&[0u8; 4]);
}

fn sample_png_with_exif() -> Vec<u8> {
    let mut png = Vec::new();
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&4u32.to_be_bytes());
    ihdr.extend_from_slice(&5u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"eXIf", b"Exif\x00\x00SECRET-GPS-COORDS");
    push_png_chunk(&mut png, b"tEXt", b"Comment\x00PrivateComment");
    push_png_chunk(
        &mut png,
        b"IDAT",
        &[0x78, 0x9C, 0x63, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01],
    );
    push_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn sample_jpeg_with_exif() -> Vec<u8> {
    let mut jpeg = Vec::new();
    jpeg.extend_from_slice(&[0xFF, 0xD8]);
    jpeg.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00]);
    let exif = b"Exif\x00\x00CAMERA-SERIAL";
    jpeg.extend_from_slice(&[0xFF, 0xE1]);
    let exif_len = u16::try_from(exif.len() + 2).unwrap_or(2);
    jpeg.extend_from_slice(&exif_len.to_be_bytes());
    jpeg.extend_from_slice(exif);
    jpeg.extend_from_slice(&[
        0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x04, 0x00, 0x06, 0x01, 0x01, 0x11, 0x00,
    ]);
    jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
    jpeg.extend_from_slice(&[0xAA, 0xFF, 0x00, 0xBB]);
    jpeg.extend_from_slice(&[0xFF, 0xD9]);
    jpeg
}

fn sample_webp_with_exif() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"VP8X");
    body.extend_from_slice(&10u32.to_le_bytes());
    body.extend_from_slice(&[0x08, 0, 0, 0, 7, 0, 0, 9, 0, 0]);
    body.extend_from_slice(b"VP8L");
    body.extend_from_slice(&5u32.to_le_bytes());
    let bits = 7u32 | (9u32 << 14);
    body.push(0x2F);
    body.extend_from_slice(&bits.to_le_bytes());
    body.push(0);
    let exif = b"Exif\x00\x00SECRET-WEBP";
    body.extend_from_slice(b"EXIF");
    let exif_len = u32::try_from(exif.len()).unwrap_or(0);
    body.extend_from_slice(&exif_len.to_le_bytes());
    body.extend_from_slice(exif);
    if !exif.len().is_multiple_of(2) {
        body.push(0);
    }
    let mut webp = Vec::new();
    webp.extend_from_slice(b"RIFF");
    let riff_len = u32::try_from(body.len() + 4).unwrap_or(4);
    webp.extend_from_slice(&riff_len.to_le_bytes());
    webp.extend_from_slice(b"WEBP");
    webp.extend_from_slice(&body);
    webp
}

async fn setup_project_with_origin(origin: &str) -> laravel::Result<Project> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        workspace_id: project.workspace_id,
        origin,
    })
    .await?;
    Ok(project)
}

#[laravel::test]
async fn bug_multipart_upload_strips_exif_and_serves_privately_to_workspace_member(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let owner = app::testing::legacy_owner().await?;
    let project = setup_project_with_origin("https://customer.example").await?;

    let response = app
        .post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .form([
            ("message", "Layout overflows on checkout"),
            ("category", "bug"),
            ("email", "visitor@example.test"),
            ("reply_consent", "true"),
            ("reproduction_context[page_path]", "/checkout"),
            ("reproduction_context[app_version]", "2.1.0"),
            ("reproduction_context[viewport][width]", "1400"),
            ("reproduction_context[viewport][height]", "900"),
        ])
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_exif(), "checkout-bug.png").mime("image/png"),
        )
        .await;

    response
        .assert_status(201)
        .assert_header("access-control-allow-origin", "https://customer.example")
        .assert_header("vary", "Origin");

    let feedback = Feedback::first_where(Feedback::project_id.eq(project.id))
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    assert_eq!(feedback.reproduction_path.as_deref(), Some("/checkout"));
    assert_eq!(feedback.reproduction_viewport_width, Some(1400));
    assert!(feedback.reply_consent_at.is_some());

    let attachment = FeedbackAttachment::first_where(FeedbackAttachment::feedback_id.eq(feedback.id))
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    assert_eq!(attachment.content_type, "image/png");
    assert_eq!(attachment.width, 4);
    assert_eq!(attachment.height, 5);
    assert!(disk.exists(&attachment.storage_key).await?);

    let stored_bytes = disk.get(&attachment.storage_key).await?;
    assert!(!stored_bytes.windows(4).any(|w| w == b"eXIf" || w == b"tEXt"));
    assert!(!stored_bytes.windows(6).any(|w| w == b"SECRET"));

    let attachment_url = format!("/projects/{}/feedback/{}/attachment", project.id, feedback.id);

    // Unauthenticated users cannot access the private screenshot route.
    app.get(&attachment_url).await.assert_redirect_to("/login");

    // Authenticated member of another workspace gets 404.
    let outsider = User::factory().create().await?;
    let other_workspace_id = db::table("workspaces")
        .insert_get_id(values! { name: "Other", slug: "other-ws" }, "id")
        .await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: other_workspace_id, user_id: outsider.id, role: "owner" })
        .await?;
    app.get(&attachment_url).acting_as(&outsider).await.assert_not_found();

    // Authenticated member of the owning workspace receives the private image with strict headers.
    let served = app.get(&attachment_url).acting_as(&owner).await;
    served
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(served.text(), String::from_utf8_lossy(stored_bytes.as_ref()));

    // Owner detail page exposes safe attachment metadata (no storage_key or disk).
    let show_html = app
        .get(format!("/projects/{}/feedback/{}", project.id, feedback.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert!(!show_html.contains(&attachment.storage_key));

    Ok(())
}

#[laravel::test]
async fn accepts_jpeg_and_webp_and_strips_their_exif(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let project = setup_project_with_origin("https://customer.example").await?;

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .form([("message", "JPEG bug"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_jpeg_with_exif(), "bug.jpg").mime("image/jpeg"),
        )
        .await
        .assert_status(201);

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .form([("message", "WebP bug"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_webp_with_exif(), "bug.webp").mime("image/webp"),
        )
        .await
        .assert_status(201);

    let attachments = FeedbackAttachment::query()
        .order_by(FeedbackAttachment::id.asc())
        .get()
        .await?;
    assert_eq!(attachments.len(), 2);
    assert_eq!(attachments[0].content_type, "image/jpeg");
    assert_eq!(attachments[1].content_type, "image/webp");

    let jpeg_bytes = disk.get(&attachments[0].storage_key).await?;
    assert!(!jpeg_bytes.windows(4).any(|w| w == b"Exif"));
    let webp_bytes = disk.get(&attachments[1].storage_key).await?;
    assert!(!webp_bytes.windows(4).any(|w| w == b"EXIF"));

    Ok(())
}

#[laravel::test]
async fn rejects_svg_spoofed_oversized_and_non_bug_screenshots_with_422(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let project = setup_project_with_origin("https://customer.example").await?;

    // 1. SVG rejected with 422
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .header("x-forwarded-for", "198.51.100.1")
        .form([("message", "SVG test"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>".to_vec(), "evil.svg")
                .mime("image/svg+xml"),
        )
        .await
        .assert_status(422)
        .assert_invalid(&["screenshot"]);

    // 2. Spoofed extension rejected with 422
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .header("x-forwarded-for", "198.51.100.2")
        .form([("message", "Spoofed ext"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_exif(), "fake.jpg").mime("image/png"),
        )
        .await
        .assert_status(422)
        .assert_invalid(&["screenshot"]);

    // 3. Oversized (> 5 MiB) rejected with 422
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .header("x-forwarded-for", "198.51.100.3")
        .form([("message", "Oversized"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(vec![0u8; MAX_SCREENSHOT_BYTES + 1], "huge.png").mime("image/png"),
        )
        .await
        .assert_status(422)
        .assert_invalid(&["screenshot"]);

    // 4. Non-bug category rejected with 422
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .header("x-forwarded-for", "198.51.100.4")
        .form([("message", "Feature idea"), ("category", "feature")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_exif(), "idea.png").mime("image/png"),
        )
        .await
        .assert_status(422)
        .assert_invalid(&["screenshot"]);

    assert_eq!(Feedback::query().count().await?, 0);
    assert_eq!(FeedbackAttachment::query().count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn owner_can_permanently_delete_screenshot_without_deleting_feedback(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let owner = app::testing::legacy_owner().await?;
    let project = setup_project_with_origin("https://customer.example").await?;

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .form([("message", "Delete my screenshot"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_exif(), "shot.png").mime("image/png"),
        )
        .await
        .assert_status(201);

    let feedback = Feedback::first_where(Feedback::project_id.eq(project.id))
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    let attachment = FeedbackAttachment::first_where(FeedbackAttachment::feedback_id.eq(feedback.id))
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    assert!(disk.exists(&attachment.storage_key).await?);

    let attachment_url = format!("/projects/{}/feedback/{}/attachment", project.id, feedback.id);
    app.delete(&attachment_url).acting_as(&owner).await.assert_status(302);

    assert!(!disk.exists(&attachment.storage_key).await?);
    assert!(
        FeedbackAttachment::first_where(FeedbackAttachment::feedback_id.eq(feedback.id))
            .await?
            .is_none()
    );
    // Parent feedback record still exists.
    assert!(Feedback::first_where(Feedback::id.eq(feedback.id)).await?.is_some());
    app.get(&attachment_url).acting_as(&owner).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn retention_cleanup_and_workspace_purge_remove_attachment_files_without_orphans(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    app.freeze_time();

    let project = setup_project_with_origin("https://customer.example").await?;
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .form([("message", "Old bug"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_exif(), "old.png").mime("image/png"),
        )
        .await
        .assert_status(201);

    let old_attachment = FeedbackAttachment::query()
        .order_by(FeedbackAttachment::id.desc())
        .first()
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    assert!(disk.exists(&old_attachment.storage_key).await?);

    // Travel past default 90-day retention window and create a fresh screenshot.
    app.travel(91.days());

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .form([("message", "Recent bug"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_exif(), "recent.png").mime("image/png"),
        )
        .await
        .assert_status(201);

    let recent_attachment = FeedbackAttachment::query()
        .order_by(FeedbackAttachment::id.desc())
        .first()
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    assert!(disk.exists(&recent_attachment.storage_key).await?);

    // Run scheduled retention command.
    app.command("attachments:purge-expired").await.assert_successful();

    assert!(!disk.exists(&old_attachment.storage_key).await?);
    assert!(
        FeedbackAttachment::first_where(FeedbackAttachment::id.eq(old_attachment.id))
            .await?
            .is_none()
    );
    assert!(disk.exists(&recent_attachment.storage_key).await?);
    assert!(
        FeedbackAttachment::first_where(FeedbackAttachment::id.eq(recent_attachment.id))
            .await?
            .is_some()
    );

    // Now archive and expire a separate workspace with an attachment and verify workspace purge cleans its file.
    let archived_at = laravel::now().timestamp().as_second() - (31 * 86_400);
    let archived_ws = db::table("workspaces")
        .insert_get_id(
            values! { name: "Archived WS", slug: "archived-ws", archived_at: archived_at },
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
    let archived_key = format!("feedback-attachments/w{archived_ws}/p{archived_project}/archived.png");
    disk.put(&archived_key, sample_png_with_exif()).await?;
    db::table("feedback_attachments")
        .insert(values! {
            feedback_id: archived_feedback,
            workspace_id: archived_ws,
            disk: "local",
            storage_key: archived_key.as_str(),
            content_type: "image/png",
            size_bytes: 128i64,
            width: 4i32,
            height: 5i32,
        })
        .await?;
    assert!(disk.exists(&archived_key).await?);

    app.command("workspaces:purge-expired").await.assert_successful();

    assert!(!disk.exists(&archived_key).await?);
    assert!(
        !db::table("workspaces")
            .filter(col("id").eq(archived_ws))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn multipart_upload_enforces_exact_origin_cors_and_five_per_minute_rate_limit(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let project = setup_project_with_origin("https://customer.example").await?;

    // Disallowed origin is rejected with 403 and writes no feedback or attachment.
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://evil.example")
        .header("x-forwarded-for", "203.0.113.10")
        .form([("message", "Blocked origin"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_exif(), "blocked.png").mime("image/png"),
        )
        .await
        .assert_status(403);
    assert_eq!(FeedbackAttachment::query().count().await?, 0);

    // 5 multipart submissions in 1 minute succeed; the 6th is rate-limited (429).
    for index in 0..5 {
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", "https://customer.example")
            .header("x-forwarded-for", "203.0.113.11")
            .form([("message", format!("Bug #{index}").as_str()), ("category", "bug")])
            .attach(
                "screenshot",
                Attachment::from_data(sample_png_with_exif(), "bug.png").mime("image/png"),
            )
            .await
            .assert_status(201)
            .assert_header("access-control-allow-origin", "https://customer.example");
    }

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .header("x-forwarded-for", "203.0.113.11")
        .form([("message", "Bug #6 throttled"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_exif(), "bug6.png").mime("image/png"),
        )
        .await
        .assert_status(429)
        .assert_header("access-control-allow-origin", "https://customer.example");

    assert_eq!(FeedbackAttachment::query().count().await?, 5);
    Ok(())
}

#[laravel::test]
async fn related_duplicate_summaries_never_expose_attachment_urls_or_storage_keys(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = app::testing::legacy_owner().await?;
    let project = setup_project_with_origin("https://customer.example").await?;

    // Canonical bug without screenshot.
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .header("x-forwarded-for", "203.0.113.20")
        .form([("message", "Canonical checkout bug"), ("category", "bug")])
        .await
        .assert_status(201);

    // Duplicate bug WITH screenshot.
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .header("x-forwarded-for", "203.0.113.21")
        .form([("message", "Duplicate checkout bug with image"), ("category", "bug")])
        .attach(
            "screenshot",
            Attachment::from_data(sample_png_with_exif(), "dup.png").mime("image/png"),
        )
        .await
        .assert_status(201);

    let items = Feedback::query().order_by(Feedback::id.asc()).get().await?;
    assert_eq!(items.len(), 2);
    let canonical = &items[0];
    let duplicate = &items[1];

    let dup_attachment = FeedbackAttachment::first_where(FeedbackAttachment::feedback_id.eq(duplicate.id))
        .await?
        .ok_or_else(|| laravel::abort(500))?;

    // Link duplicate to canonical.
    app.post(format!("/projects/{}/feedback/{}/duplicates", project.id, canonical.id))
        .acting_as(&owner)
        .form([("related_feedback_id", duplicate.id.to_string().as_str())])
        .await
        .assert_status(302);

    // Canonical detail page lists the related duplicate summary, but must not include its attachment URL or storage key.
    let canonical_html = app
        .get(format!("/projects/{}/feedback/{}", project.id, canonical.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert!(canonical_html.contains("Duplicate checkout bug with image"));
    assert!(!canonical_html.contains(&dup_attachment.storage_key));
    assert!(!canonical_html.contains(&format!("/feedback/{}/attachment", duplicate.id)));

    Ok(())
}

#[laravel::test]
async fn attachment_read_enforces_byte_cap_and_rejects_public_disk(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let owner = app::testing::legacy_owner().await?;
    let project = setup_project_with_origin("https://customer.example").await?;

    let oversized_feedback = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: project.id,
                workspace_id: project.workspace_id,
                message: "Oversized stored attachment",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    let now = laravel::now().timestamp();
    let oversized_key = format!(
        "feedback-attachments/w{}/p{}/oversized.png",
        project.workspace_id.unwrap_or(0),
        project.id
    );
    disk.put(&oversized_key, vec![0u8; MAX_SCREENSHOT_BYTES + 1]).await?;
    db::table("feedback_attachments")
        .insert(values! {
            feedback_id: oversized_feedback,
            workspace_id: project.workspace_id,
            disk: "local",
            storage_key: oversized_key.as_str(),
            content_type: "image/png",
            size_bytes: i64::try_from(MAX_SCREENSHOT_BYTES + 1).unwrap_or(0),
            width: 4i32,
            height: 5i32,
            created_at: now,
            updated_at: now,
        })
        .await?;

    app.get(format!(
        "/projects/{}/feedback/{}/attachment",
        project.id, oversized_feedback
    ))
    .acting_as(&owner)
    .await
    .assert_status(500);

    let public_disk_feedback = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: project.id,
                workspace_id: project.workspace_id,
                message: "Public disk attachment",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    db::table("feedback_attachments")
        .insert(values! {
            feedback_id: public_disk_feedback,
            workspace_id: project.workspace_id,
            disk: "public",
            storage_key: "feedback-attachments/public-should-fail.png",
            content_type: "image/png",
            size_bytes: 64i64,
            width: 4i32,
            height: 5i32,
            created_at: now,
            updated_at: now,
        })
        .await?;

    app.get(format!(
        "/projects/{}/feedback/{}/attachment",
        project.id, public_disk_feedback
    ))
    .acting_as(&owner)
    .await
    .assert_status(500);

    Ok(())
}

#[laravel::test]
async fn expired_purge_keeps_db_metadata_row_as_retry_pointer_when_object_deletion_fails(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    app.freeze_time();
    let now = laravel::now().timestamp();
    let project = setup_project_with_origin("https://customer.example").await?;

    // Row 1: points to an unconfigured disk so storage deletion fails.
    let failing_feedback = db::table("feedbacks")
        .insert_get_id(
            values! {
                project_id: project.id,
                workspace_id: project.workspace_id,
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
                workspace_id: project.workspace_id,
                disk: "unavailable_disk",
                storage_key: "feedback-attachments/w1/p1/failing.png",
                content_type: "image/png",
                size_bytes: 64i64,
                width: 4i32,
                height: 5i32,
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
                workspace_id: project.workspace_id,
                message: "Succeeding storage delete",
                category: "bug",
                status: "new",
            },
            "id",
        )
        .await?;
    let succeeding_key = "feedback-attachments/w1/p1/succeeding.png";
    disk.put(succeeding_key, sample_png_with_exif()).await?;
    let succeeding_attachment_id = db::table("feedback_attachments")
        .insert_get_id(
            values! {
                feedback_id: succeeding_feedback,
                workspace_id: project.workspace_id,
                disk: "local",
                storage_key: succeeding_key,
                content_type: "image/png",
                size_bytes: 128i64,
                width: 4i32,
                height: 5i32,
                created_at: now,
                updated_at: now,
            },
            "id",
        )
        .await?;

    app.travel(91.days());
    app.command("attachments:purge-expired").await.assert_successful();

    // Failing row remains in DB as a retry pointer.
    assert!(
        FeedbackAttachment::first_where(FeedbackAttachment::id.eq(failing_attachment_id))
            .await?
            .is_some()
    );
    // Succeeding row and its object were both deleted.
    assert!(!disk.exists(succeeding_key).await?);
    assert!(
        FeedbackAttachment::first_where(FeedbackAttachment::id.eq(succeeding_attachment_id))
            .await?
            .is_none()
    );

    Ok(())
}
