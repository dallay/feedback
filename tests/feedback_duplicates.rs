use app::models::{Feedback, Project};
use laravel::db::{self, col};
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

#[laravel::test]
async fn duplicate_candidate_search_returns_only_eligible_same_project_summaries(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let other_project = app::testing::legacy_project().await?;

    let canonical = create_feedback(project.id, "Checkout button fails on Safari").await?;
    let eligible_match = create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        message: "Safari checkout spinner never stops",
        email: Some("private-visitor@example.test"),
        status: "in progress",
    })
    .await?;
    let eligible_other = create_feedback(project.id, "Dark mode toggle flickers").await?;
    let group_parent = create_feedback(project.id, "Checkout error on Firefox").await?;
    let group_child = create_feedback(project.id, "Firefox checkout fails too").await?;
    let other_project_report = create_feedback(other_project.id, "Checkout broken on other site").await?;

    // Link group_child under group_parent so neither is eligible as a duplicate candidate.
    link_feedback(&app, &owner, project.id, group_parent.id, group_child.id)
        .await
        .assert_redirect();

    let candidates_url = format!("{}/duplicates/candidates", feedback_path(project.id, canonical.id));

    // Unfiltered search returns only the two eligible root reports in this project.
    let response = app.get(&candidates_url).acting_as(&owner).await;
    response.assert_ok();
    let payload: serde_json::Value = response.json();
    let candidates = payload["candidates"].as_array().expect("candidates array");
    let candidate_ids: Vec<u64> = candidates
        .iter()
        .map(|item| item["id"].as_u64().expect("numeric id"))
        .collect();
    assert_eq!(candidate_ids, vec![eligible_other.id, eligible_match.id]);
    assert!(!candidate_ids.contains(&canonical.id));
    assert!(!candidate_ids.contains(&group_parent.id));
    assert!(!candidate_ids.contains(&group_child.id));
    assert!(!candidate_ids.contains(&other_project_report.id));

    // Summary projection omits contact details and private fields.
    let matched = candidates
        .iter()
        .find(|item| item["id"].as_u64() == Some(eligible_match.id))
        .expect("eligible match present");
    let keys: Vec<&str> = matched
        .as_object()
        .expect("candidate object")
        .keys()
        .map(String::as_str)
        .collect();
    assert!(keys.contains(&"id"));
    assert!(keys.contains(&"message"));
    assert!(keys.contains(&"status"));
    assert!(keys.contains(&"created_at"));
    assert_eq!(keys.len(), 4);
    assert!(matched.get("email").is_none());

    // Substring query filters by message text.
    let filtered = app.get(format!("{candidates_url}?q=checkout")).acting_as(&owner).await;
    filtered.assert_ok();
    let filtered_payload: serde_json::Value = filtered.json();
    let filtered_candidates = filtered_payload["candidates"].as_array().expect("filtered array");
    assert_eq!(filtered_candidates.len(), 1);
    assert_eq!(filtered_candidates[0]["id"].as_u64(), Some(eligible_match.id));
    assert_eq!(filtered_candidates[0]["status"].as_str(), Some("in progress"));

    // Non-canonical duplicate report returns 409; cross-project returns 404; guest redirects to login.
    app.get(format!(
        "{}/duplicates/candidates",
        feedback_path(project.id, group_child.id)
    ))
    .acting_as(&owner)
    .await
    .assert_status(409);
    app.get(format!(
        "{}/duplicates/candidates",
        feedback_path(project.id, other_project_report.id)
    ))
    .acting_as(&owner)
    .await
    .assert_not_found();
    app.get(&candidates_url).await.assert_redirect_to("/login");

    Ok(())
}
