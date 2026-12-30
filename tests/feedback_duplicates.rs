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

async fn workspace_owner(slug: &str) -> laravel::Result<(User, u64)> {
    let user = User::factory().create().await?;
    let workspace_id = db::table("workspaces")
        .insert_get_id(values! { name: slug, slug: slug }, "id")
        .await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: workspace_id, user_id: user.id, role: "owner" })
        .await?;
    Ok((user, u64::try_from(workspace_id).expect("positive workspace id")))
}

fn json_items(response: &laravel::testing::TestResponse) -> Vec<serde_json::Value> {
    response.json().as_array().expect("candidate array").clone()
}

#[laravel::test]
async fn duplicate_candidate_search_filters_by_text_id_and_eligibility(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let other_project = app::testing::legacy_project().await?;

    let open = create_feedback(project.id, "Open canonical report").await?;
    let eligible_old = create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        message: "Checkout button fails on Safari",
        email: Some("secret-visitor@example.test"),
        status: "in_progress",
    })
    .await?;
    create!(FeedbackNote {
        feedback_id: eligible_old.id,
        workspace_id: project.workspace_id,
        body: "secret-private-note-token",
    })
    .await?;
    let eligible_new = create_feedback(project.id, "Export CSV stalls after clicking download").await?;
    let group_root = create_feedback(project.id, "Existing root with duplicates").await?;
    let group_member = create_feedback(project.id, "Already linked duplicate member").await?;
    let _other_project_report = create_feedback(other_project.id, "Export CSV in another project").await?;

    link_feedback(&app, &owner, project.id, group_root.id, group_member.id)
        .await
        .assert_redirect();

    let candidates_url = format!("{}/duplicates/candidates", feedback_path(project.id, open.id));

    // Empty query returns only eligible same-project ungrouped roots, newest first, with no private fields.
    let all_candidates = app.get(&candidates_url).acting_as(&owner).await;
    all_candidates.assert_ok();
    let items = json_items(&all_candidates);
    let ids: Vec<u64> = items.iter().map(|item| item["id"].as_u64().unwrap()).collect();
    assert_eq!(ids, vec![eligible_new.id, eligible_old.id]);
    for item in &items {
        let keys: Vec<&str> = item
            .as_object()
            .expect("candidate object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(keys.len(), 4);
        assert!(item.get("id").is_some());
        assert!(item.get("message").is_some());
        assert!(item.get("status").is_some());
        assert!(item.get("created_at").is_some());
        assert!(item.get("email").is_none());
        assert!(item.get("workspace_id").is_none());
    }

    // Text search matches message content.
    let by_text = app.get(format!("{candidates_url}?q=Safari")).acting_as(&owner).await;
    by_text.assert_ok();
    let by_text_items = json_items(&by_text);
    assert_eq!(by_text_items.len(), 1);
    assert_eq!(by_text_items[0]["id"].as_u64(), Some(eligible_old.id));
    assert_eq!(by_text_items[0]["status"].as_str(), Some("in_progress"));

    // Email and private notes are never matched or exposed.
    let by_email = app
        .get(format!("{candidates_url}?q=secret-visitor"))
        .acting_as(&owner)
        .await;
    by_email.assert_ok();
    assert!(json_items(&by_email).is_empty());

    let by_note = app
        .get(format!("{candidates_url}?q=secret-private-note-token"))
        .acting_as(&owner)
        .await;
    by_note.assert_ok();
    assert!(json_items(&by_note).is_empty());

    // Exact numeric ID search works with and without leading '#'.
    let by_id = app
        .get(format!("{candidates_url}?q={}", eligible_old.id))
        .acting_as(&owner)
        .await;
    by_id.assert_ok();
    let by_id_items = json_items(&by_id);
    assert_eq!(by_id_items.len(), 1);
    assert_eq!(by_id_items[0]["id"].as_u64(), Some(eligible_old.id));

    let by_hash_id = app
        .get(format!("{candidates_url}?q=%23{}", eligible_old.id))
        .acting_as(&owner)
        .await;
    by_hash_id.assert_ok();
    let by_hash_items = json_items(&by_hash_id);
    assert_eq!(by_hash_items.len(), 1);
    assert_eq!(by_hash_items[0]["id"].as_u64(), Some(eligible_old.id));

    // Ineligible IDs (self, root with duplicates, linked member) are never returned even when searched by exact ID.
    for excluded_id in [open.id, group_root.id, group_member.id] {
        let response = app
            .get(format!("{candidates_url}?q=%23{excluded_id}"))
            .acting_as(&owner)
            .await;
        response.assert_ok();
        assert!(json_items(&response).is_empty());
    }

    // Querying candidates for a report that is already linked to a canonical report returns empty.
    let member_candidates = app
        .get(format!(
            "{}/duplicates/candidates",
            feedback_path(project.id, group_member.id)
        ))
        .acting_as(&owner)
        .await;
    member_candidates.assert_ok();
    assert!(json_items(&member_candidates).is_empty());

    Ok(())
}

#[laravel::test]
async fn duplicate_candidate_search_caps_results_at_twenty_newest_first(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let open = create_feedback(project.id, "Open canonical report").await?;

    let mut created_ids = Vec::new();
    for index in 0..25 {
        let message = format!("Eligible candidate report #{index}");
        let created = create!(Feedback {
            project_id: project.id,
            workspace_id: project.workspace_id,
            message,
            status: "new",
        })
        .await?;
        created_ids.push(created.id);
    }

    let response = app
        .get(format!("{}/duplicates/candidates", feedback_path(project.id, open.id)))
        .acting_as(&owner)
        .await;
    response.assert_ok();
    let items = json_items(&response);
    assert_eq!(items.len(), 20);

    let returned_ids: Vec<u64> = items.iter().map(|item| item["id"].as_u64().unwrap()).collect();
    let expected_newest: Vec<u64> = created_ids.into_iter().rev().take(20).collect();
    assert_eq!(returned_ids, expected_newest);

    Ok(())
}

#[laravel::test]
async fn duplicate_candidate_search_enforces_workspace_isolation(app: Application) -> laravel::Result<()> {
    let (north_owner, north_ws) = workspace_owner("north-dup").await?;
    let (south_owner, south_ws) = workspace_owner("south-dup").await?;

    let north_project = Project::factory()
        .state(move |project, _| project.workspace_id(Some(north_ws)))
        .create()
        .await?;
    let south_project = Project::factory()
        .state(move |project, _| project.workspace_id(Some(south_ws)))
        .create()
        .await?;

    let north_open = create_feedback(north_project.id, "North open report").await?;
    let north_candidate = create_feedback(north_project.id, "Shared search phrase in north").await?;
    let south_open = create_feedback(south_project.id, "South open report").await?;
    let _south_candidate = create_feedback(south_project.id, "Shared search phrase in south").await?;

    // Unauthenticated access is redirected to login.
    app.get(format!(
        "/w/north-dup/projects/{}/feedback/{}/duplicates/candidates",
        north_project.id, north_open.id
    ))
    .await
    .assert_redirect_to("/login");

    // North owner sees only north candidates.
    let north_response = app
        .get(format!(
            "/w/north-dup/projects/{}/feedback/{}/duplicates/candidates?q=Shared",
            north_project.id, north_open.id
        ))
        .acting_as(&north_owner)
        .await;
    north_response.assert_ok();
    let north_items = json_items(&north_response);
    assert_eq!(north_items.len(), 1);
    assert_eq!(north_items[0]["id"].as_u64(), Some(north_candidate.id));

    // North owner cannot query south workspace or south project.
    app.get(format!(
        "/w/south-dup/projects/{}/feedback/{}/duplicates/candidates",
        south_project.id, south_open.id
    ))
    .acting_as(&north_owner)
    .await
    .assert_not_found();

    app.get(format!(
        "/w/north-dup/projects/{}/feedback/{}/duplicates/candidates",
        south_project.id, south_open.id
    ))
    .acting_as(&north_owner)
    .await
    .assert_not_found();

    // South owner cannot query north workspace.
    app.get(format!(
        "/w/north-dup/projects/{}/feedback/{}/duplicates/candidates",
        north_project.id, north_open.id
    ))
    .acting_as(&south_owner)
    .await
    .assert_not_found();

    Ok(())
}
