use app::models::{Feedback, Project, ProjectOrigin, User};
use laravel::db::{self, col, values};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt as _;
use laravel::testing::prelude::*;

const ALLOWED_ORIGIN: &str = "https://customer.example";

fn minimal_png_with_text_metadata() -> Vec<u8> {
    let mut out = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    let ihdr = [0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0];
    push_png_chunk(&mut out, b"IHDR", &ihdr);
    push_png_chunk(&mut out, b"tEXt", b"Comment\0GPS=secret-location");
    push_png_chunk(
        &mut out,
        b"IDAT",
        &[0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01],
    );
    push_png_chunk(&mut out, b"IEND", &[]);
    out
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    let len = u32::try_from(data.len()).unwrap_or(0);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    out.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
}

fn minimal_jpeg_with_exif() -> Vec<u8> {
    let mut out = vec![0xff, 0xd8];
    let exif_payload = b"Exif\0\0GPS-SECRET-COORDS";
    let app1_len = u16::try_from(exif_payload.len() + 2).unwrap_or(2);
    out.extend_from_slice(&[0xff, 0xe1]);
    out.extend_from_slice(&app1_len.to_be_bytes());
    out.extend_from_slice(exif_payload);
    out.extend_from_slice(&[
        0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00,
    ]);
    out.extend_from_slice(&[
        0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0x7f, 0xff, 0xd9,
    ]);
    out
}

fn minimal_webp_with_exif() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"WEBP");
    body.extend_from_slice(b"VP8X");
    body.extend_from_slice(&10u32.to_le_bytes());
    body.extend_from_slice(&[0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    body.extend_from_slice(b"VP8L");
    body.extend_from_slice(&4u32.to_le_bytes());
    body.extend_from_slice(&[0x2f, 0x00, 0x00, 0x00]);
    let exif = b"Exif\0\0SECRET-CAMERA-MODEL";
    body.extend_from_slice(b"EXIF");
    body.extend_from_slice(&u32::try_from(exif.len()).unwrap_or(0).to_le_bytes());
    body.extend_from_slice(exif);
    if exif.len() % 2 == 1 {
        body.push(0);
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&u32::try_from(body.len()).unwrap_or(0).to_le_bytes());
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
            minimal_png_with_text_metadata(),
            b"GPS=secret-location".as_slice(),
        ),
        (
            "photo.jpg",
            "image/jpeg",
            minimal_jpeg_with_exif(),
            b"GPS-SECRET-COORDS".as_slice(),
        ),
        (
            "capture.webp",
            "image/webp",
            minimal_webp_with_exif(),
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
            .assert_header("access-control-allow-origin", ALLOWED_ORIGIN);

        let feedback_id = latest_feedback_id(project.id).await?;
        let key = attachment_storage_key(feedback_id)
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        fake_disk.assert_exists(&key).await;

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
        .attach(
            "screenshot",
            Attachment::from_data(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>".to_vec(), "xss.svg")
                .mime("image/svg+xml"),
        )
        .form([("message", "SVG upload"), ("category", "bug")])
        .await
        .assert_status(422);

    // 2. Spoofed .png extension with non-PNG bytes
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(b"<svg>not a png</svg>".to_vec(), "spoofed.png").mime("image/png"),
        )
        .form([("message", "Spoofed PNG"), ("category", "bug")])
        .await
        .assert_status(422);

    // 3. Unsupported MIME type
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(b"GIF89a...".to_vec(), "anim.gif").mime("image/gif"),
        )
        .form([("message", "GIF upload"), ("category", "bug")])
        .await
        .assert_status(422);

    // 4. Oversized file (> 5 MiB)
    let mut oversized = minimal_png_with_text_metadata();
    oversized.resize(5 * 1024 * 1024 + 1, 0);
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(oversized, "huge.png").mime("image/png"),
        )
        .form([("message", "Oversized upload"), ("category", "bug")])
        .await
        .assert_status(422);

    // 5. Valid PNG attached to a non-bug category
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(minimal_png_with_text_metadata(), "valid.png").mime("image/png"),
        )
        .form([("message", "Feature with screenshot"), ("category", "feature")])
        .await
        .assert_status(422);

    assert_eq!(
        db::table("feedbacks")
            .filter(col("project_id").eq(project.id))
            .count()
            .await?,
        0
    );
    assert_eq!(db::table("feedback_attachments").count().await?, 0);
    let stored_files: Vec<String> = fake_disk.all_files("").try_collect().await?;
    assert!(stored_files.is_empty());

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
            Attachment::from_data(minimal_png_with_text_metadata(), "bug.png").mime("image/png"),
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
async fn retention_cleanup_purges_only_expired_attachments_and_leaves_zero_orphans(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let (_workspace_id, project) = workspace_project("att-retention", &owner).await?;

    for message in ["Expired bug report", "Fresh bug report"] {
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", ALLOWED_ORIGIN)
            .attach(
                "screenshot",
                Attachment::from_data(minimal_png_with_text_metadata(), "shot.png").mime("image/png"),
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

    Ok(())
}

#[laravel::test]
async fn workspace_permanent_delete_cleans_up_attachment_objects_for_deleted_workspace_only(
    app: Application,
) -> laravel::Result<()> {
    let fake_disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let (_deleted_ws, deleted_project) = workspace_project("att-purge-del", &owner).await?;
    let (_kept_ws, kept_project) = workspace_project("att-purge-keep", &owner).await?;

    app.post(format!("/api/feedback/{}", deleted_project.id))
        .header("origin", ALLOWED_ORIGIN)
        .attach(
            "screenshot",
            Attachment::from_data(minimal_png_with_text_metadata(), "del.png").mime("image/png"),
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
            Attachment::from_data(minimal_png_with_text_metadata(), "keep.png").mime("image/png"),
        )
        .form([("message", "To be kept"), ("category", "bug")])
        .await
        .assert_created();
    let kept_feedback_id = latest_feedback_id(kept_project.id).await?;
    let kept_key = attachment_storage_key(kept_feedback_id)
        .await?
        .ok_or_else(|| laravel::abort(500))?;

    fake_disk.assert_exists(&deleted_key).await;
    fake_disk.assert_exists(&kept_key).await;

    app.post("/w/att-purge-del/settings/delete")
        .acting_as(&owner)
        .json(json!({ "password": "password" }))
        .await
        .assert_ok();

    fake_disk.assert_missing(&deleted_key).await;
    fake_disk.assert_exists(&kept_key).await;
    app.assert_database_missing("feedback_attachments", json!({ "feedback_id": deleted_feedback_id }))
        .await;
    app.assert_database_has("feedback_attachments", json!({ "feedback_id": kept_feedback_id }))
        .await;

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
            Attachment::from_data(minimal_png_with_text_metadata(), "dup.png").mime("image/png"),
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

    // Viewing canonical report must NOT include duplicate's storage_key or attachment bytes.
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

    // Viewing duplicate report includes safe metadata (id, mime_type, byte_size, created_at) but NOT storage_path.
    let duplicate_page = app
        .get(format!("/w/att-dup/projects/{}/feedback/{duplicate_id}", project.id))
        .acting_as(&owner)
        .await;
    duplicate_page
        .assert_ok()
        .assert_inertia()
        .component("Feedback/Show")
        .equals("attachment.mime_type", "image/png")
        .missing("attachment.storage_path");
    let duplicate_body = duplicate_page.text();
    assert!(!duplicate_body.contains(&duplicate_key));
    assert!(!duplicate_body.contains("storage_path"));

    Ok(())
}
