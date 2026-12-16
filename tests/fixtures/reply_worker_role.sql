-- Disposable integration test only. Do not apply these grants in production.
CREATE ROLE feedback_reply_worker_test NOLOGIN NOSUPERUSER NOBYPASSRLS;
GRANT USAGE ON SCHEMA public TO feedback_reply_worker_test;
GRANT SELECT (id, slug, archived_at) ON public.workspaces TO feedback_reply_worker_test;
ALTER TABLE public.workspaces
    ENABLE ROW LEVEL SECURITY;
CREATE POLICY worker_legacy_workspace ON public.workspaces FOR SELECT TO feedback_reply_worker_test
    USING (slug = 'legacy' OR id::text = current_setting('app.workspace_id', true));

GRANT SELECT ON public.projects, public.feedbacks, public.feedback_replies TO feedback_reply_worker_test;
-- Joined row locks require an UPDATE grant; neither table permits writes under these policies.
GRANT UPDATE (id) ON public.projects, public.feedbacks TO feedback_reply_worker_test;
GRANT UPDATE (status, delivery_attempts, delivery_started_at, provider_message_id, failure_detail,
              sent_at, updated_at) ON public.feedback_replies TO feedback_reply_worker_test;

ALTER TABLE public.projects
    ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.feedbacks
    ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.feedback_replies
    ENABLE ROW LEVEL SECURITY;
DO $policies$
DECLARE
    workspace_id_setting_name CONSTANT text := 'app.workspace_id';
BEGIN
    EXECUTE format($policy$
        CREATE POLICY worker_projects ON public.projects FOR ALL TO feedback_reply_worker_test
        USING (workspace_id::text = current_setting(%L, true)) WITH CHECK (false)
    $policy$, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY worker_feedbacks ON public.feedbacks FOR ALL TO feedback_reply_worker_test
        USING (workspace_id::text = current_setting(%L, true)) WITH CHECK (false)
    $policy$, workspace_id_setting_name);
    EXECUTE format($policy$
        CREATE POLICY worker_replies ON public.feedback_replies FOR ALL TO feedback_reply_worker_test
        USING (workspace_id::text = current_setting(%L, true))
        WITH CHECK (workspace_id::text = current_setting(%L, true))
    $policy$, workspace_id_setting_name, workspace_id_setting_name);
END
$policies$;

SET LOCAL ROLE feedback_reply_worker_test;
