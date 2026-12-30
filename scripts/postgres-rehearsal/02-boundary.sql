-- Prototype only: not a Laravel migration and not shipped with the deployment.
BEGIN;
ALTER TABLE public.projects ALTER COLUMN workspace_id SET NOT NULL;
ALTER TABLE public.projects ADD UNIQUE (workspace_id, id);

DO $schema$
DECLARE
    t text;
    parent text;
    fk text;
    projects_table_name CONSTANT text := 'projects';
    project_webhooks_table_name CONSTANT text := 'project_webhooks';
    project_id_column_name CONSTANT text := 'project_id';
    feedback_id_column_name CONSTANT text := 'feedback_id';
    feedbacks_table_name CONSTANT text := 'feedbacks';
    workspace_id_setting_name CONSTANT text := 'app.workspace_id';
BEGIN
    -- Dependency order is significant: the parent must have its new workspace column already.
    FOR t, parent, fk IN VALUES
        ('project_origins', projects_table_name, project_id_column_name),
        (project_webhooks_table_name, projects_table_name, project_id_column_name),
        (feedbacks_table_name, projects_table_name, project_id_column_name),
        ('feedback_notes', feedbacks_table_name, feedback_id_column_name),
        ('feedback_status_events', feedbacks_table_name, feedback_id_column_name),
        ('feedback_replies', feedbacks_table_name, feedback_id_column_name),
        ('feedback_attachments', feedbacks_table_name, feedback_id_column_name),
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
        IF t = feedbacks_table_name THEN
            ALTER TABLE public.feedbacks ADD UNIQUE (workspace_id, id);
        END IF;
        IF t = project_webhooks_table_name THEN
            ALTER TABLE public.project_webhooks ADD UNIQUE (workspace_id, id);
        END IF;
    END LOOP;

    ALTER TABLE public.webhook_deliveries
        ADD FOREIGN KEY (workspace_id, project_id) REFERENCES public.projects (workspace_id, id);
    ALTER TABLE public.webhook_deliveries
        ADD FOREIGN KEY (workspace_id, feedback_id) REFERENCES public.feedbacks (workspace_id, id);
    CREATE INDEX ON public.webhook_deliveries (workspace_id, project_id);
    CREATE INDEX ON public.webhook_deliveries (workspace_id, feedback_id);

    FOREACH t IN ARRAY ARRAY[
        projects_table_name, 'project_origins', feedbacks_table_name, 'feedback_notes', 'feedback_status_events', 'feedback_replies',
        'feedback_attachments', 'attachment_deletions', project_webhooks_table_name, 'webhook_deliveries'
    ]
    LOOP
        EXECUTE format('ALTER TABLE public.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('ALTER TABLE public.%I FORCE ROW LEVEL SECURITY', t);
        EXECUTE format($policy$
            CREATE POLICY workspace_isolation ON public.%I TO feedback_rls_rehearsal_runtime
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
$schema$;
COMMIT;
