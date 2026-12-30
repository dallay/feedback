-- Disposable integration test only. Do not apply these grants in production.
CREATE ROLE feedback_public_widget_test NOLOGIN NOSUPERUSER NOBYPASSRLS;
GRANT USAGE ON SCHEMA public TO feedback_public_widget_test;
GRANT SELECT (id, archived_at) ON public.workspaces TO feedback_public_widget_test;
GRANT UPDATE (id) ON public.workspaces TO feedback_public_widget_test;
GRANT SELECT ON public.projects, public.project_origins, public.feedbacks, public.feedback_attachments TO feedback_public_widget_test;
GRANT SELECT (id, workspace_id, project_id, active) ON public.project_webhooks TO feedback_public_widget_test;
GRANT SELECT (id) ON public.webhook_deliveries TO feedback_public_widget_test;
-- PostgreSQL requires UPDATE privilege for SELECT FOR UPDATE.
GRANT UPDATE (id) ON public.projects TO feedback_public_widget_test;
GRANT UPDATE (last_seen_at, updated_at) ON public.project_origins TO feedback_public_widget_test;
GRANT INSERT ON public.feedbacks TO feedback_public_widget_test;
GRANT USAGE ON SEQUENCE public.feedbacks_id_seq TO feedback_public_widget_test;
GRANT INSERT ON public.feedback_attachments TO feedback_public_widget_test;
GRANT USAGE ON SEQUENCE public.feedback_attachments_id_seq TO feedback_public_widget_test;
GRANT SELECT, INSERT, DELETE ON public.attachment_deletions TO feedback_public_widget_test;
GRANT USAGE ON SEQUENCE public.attachment_deletions_id_seq TO feedback_public_widget_test;
GRANT INSERT ON public.webhook_deliveries TO feedback_public_widget_test;
GRANT USAGE ON SEQUENCE public.webhook_deliveries_id_seq TO feedback_public_widget_test;

ALTER TABLE public.workspaces ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.projects ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.project_origins ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.feedbacks ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.feedback_attachments ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.attachment_deletions ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.project_webhooks ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.webhook_deliveries ENABLE ROW LEVEL SECURITY;

DO $policies$
DECLARE
    workspace_id_setting_name CONSTANT text := 'app.workspace_id';
    widget_project_id_setting_name CONSTANT text := 'app.widget_project_id';
BEGIN
    EXECUTE format($policy$
        CREATE POLICY widget_workspace_lookup ON public.workspaces FOR ALL TO feedback_public_widget_test
        USING (
            id::text = current_setting(%L, true)
            OR EXISTS (SELECT 1 FROM public.projects WHERE projects.workspace_id = workspaces.id)
        ) WITH CHECK (false)
    $policy$, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_project_bootstrap ON public.projects FOR SELECT TO feedback_public_widget_test
        USING (workspace_id IS NOT NULL AND id::text = current_setting(%L, true))
    $policy$, widget_project_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_origin_bootstrap ON public.project_origins FOR SELECT TO feedback_public_widget_test
        USING (workspace_id IS NOT NULL AND project_id::text = current_setting(%L, true))
    $policy$, widget_project_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_project_lock ON public.projects FOR ALL TO feedback_public_widget_test
        USING (workspace_id::text = current_setting(%L, true)) WITH CHECK (false)
    $policy$, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_origin_presence ON public.project_origins FOR ALL TO feedback_public_widget_test
        USING (workspace_id::text = current_setting(%L, true))
        WITH CHECK (workspace_id::text = current_setting(%L, true))
    $policy$, workspace_id_setting_name, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_feedback_submit ON public.feedbacks FOR ALL TO feedback_public_widget_test
        USING (workspace_id::text = current_setting(%L, true))
        WITH CHECK (workspace_id::text = current_setting(%L, true))
    $policy$, workspace_id_setting_name, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_feedback_attachment_submit ON public.feedback_attachments FOR ALL TO feedback_public_widget_test
        USING (workspace_id::text = current_setting(%L, true))
        WITH CHECK (workspace_id::text = current_setting(%L, true))
    $policy$, workspace_id_setting_name, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_attachment_upload_lease ON public.attachment_deletions FOR ALL TO feedback_public_widget_test
        USING (workspace_id::text = current_setting(%L, true) AND state = 'upload_lease')
        WITH CHECK (workspace_id::text = current_setting(%L, true) AND state = 'upload_lease')
    $policy$, workspace_id_setting_name, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_webhook_lookup ON public.project_webhooks FOR SELECT TO feedback_public_widget_test
        USING (workspace_id::text = current_setting(%L, true))
    $policy$, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_delivery_id_return ON public.webhook_deliveries FOR SELECT TO feedback_public_widget_test
        USING (workspace_id::text = current_setting(%L, true))
    $policy$, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY widget_delivery_submit ON public.webhook_deliveries FOR INSERT TO feedback_public_widget_test
        WITH CHECK (workspace_id::text = current_setting(%L, true))
    $policy$, workspace_id_setting_name);
END
$policies$;

SET LOCAL ROLE feedback_public_widget_test;
