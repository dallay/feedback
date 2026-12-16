\set ON_ERROR_STOP on
DO $guard$
BEGIN
    IF current_database() <> 'margindrop_upgrade_rehearsal'
        OR EXISTS (SELECT FROM users)
        OR EXISTS (SELECT FROM projects)
    THEN
        RAISE EXCEPTION 'expected the disposable rehearsal database with no application data';
    END IF;
END
$guard$;

BEGIN;
CREATE EXTENSION pgcrypto;
INSERT INTO users (id, name, email, password, created_at, updated_at)
VALUES
    (801, 'Rehearsal owner A', 'owner-a@example.test',
        crypt('rehearsal-password-a', gen_salt('bf', 4)), CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
    (802, 'Rehearsal owner B', 'owner-b@example.test',
        crypt('rehearsal-password-b', gen_salt('bf', 4)), CURRENT_TIMESTAMP, CURRENT_TIMESTAMP);
INSERT INTO workspaces (id, name, slug, created_at, updated_at)
VALUES (811, 'Rehearsal A', 'rehearsal-a', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
       (812, 'Rehearsal B', 'rehearsal-b', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP);
INSERT INTO workspace_memberships (workspace_id, user_id, role, created_at, updated_at)
VALUES (811, 801, 'owner', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
       (812, 802, 'owner', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP);
INSERT INTO projects (id, workspace_id, name, created_at, updated_at)
VALUES (821, 811, 'Project A', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
       (822, 812, 'Project B', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP);
INSERT INTO feedbacks (id, project_id, workspace_id, message, status, created_at, updated_at)
VALUES (831, 821, 811, 'Synthetic retained feedback A', 'new', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
       (832, 822, 812, 'Synthetic retained feedback B', 'new', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP);
COMMIT;
