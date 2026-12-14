-- Prototype only: not a Laravel migration and not shipped with the deployment.
BEGIN;
ALTER TABLE public.projects
    ALTER COLUMN workspace_id SET NOT NULL;
ALTER TABLE public.projects
    ADD UNIQUE (workspace_id, id);

DO
$schema$
    DECLARE
        t      text;
        parent text;
        fk     text;
    BEGIN
        -- Dependency order is significant: the parent must have its new workspace column already.
        FOR t, parent, fk IN VALUES ('project_origins', 'projects', 'project_id'),
                                    ('project_webhooks', 'projects', 'project_id'),
                                    ('feedbacks', 'projects', 'project_id'),
                                    ('feedback_notes', 'feedbacks', 'feedback_id'),
                                    ('feedback_status_events', 'feedbacks', 'feedback_id'),
                                    ('feedback_replies', 'feedbacks', 'feedback_id'),
                                    ('webhook_deliveries', 'project_webhooks', 'project_webhook_id')
            LOOP
                EXECUTE format(
                        'UPDATE public.%I AS child SET workspace_id = parent.workspace_id FROM public.%I AS parent WHERE child.%I = parent.id',
                        t, parent, fk
                        );
                EXECUTE format('ALTER TABLE public.%I ALTER COLUMN workspace_id SET NOT NULL', t);
                EXECUTE format(
                        'ALTER TABLE public.%I ADD FOREIGN KEY (workspace_id, %I) REFERENCES public.%I (workspace_id, id) ON DELETE CASCADE',
                        t, fk, parent
                        );
                EXECUTE format('CREATE INDEX ON public.%I (workspace_id, %I)', t, fk);
                IF t = 'feedbacks' THEN
                    ALTER TABLE public.feedbacks
                        ADD UNIQUE (workspace_id, id);
                END IF;
                IF t = 'project_webhooks' THEN
                    ALTER TABLE public.project_webhooks
                        ADD UNIQUE (workspace_id, id);
                END IF;
            END LOOP;

        ALTER TABLE public.webhook_deliveries
            ADD FOREIGN KEY (workspace_id, project_id) REFERENCES public.projects (workspace_id, id);
        ALTER TABLE public.webhook_deliveries
            ADD FOREIGN KEY (workspace_id, feedback_id) REFERENCES public.feedbacks (workspace_id, id);
        CREATE INDEX ON public.webhook_deliveries (workspace_id, project_id);
        CREATE INDEX ON public.webhook_deliveries (workspace_id, feedback_id);

        FOREACH t IN ARRAY ARRAY [
            'projects', 'project_origins', 'feedbacks', 'feedback_notes', 'feedback_status_events', 'feedback_replies',
            'project_webhooks', 'webhook_deliveries'
            ]
            LOOP
                EXECUTE format('ALTER TABLE public.%I ENABLE ROW LEVEL SECURITY', t);
                EXECUTE format('ALTER TABLE public.%I FORCE ROW LEVEL SECURITY', t);
                EXECUTE format($policy$
            CREATE POLICY workspace_isolation ON public.%I TO feedback_rls_rehearsal_runtime
            USING (workspace_id = CASE
                WHEN pg_input_is_valid(current_setting('app.workspace_id', true), 'bigint')
                THEN current_setting('app.workspace_id', true)::bigint
            END)
            WITH CHECK (workspace_id = CASE
                WHEN pg_input_is_valid(current_setting('app.workspace_id', true), 'bigint')
                THEN current_setting('app.workspace_id', true)::bigint
            END)
        $policy$, t);
            END LOOP;
    END
$schema$;
COMMIT;
