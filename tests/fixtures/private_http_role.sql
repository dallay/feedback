-- Only for Laravel's isolated, rollback-only PostgreSQL test database.
-- This is not a migration or a specification of production grants.
CREATE ROLE feedback_private_http_test NOLOGIN NOSUPERUSER NOBYPASSRLS;
GRANT USAGE ON SCHEMA public TO feedback_private_http_test;
GRANT SELECT (workspace_id) ON public.personal_workspaces TO feedback_private_http_test;
GRANT SELECT ON public.users, public.workspaces, public.workspace_memberships
    TO feedback_private_http_test;
GRANT SELECT ON public.projects, public.project_origins, public.feedbacks,
    public.feedback_notes, public.feedback_status_events, public.feedback_replies,
    public.feedback_attachments
    TO feedback_private_http_test;
GRANT INSERT ON public.feedback_notes TO feedback_private_http_test;
GRANT USAGE ON SEQUENCE public.feedback_notes_id_seq TO feedback_private_http_test;
GRANT UPDATE (deleted_at, updated_at), DELETE ON public.feedback_attachments TO feedback_private_http_test;
GRANT SELECT, INSERT, DELETE ON public.attachment_deletions TO feedback_private_http_test;
GRANT UPDATE (attempts, next_attempt_at, updated_at) ON public.attachment_deletions TO feedback_private_http_test;
GRANT USAGE ON SEQUENCE public.attachment_deletions_id_seq TO feedback_private_http_test;

DO
$policies$
    DECLARE
        t text;
        workspace_id_setting_name CONSTANT text := 'app.workspace_id';
    BEGIN
        FOREACH t IN ARRAY ARRAY [
            'projects', 'project_origins', 'feedbacks', 'feedback_notes', 'feedback_status_events', 'feedback_replies',
            'feedback_attachments', 'attachment_deletions'
            ]
            LOOP
                EXECUTE format('ALTER TABLE public.%I ENABLE ROW LEVEL SECURITY', t);
                EXECUTE format('ALTER TABLE public.%I FORCE ROW LEVEL SECURITY', t);
                EXECUTE format($policy$
            CREATE POLICY test_workspace_isolation ON public.%I TO feedback_private_http_test
            USING (workspace_id = CASE
                WHEN pg_input_is_valid(current_setting(%L, true), 'bigint')
                THEN current_setting(%L, true)::bigint
            END)
            WITH CHECK (workspace_id = CASE
                WHEN pg_input_is_valid(current_setting(%L, true), 'bigint')
                THEN current_setting(%L, true)::bigint
            END)
        $policy$, t, workspace_id_setting_name, workspace_id_setting_name, workspace_id_setting_name, workspace_id_setting_name);
            END LOOP;
    END
$policies$;

SET LOCAL ROLE feedback_private_http_test;
