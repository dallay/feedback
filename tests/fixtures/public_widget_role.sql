-- Disposable integration test only. Do not apply these grants in production.
CREATE ROLE feedback_public_widget_test NOLOGIN NOSUPERUSER NOBYPASSRLS;
GRANT USAGE ON SCHEMA public TO feedback_public_widget_test;
GRANT SELECT ON public.projects, public.project_origins, public.feedbacks TO feedback_public_widget_test;
-- PostgreSQL requires UPDATE privilege for SELECT FOR UPDATE.
GRANT UPDATE (id) ON public.projects TO feedback_public_widget_test;
GRANT UPDATE (last_seen_at, updated_at) ON public.project_origins TO feedback_public_widget_test;
GRANT INSERT ON public.feedbacks TO feedback_public_widget_test;
GRANT USAGE ON SEQUENCE public.feedbacks_id_seq TO feedback_public_widget_test;

ALTER TABLE public.projects ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.project_origins ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.feedbacks ENABLE ROW LEVEL SECURITY;

CREATE POLICY widget_project_bootstrap ON public.projects FOR SELECT TO feedback_public_widget_test
    USING (workspace_id IS NOT NULL AND id::text = current_setting('app.widget_project_id', true));
CREATE POLICY widget_origin_bootstrap ON public.project_origins FOR SELECT TO feedback_public_widget_test
    USING (workspace_id IS NOT NULL AND project_id::text = current_setting('app.widget_project_id', true));
CREATE POLICY widget_project_lock ON public.projects FOR ALL TO feedback_public_widget_test
    USING (workspace_id::text = current_setting('app.workspace_id', true)) WITH CHECK (false);
CREATE POLICY widget_origin_presence ON public.project_origins FOR ALL TO feedback_public_widget_test
    USING (workspace_id::text = current_setting('app.workspace_id', true))
    WITH CHECK (workspace_id::text = current_setting('app.workspace_id', true));
CREATE POLICY widget_feedback_submit ON public.feedbacks FOR ALL TO feedback_public_widget_test
    USING (workspace_id::text = current_setting('app.workspace_id', true))
    WITH CHECK (workspace_id::text = current_setting('app.workspace_id', true));

SET LOCAL ROLE feedback_public_widget_test;
