use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    auth, beta_waitlist, dashboard, feedback, feedback_attachments, feedback_export, invitations, projects, webhooks,
    welcome, widget, workspace, workspace_lifecycle,
};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route
        .get("/embed/{project_id}", widget::embed)
        .middleware(Throttle::per_minute(60).bucket("widget-embed"));
    route.get("/feedback-loader.js", widget::loader);
    route.get("/login", auth::show_login);
    route.post("/login", auth::login).middleware(Throttle::per_minute(5));

    route.middleware(invitations::InvitationsEnabled).group(|route| {
        route.get("/invitations/accept", invitations::show_accept);
        route
            .post("/invitations/accept", invitations::redeem)
            .middleware(Throttle::per_minute(5));
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/workspaces", workspace::index);
        route.get("/workspaces/archived", workspace_lifecycle::archives);
        route
            .post("/workspaces/archived/{workspace}/restore", workspace_lifecycle::restore)
            .middleware(Throttle::per_minute(10).bucket("workspace-restore"));
        route.middleware(workspace::WorkspaceCreatorOnly).group(|route| {
            route.get("/workspaces/new", workspace::create_form);
            route.middleware(beta_waitlist::Configured).group(|route| {
                route.get("/beta-waitlist", beta_waitlist::index);
                route
                    .post("/beta-waitlist/search", beta_waitlist::search)
                    .middleware(Throttle::per_minute(30));
                route
                    .post("/beta-waitlist/discard", beta_waitlist::discard)
                    .middleware(Throttle::per_minute(10));
                route
                    .post("/beta-waitlist/invite", beta_waitlist::invite)
                    .middleware(Throttle::per_minute(10));
            });
            route
                .post("/workspaces", workspace::create)
                .middleware(Throttle::per_minute(5));
        });
        private_routes(route);
        route.prefix("/w/{workspace}").group(|route| {
            private_routes(route);
            route.get("/settings", workspace_lifecycle::settings);
            route.post("/settings/rename", workspace_lifecycle::rename);
            route.post("/settings/leave", workspace_lifecycle::leave);
            route.post("/settings/members/remove", workspace_lifecycle::remove);
            route.post("/settings/members/transfer", workspace_lifecycle::transfer);
            route
                .post("/settings/delete", workspace_lifecycle::delete)
                .middleware(Throttle::per_minute(5).bucket("workspace-delete"));
            route.middleware(invitations::InvitationsEnabled).group(|route| {
                route.get("/invitations", invitations::index);
                route
                    .post("/invitations", invitations::store)
                    .middleware(Throttle::per_minute(5));
                route.delete("/invitations/{invitation_id}", invitations::revoke);
            });
        });
        route.post("/logout", auth::logout);
    });

    route.fallback(async || laravel::abort(404));
}

fn private_routes(route: &mut Router) {
    route.get("/dashboard", dashboard::show);
    route
        .get("/dashboard/export", feedback_export::dashboard)
        .middleware(Throttle::per_minute(10).bucket("feedback-export"));
    route.get("/projects", projects::index);
    route.get("/projects/{project_id}", projects::show);
    route
        .get("/projects/{project_id}/export", feedback_export::project)
        .middleware(Throttle::per_minute(10).bucket("feedback-export"));
    route.post("/projects", projects::store);
    route.post("/projects/{project_id}/origins", projects::store_origin);
    route.patch("/projects/{project_id}/appearance", projects::update_appearance);
    route.patch("/projects/{project_id}/trackers", projects::update_trackers);
    route.post("/projects/{project_id}/webhooks", webhooks::store);
    route.post("/projects/{project_id}/webhooks/rotate-secret", webhooks::rotate_secret);
    route.delete("/projects/{project_id}/webhooks", webhooks::disable);
    route.post(
        "/projects/{project_id}/webhooks/deliveries/{delivery_id}/retry",
        webhooks::retry_delivery,
    );
    route.delete("/projects/{project_id}/origins/{origin_id}", projects::destroy_origin);
    route.get("/projects/{project_id}/feedback/{feedback_id}", feedback::show);
    route.get(
        "/projects/{project_id}/feedback/{feedback_id}/attachment",
        feedback_attachments::show,
    );
    route.delete(
        "/projects/{project_id}/feedback/{feedback_id}/attachment",
        feedback_attachments::destroy,
    );
    route.post(
        "/projects/{project_id}/feedback/{feedback_id}/notes",
        feedback::store_note,
    );
    route
        .post(
            "/projects/{project_id}/feedback/{feedback_id}/replies",
            feedback::store_reply,
        )
        .middleware(Throttle::per_minute(5).bucket("feedback-replies"));
    route.patch(
        "/projects/{project_id}/feedback/{feedback_id}/issue-link",
        feedback::update_issue_link,
    );
    route
        .patch(
            "/projects/{project_id}/feedback/{feedback_id}/status",
            feedback::update_status,
        )
        .middleware(Throttle::per_minute(60).bucket("feedback-status"));
    route.get(
        "/projects/{project_id}/feedback/{feedback_id}/duplicates/candidates",
        feedback::search_duplicate_candidates,
    );
    route.post(
        "/projects/{project_id}/feedback/{feedback_id}/duplicates",
        feedback::link_duplicate,
    );
    route.delete(
        "/projects/{project_id}/feedback/{feedback_id}/duplicates/{related_feedback_id}",
        feedback::unlink_duplicate,
    );
}
