SET ROLE feedback_rls_rehearsal_runtime;

-- All cases deliberately reuse the same database connection.
DO
$no_context$
    DECLARE
        t text; hits bigint;
    BEGIN
        FOREACH t IN ARRAY ARRAY ['projects','project_origins','feedbacks','feedback_notes','feedback_status_events','feedback_replies','project_webhooks','webhook_deliveries']
            LOOP
                EXECUTE format('SELECT count(*) FROM public.%I', t) INTO hits;
                IF hits <> 0 THEN
                    RAISE EXCEPTION 'without context, % exposed % rows', t, hits;
                END IF;
            END LOOP;
        BEGIN
            INSERT INTO public.feedbacks (id, workspace_id, project_id, message, status)
            VALUES (899, 801, 811, 'Must not write', 'new');
            RAISE EXCEPTION 'insert without context succeeded';
        EXCEPTION
            WHEN insufficient_privilege THEN
                NULL;
        END;
        BEGIN
            INSERT INTO public.webhook_deliveries
            (id, project_webhook_id, workspace_id, project_id, feedback_id, event_type, status,
             delivery_status, attempts)
            VALUES (883, 871, 801, 811, 831, 'feedback.submitted', 'new', 'queued', 0);
            RAISE EXCEPTION 'insert without context succeeded';
        EXCEPTION
            WHEN insufficient_privilege THEN
                NULL;
        END;
    END
$no_context$;

BEGIN;
SELECT set_config('app.workspace_id', '801', true);
DO
$workspace_a$
    DECLARE
        t text; visible bigint[];
    BEGIN
        FOREACH t IN ARRAY ARRAY ['projects','project_origins','feedbacks','feedback_notes','feedback_status_events','feedback_replies','project_webhooks','webhook_deliveries']
            LOOP
                EXECUTE format('SELECT array_agg(workspace_id ORDER BY id) FROM public.%I',
                               t) INTO visible;
                IF visible IS DISTINCT FROM ARRAY [801::bigint] THEN
                    RAISE EXCEPTION 'wrong rows for A in %', t;
                END IF;
            END LOOP;
        BEGIN
            INSERT INTO public.feedbacks (id, workspace_id, project_id, message, status)
            VALUES (899, 802, 812, 'Must not write', 'new');
            RAISE EXCEPTION 'insert with another workspace succeeded';
        EXCEPTION
            WHEN insufficient_privilege THEN
                NULL;
        END;
        BEGIN
            INSERT INTO public.feedbacks (id, workspace_id, project_id, message, status)
            VALUES (899, 801, 812, 'Must not attach', 'new');
            RAISE EXCEPTION 'cross-tenant project link succeeded';
        EXCEPTION
            WHEN foreign_key_violation THEN
                NULL;
        END;
        BEGIN
            INSERT INTO public.feedback_notes (id, workspace_id, feedback_id, body)
            VALUES (899, 801, 832, 'Must not attach');
            RAISE EXCEPTION 'cross-tenant feedback link succeeded';
        EXCEPTION
            WHEN foreign_key_violation THEN
                NULL;
        END;
        BEGIN
            INSERT INTO public.webhook_deliveries
            (id, project_webhook_id, workspace_id, project_id, feedback_id, event_type, status,
             delivery_status, attempts)
            VALUES (883, 871, 801, 812, 831, 'feedback.submitted', 'new', 'queued', 0);
            RAISE EXCEPTION 'cross-tenant project link succeeded';
        EXCEPTION
            WHEN foreign_key_violation THEN
                NULL;
        END;
        BEGIN
            INSERT INTO public.webhook_deliveries
            (id, project_webhook_id, workspace_id, project_id, feedback_id, event_type, status,
             delivery_status, attempts)
            VALUES (884, 871, 801, 811, 832, 'feedback.submitted', 'new', 'queued', 0);
            RAISE EXCEPTION 'cross-tenant feedback link succeeded';
        EXCEPTION
            WHEN foreign_key_violation THEN
                NULL;
        END;

        UPDATE public.feedbacks SET status = 'resolved' WHERE id = 832;
        IF FOUND THEN RAISE EXCEPTION 'cross-tenant update succeeded'; END IF;
        DELETE FROM public.feedback_replies WHERE id = 862;
        IF FOUND THEN RAISE EXCEPTION 'cross-tenant delete succeeded'; END IF;
        DELETE FROM public.project_webhooks WHERE id = 872;
        IF FOUND THEN RAISE EXCEPTION 'cross-tenant webhook delete succeeded'; END IF;

        INSERT INTO public.feedbacks (id, workspace_id, project_id, message, status)
        VALUES (899, 801, 811, 'Authorized write', 'new');
        INSERT INTO public.webhook_deliveries
        (id, project_webhook_id, workspace_id, project_id, feedback_id, event_type, status,
         delivery_status, attempts)
        VALUES (885, 871, 801, 811, 831, 'feedback.submitted', 'new', 'queued', 0);
    END
$workspace_a$;
COMMIT;

DO
$after_commit$
    BEGIN
        IF EXISTS (SELECT FROM public.feedbacks) OR
           EXISTS (SELECT FROM public.webhook_deliveries) THEN
            RAISE EXCEPTION 'context leaked after commit';
        END IF;
    END
$after_commit$;

BEGIN;
SELECT set_config('app.workspace_id', '802', true);
DO
$workspace_b$
    DECLARE
        t text; visible bigint[];
    BEGIN
        FOREACH t IN ARRAY ARRAY ['projects','project_origins','feedbacks','feedback_notes','feedback_status_events','feedback_replies','project_webhooks','webhook_deliveries']
            LOOP
                EXECUTE format('SELECT array_agg(workspace_id ORDER BY id) FROM public.%I',
                               t) INTO visible;
                IF visible IS DISTINCT FROM ARRAY [802::bigint] THEN
                    RAISE EXCEPTION 'wrong rows for B in %', t;
                END IF;
            END LOOP;
        IF (SELECT status FROM public.feedbacks WHERE id = 832) <> 'new' THEN
            RAISE EXCEPTION 'A changed B feedback';
        END IF;
    END
$workspace_b$;
ROLLBACK;

DO
$after_rollback$
    BEGIN
        IF EXISTS (SELECT FROM public.feedbacks) OR
           EXISTS (SELECT FROM public.webhook_deliveries) THEN
            RAISE EXCEPTION 'context leaked after rollback';
        END IF;
    END
$after_rollback$;

BEGIN;
SELECT set_config('app.workspace_id', 'invalid', true);
DO
$invalid_context$
    BEGIN
        IF EXISTS (SELECT FROM public.feedbacks) THEN
            RAISE EXCEPTION 'invalid context exposed rows';
        END IF;
        IF EXISTS (SELECT FROM public.webhook_deliveries) THEN
            RAISE EXCEPTION 'invalid context exposed webhook rows';
        END IF;
    END
$invalid_context$;
ROLLBACK;

RESET ROLE;
\echo 'AFTER: eight tables isolated; cross-tenant writes rejected; context cleared on commit and rollback'
