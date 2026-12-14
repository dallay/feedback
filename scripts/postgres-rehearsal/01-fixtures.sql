-- Only the isolated database created by the rehearsal runner may be altered.
DO
$guard$
    BEGIN
        IF current_database() <> 'feedback_rls_rehearsal'
            OR EXISTS (SELECT FROM public.projects)
            OR EXISTS (SELECT FROM public.users)
            OR EXISTS (SELECT FROM pg_roles WHERE rolname = 'feedback_rls_rehearsal_runtime')
        THEN
            RAISE EXCEPTION 'expected a fresh disposable rehearsal database and cluster';
        END IF;
    END
$guard$;

INSERT INTO public.workspaces (id, name, slug)
VALUES (801, 'Rehearsal A', 'rehearsal-a'),
       (802, 'Rehearsal B', 'rehearsal-b');
INSERT INTO public.projects (id, workspace_id, name)
VALUES (811, 801, 'A'),
       (812, 802, 'B');
INSERT INTO public.project_origins (id, project_id, origin)
VALUES (821, 811, 'https://a.example.test'),
       (822, 812, 'https://b.example.test');
INSERT INTO public.feedbacks (id, project_id, message, status)
VALUES (831, 811, 'A', 'new'),
       (832, 812, 'B', 'new');
INSERT INTO public.feedback_notes (id, feedback_id, body)
VALUES (841, 831, 'A'),
       (842, 832, 'B');
INSERT INTO public.feedback_status_events (id, feedback_id, previous_status, new_status)
VALUES (851, 831, 'new', 'reviewing'),
       (852, 832, 'new', 'reviewing');
INSERT INTO public.feedback_replies (id, feedback_id, idempotency_key, to_email, subject, body,
                                     status, delivery_attempts)
VALUES (861, 831, 'a', 'a@example.test', 'A', 'A', 'queued', 0),
       (862, 832, 'b', 'b@example.test', 'B', 'B', 'queued', 0);
INSERT INTO public.project_webhooks (id, workspace_id, project_id, endpoint_url, secret_ciphertext,
                                     active)
VALUES (871, 801, 811, 'https://a.example.test/events', 'ciphertext-a', true),
       (872, 802, 812, 'https://b.example.test/events', 'ciphertext-b', true);
INSERT INTO public.webhook_deliveries
(id, project_webhook_id, workspace_id, project_id, feedback_id, event_type, category, status,
 delivery_status, attempts)
VALUES (881, 871, 801, 811, 831, 'feedback.submitted', 'bug', 'new', 'queued', 0),
       (882, 872, 802, 812, 832, 'feedback.submitted', 'bug', 'new', 'queued', 0);

CREATE ROLE feedback_rls_rehearsal_runtime NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOBYPASSRLS;
GRANT USAGE ON SCHEMA public TO feedback_rls_rehearsal_runtime;
GRANT SELECT, INSERT, UPDATE, DELETE ON
    public.projects, public.project_origins, public.feedbacks, public.feedback_notes,
    public.feedback_status_events, public.feedback_replies, public.project_webhooks,
    public.webhook_deliveries
    TO feedback_rls_rehearsal_runtime;

-- Before: the same non-owner role can read both workspaces through the existing schema.
SET ROLE feedback_rls_rehearsal_runtime;
DO
$baseline$
    BEGIN
        IF (SELECT count(*) FROM public.feedbacks) <> 2
            OR (SELECT count(*) FROM public.feedback_replies) <> 2
            OR (SELECT count(*) FROM public.project_webhooks) <> 2
            OR (SELECT count(*) FROM public.webhook_deliveries) <> 2 THEN
            RAISE EXCEPTION 'baseline must contain and expose both synthetic tenants';
        END IF;
    END
$baseline$;
RESET ROLE;
\echo 'BEFORE: existing schema exposes two tenants to the rehearsal role'
