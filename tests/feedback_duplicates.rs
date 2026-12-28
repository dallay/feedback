use app::models::{Feedback, FeedbackNote, Project, User};
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn create_feedback(project_id: u64, message: &'static str) -> laravel::Result<Feedback> {
    let project = Project::find_or_fail(project_id).await?;
    create!(Feedback {
        project_id,
        workspace_id: project.workspace_id,
        message,
        status: "new",
    })
    .await
}

fn feedback_path(project_id: u64, feedback_id: u64) -> String {
    format!("/projects/{project_id}/feedback/{feedback_id}")
}

async fn link_feedback(
    app: &Application,
    owner: &app::models::User,
    project_id: u64,
    canonical_id: u64,
    related_id: u64,
) -> laravel::testing::TestResponse {
    let path = feedback_path(project_id, canonical_id);
    let related_id = related_id.to_string();
    app.post(format!("{path}/duplicates"))
        .acting_as(owner)
        .from(&path)
        .form([("related_feedback_id", related_id.as_str())])
        .await
}

#[laravel::test]
async fn owner_can_group_and_ungroup_feedback_without_changing_originals(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let canonical = create_feedback(project.id, "The page does not load.").await?;
    let consent_at = laravel::now();
    let related = create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        message: "The page stays blank after loading.",
        email: Some("visitor@example.test"),
        reply_consent_at: Some(consent_at),
        status: "new",
    })
    .await?;
    let mail = laravel::mail::fake();
    let queue = laravel::queue::fake();

    link_feedback(&app, &owner, project.id, canonical.id, related.id)
        .await
        .assert_redirect();

    app.assert_database_has(
        "feedbacks",
        json!({ "id": related.id, "canonical_feedback_id": canonical.id }),
    )
    .await;
    let unchanged = Feedback::find_or_fail(related.id).await?;
    assert_eq!(unchanged.message, related.message);
    assert_eq!(unchanged.email, related.email);
    assert_eq!(unchanged.reply_consent_at, related.reply_consent_at);
    assert_eq!(unchanged.status, related.status);

    app.get(feedback_path(project.id, canonical.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Feedback/Show")
        .equals("duplicateCount", 2)
        .equals("relatedFeedback.0.id", related.id)
        .equals("relatedFeedback.0.message", related.message.as_str())
        .missing("relatedFeedback.0.email");

    app.get(feedback_path(project.id, related.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Feedback/Show")
        .equals("canonicalFeedbackId", canonical.id)
        .equals("duplicateCount", 2)
        .equals("relatedFeedback.0.id", related.id);

    let path = feedback_path(project.id, canonical.id);
    app.delete(format!("{path}/duplicates/{}", related.id))
        .acting_as(&owner)
        .from(&path)
        .await
        .assert_redirect();

    app.assert_database_has("feedbacks", json!({ "id": related.id, "canonical_feedback_id": null }))
        .await;
    app.get(path)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Feedback/Show")
        .equals("duplicateCount", 1)
        .missing("relatedFeedback.0");

    queue.assert_not_pushed::<app::jobs::SendFeedbackReply>();
    mail.assert_not_sent::<laravel::mail::Message>();
    Ok(())
}

#[laravel::test]
async fn duplicate_links_reject_self_links_and_cross_project_reports(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let other_project = app::testing::legacy_project().await?;
    let canonical = create_feedback(project.id, "Canonical report").await?;
    let other_report = create_feedback(other_project.id, "Other project report").await?;

    link_feedback(&app, &owner, project.id, canonical.id, canonical.id)
        .await
        .assert_status(409);
    let nonexistent_id = i64::MAX as u64;
    link_feedback(&app, &owner, project.id, nonexistent_id, nonexistent_id)
        .await
        .assert_not_found();
    link_feedback(&app, &owner, project.id, canonical.id, other_report.id)
        .await
        .assert_not_found();

    app.assert_database_has(
        "feedbacks",
        json!({ "id": canonical.id, "canonical_feedback_id": null }),
    )
    .await;
    app.assert_database_has(
        "feedbacks",
        json!({ "id": other_report.id, "canonical_feedback_id": null }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn a_report_cannot_be_linked_to_two_canonical_reports(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let first_canonical = create_feedback(project.id, "First canonical report").await?;
    let second_canonical = create_feedback(project.id, "Second canonical report").await?;
    let related = create_feedback(project.id, "Related report").await?;

    link_feedback(&app, &owner, project.id, first_canonical.id, related.id)
        .await
        .assert_redirect();
    link_feedback(&app, &owner, project.id, second_canonical.id, related.id)
        .await
        .assert_status(409);

    app.assert_database_has(
        "feedbacks",
        json!({ "id": related.id, "canonical_feedback_id": first_canonical.id }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn groups_stay_flat_and_only_the_current_parent_can_ungroup(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let root = create_feedback(project.id, "Existing group root").await?;
    let member = create_feedback(project.id, "Member of existing group").await?;
    let unrelated = create_feedback(project.id, "Another possible group root").await?;

    link_feedback(&app, &owner, project.id, root.id, member.id)
        .await
        .assert_redirect();
    link_feedback(&app, &owner, project.id, unrelated.id, root.id)
        .await
        .assert_status(409);
    link_feedback(&app, &owner, project.id, member.id, unrelated.id)
        .await
        .assert_status(409);

    let wrong = feedback_path(project.id, unrelated.id);
    app.delete(format!("{wrong}/duplicates/{}", member.id))
        .acting_as(&owner)
        .from(&wrong)
        .await
        .assert_status(409);

    app.assert_database_has("feedbacks", json!({ "id": root.id, "canonical_feedback_id": null }))
        .await;
    app.assert_database_has(
        "feedbacks",
        json!({ "id": member.id, "canonical_feedback_id": root.id }),
    )
    .await;
    app.assert_database_has(
        "feedbacks",
        json!({ "id": unrelated.id, "canonical_feedback_id": null }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn concurrent_links_to_different_canonical_reports_have_one_winner(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let first_canonical = create_feedback(project.id, "First canonical report").await?;
    let second_canonical = create_feedback(project.id, "Second canonical report").await?;
    let related = create_feedback(project.id, "Related report").await?;

    let first = link_feedback(&app, &owner, project.id, first_canonical.id, related.id);
    let second = link_feedback(&app, &owner, project.id, second_canonical.id, related.id);
    let (first_response, second_response) = tokio::join!(first, second);
    let statuses = [first_response.status().as_u16(), second_response.status().as_u16()];

    assert_eq!(statuses.iter().filter(|status| **status == 302).count(), 1);
    assert_eq!(statuses.iter().filter(|status| **status == 409).count(), 1);

    let project_id = project.id;
    let related_id = related.id;
    let canonical_ids = [first_canonical.id, second_canonical.id];
    let parent_id: Option<u64> = db::table("feedbacks")
        .filter(col("project_id").eq(project_id))
        .filter(col("id").eq(related_id))
        .value("canonical_feedback_id")
        .await?;
    assert!(canonical_ids.contains(&parent_id.expect("one canonical report wins")));
    Ok(())
}

async fn create_workspace(slug: &str, owner: u64) -> laravel::Result<u64> {
    let id = db::table("workspaces")
        .insert_get_id(values! { name: "Isolated Workspace", slug: slug }, "id")
        .await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: id, user_id: owner, role: "owner" })
        .await?;
    u64::try_from(id).map_err(|_| laravel::abort(500))
}

#[laravel::test]
async fn candidate_search_filters_by_text_or_id_and_excludes_ineligible_reports(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let other_project = app::testing::legacy_project().await?;

    let open = create_feedback(project.id, "Export page freezes on click").await?;
    let eligible_oldest = create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        message: "Blank screen when exporting CSV",
        email: Some("private-reporter@example.test"),
        status: "in_progress",
    })
    .await?;
    create!(FeedbackNote {
        feedback_id: eligible_oldest.id,
        workspace_id: project.workspace_id,
        body: "Confidential triage note",
    })
    .await?;
    let eligible_newest = create_feedback(project.id, "Export button never finishes").await?;
    let existing_root = create_feedback(project.id, "Existing group root about export").await?;
    let linked_child = create_feedback(project.id, "Already linked duplicate about export").await?;
    let _other_project_report = create_feedback(other_project.id, "Other project export bug").await?;

    link_feedback(&app, &owner, project.id, existing_root.id, linked_child.id)
        .await
        .assert_redirect();

    let base_url = format!("{}/duplicates/candidates", feedback_path(project.id, open.id));

    // Empty query returns only eligible same-project candidates, newest first, without email/notes.
    let empty_response = app.get(&base_url).acting_as(&owner).await;
    empty_response.assert_ok();
    let payload: serde_json::Value = empty_response.json();
    let candidates = payload["candidates"].as_array().expect("candidates array");
    let ids: Vec<u64> = candidates
        .iter()
        .map(|item| item["id"].as_u64().expect("numeric id"))
        .collect();
    assert_eq!(ids, vec![eligible_newest.id, eligible_oldest.id]);

    let oldest_item = candidates[1].as_object().expect("candidate object");
    assert_eq!(oldest_item.len(), 4);
    assert!(oldest_item.contains_key("id"));
    assert!(oldest_item.contains_key("message"));
    assert!(oldest_item.contains_key("status"));
    assert!(oldest_item.contains_key("created_at"));
    assert!(!oldest_item.contains_key("email"));
    assert!(!oldest_item.contains_key("notes"));

    // Text search matches message substring.
    let text_response = app.get(format!("{base_url}?q=CSV")).acting_as(&owner).await;
    text_response.assert_ok();
    let text_payload: serde_json::Value = text_response.json();
    let text_ids: Vec<u64> = text_payload["candidates"]
        .as_array()
        .expect("candidates array")
        .iter()
        .map(|item| item["id"].as_u64().expect("numeric id"))
        .collect();
    assert_eq!(text_ids, vec![eligible_oldest.id]);

    // Exact numeric ID search works both with and without leading '#'.
    let id_response = app
        .get(format!("{base_url}?q={}", eligible_newest.id))
        .acting_as(&owner)
        .await;
    id_response.assert_ok();
    let id_payload: serde_json::Value = id_response.json();
    let id_matches: Vec<u64> = id_payload["candidates"]
        .as_array()
        .expect("candidates array")
        .iter()
        .map(|item| item["id"].as_u64().expect("numeric id"))
        .collect();
    assert_eq!(id_matches, vec![eligible_newest.id]);

    let hash_id_response = app
        .get(format!("{base_url}?q=%23{}", eligible_oldest.id))
        .acting_as(&owner)
        .await;
    hash_id_response.assert_ok();
    let hash_id_payload: serde_json::Value = hash_id_response.json();
    let hash_id_matches: Vec<u64> = hash_id_payload["candidates"]
        .as_array()
        .expect("candidates array")
        .iter()
        .map(|item| item["id"].as_u64().expect("numeric id"))
        .collect();
    assert_eq!(hash_id_matches, vec![eligible_oldest.id]);

    // Searching by an ineligible report's ID (open, root, or linked child) returns empty.
    for ineligible_id in [open.id, existing_root.id, linked_child.id] {
        let response = app
            .get(format!("{base_url}?q=%23{ineligible_id}"))
            .acting_as(&owner)
            .await;
        response.assert_ok();
        let body: serde_json::Value = response.json();
        assert!(
            body["candidates"].as_array().expect("candidates array").is_empty(),
            "ineligible report {ineligible_id} should not be returned"
        );
    }

    Ok(())
}

#[laravel::test]
async fn candidate_search_caps_results_at_twenty_newest_first(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let open = create_feedback(project.id, "Canonical report").await?;

    let mut created_ids = Vec::new();
    for index in 0..25 {
        let item = create!(Feedback {
            project_id: project.id,
            workspace_id: project.workspace_id,
            message: format!("Candidate report {index}"),
            status: "new",
        })
        .await?;
        created_ids.push(item.id);
    }

    let response = app
        .get(format!("{}/duplicates/candidates", feedback_path(project.id, open.id)))
        .acting_as(&owner)
        .await;
    response.assert_ok();
    let payload: serde_json::Value = response.json();
    let candidates = payload["candidates"].as_array().expect("candidates array");
    assert_eq!(candidates.len(), 20);

    let returned_ids: Vec<u64> = candidates
        .iter()
        .map(|item| item["id"].as_u64().expect("numeric id"))
        .collect();
    let expected: Vec<u64> = created_ids.into_iter().rev().take(20).collect();
    assert_eq!(returned_ids, expected);
    Ok(())
}

#[laravel::test]
async fn candidate_search_enforces_workspace_isolation(app: Application) -> laravel::Result<()> {
    let legacy_owner = app::testing::legacy_owner().await?;
    let legacy_project = app::testing::legacy_project().await?;
    let legacy_open = create_feedback(legacy_project.id, "Legacy report").await?;

    let other_owner = User::factory().create().await?;
    let other_workspace_id = create_workspace("other-team", other_owner.id).await?;
    let other_project = create!(Project {
        name: "Other Workspace Project",
        workspace_id: Some(other_workspace_id),
    })
    .await?;
    let other_open = create_feedback(other_project.id, "Other workspace canonical").await?;
    let other_candidate = create_feedback(other_project.id, "Shared keyword candidate").await?;

    // Legacy owner cannot access other workspace's project candidates.
    app.get(format!(
        "/projects/{}/feedback/{}/duplicates/candidates",
        other_project.id, other_open.id
    ))
    .acting_as(&legacy_owner)
    .await
    .assert_not_found();

    // Legacy owner searching legacy project never sees other workspace's reports.
    let legacy_search = app
        .get(format!(
            "{}/duplicates/candidates?q=Shared",
            feedback_path(legacy_project.id, legacy_open.id)
        ))
        .acting_as(&legacy_owner)
        .await;
    legacy_search.assert_ok();
    let legacy_payload: serde_json::Value = legacy_search.json();
    assert!(
        legacy_payload["candidates"]
            .as_array()
            .expect("candidates array")
            .is_empty()
    );

    // Other workspace owner can search inside their workspace-prefixed route.
    let other_search = app
        .get(format!(
            "/w/other-team/projects/{}/feedback/{}/duplicates/candidates?q=Shared",
            other_project.id, other_open.id
        ))
        .acting_as(&other_owner)
        .await;
    other_search.assert_ok();
    let other_payload: serde_json::Value = other_search.json();
    let other_ids: Vec<u64> = other_payload["candidates"]
        .as_array()
        .expect("candidates array")
        .iter()
        .map(|item| item["id"].as_u64().expect("numeric id"))
        .collect();
    assert_eq!(other_ids, vec![other_candidate.id]);

    // Unauthenticated callers are redirected to login.
    app.get(format!(
        "{}/duplicates/candidates",
        feedback_path(legacy_project.id, legacy_open.id)
    ))
    .await
    .assert_redirect();

    Ok(())
}
