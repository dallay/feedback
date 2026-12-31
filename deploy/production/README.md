# Deploy Margindrop with Dokploy

## What changes

Before: Dokploy stores the production Swarm stack as raw Compose; an operator edits it in the UI.
After: the existing stack reads `deploy/production/docker-compose.yml` from `dallay/feedback:main`.
The first cutover keeps the current application and PostgreSQL image digests, service keys,
two web replicas, stateful placement, private overlay, health checks, and existing domain routing.
The static landing continues to deploy separately to Cloudflare Pages.

```text
Reviewed production Compose change → GitHub Actions → ephemeral Tailscale node
    → service-scoped Dokploy webhook → existing Swarm stack pulls Git and rolls out
```

## Initial cutover (manual)

1. Export the current raw Compose privately, record the stack name, image digests, service replica
   counts, network ID and PostgreSQL volume/source node. Confirm a recoverable PostgreSQL backup.
2. In the **same Compose service**, keep the Docker Stack type, stack name, runtime settings
   and existing domain/routing. Set the GitHub source to `dallay/feedback`, branch `main`,
   path `./deploy/production/docker-compose.yml`. Do not create a replacement service or stack.
3. Set `MARGINDROP_STATEFUL_NODE` to the current PostgreSQL node hostname;
   set `MARGINDROP_APP_KEY_SECRET` and `MARGINDROP_DB_PASSWORD_SECRET` to the existing external
   Swarm secret **names**, not their contents. Preserve the environment, network and
   volume. Do not copy secret values or production infrastructure identifiers into Git.
4. Before redeploying, inspect the rendered Stack spec with the same environment variables and
   compare it with the original. Confirm the same PostgreSQL digest, node and volume mount, same
   secrets and existing Traefik routing. Abort if any identity changes unexpectedly.
5. Manually deploy the unchanged image first. Check Dokploy deployment status, then verify `web`
   2/2 on distinct nodes, `worker` 1/1 and `db` 1/1 on the original node, `scheduler` 1/1, the
   same database volume, and HTTP 200 on `/up`, `/login` and `/feedback-loader.js`. Do not submit
   a real report.
   If the source migration fails, revert to the exported raw Compose on the same service.
   Never delete the stack, secrets, or volume to roll back.

Local Stack syntax validation (sample names, no production access):

```sh
MARGINDROP_STATEFUL_NODE=sample-manager \
MARGINDROP_APP_KEY_SECRET=sample_app_key \
MARGINDROP_DB_PASSWORD_SECRET=sample_db_password \
MARGINDROP_RESEND_SECRET=sample_resend_key \
docker stack config --compose-file deploy/production/docker-compose.yml
actionlint .github/workflows/private-autodeploy.yml
```

## Promote a release to production

```text
Release Please PR merge → stable tag → Release dispatch on main → tag CI and image smoke test
    → registry publication and digest verification → signed Compose-only promotion PR
    → human merge + successful main CI → private Dokploy webhook from Fénix
```

The release workflow never deploys or pushes to `main`. Its GitHub App opens at most one PR per
version and changes only the shared `&application` image pin for `web`, `worker`, and `scheduler`.
It refuses to rewind the version or silently replace a digest for the same version. Compose-only changes are excluded from Release Please so
merging
a promotion does not create another application release. Existing releases are not automatically
backfilled when this automation is first installed. If the dispatch fails after the stable release
is created, run **Release** manually on `main` with that exact tag as `release_tag`. The tag selects
the source commit to build, not the workflow definition.

Each release gets its own promotion branch. A successful CI run for the current head of a newer
image-only bot PR retires older image-only bot promotions with a link to the successor. A build
in progress, a failed candidate, a non-bot PR, or an older PR that carries other changes is not
retired. Branches are not deleted. A human still reviews the chosen version, confirms migration
and rollback compatibility, and merges it.

If publication completed but promotion failed, run **Retry production promotion** on `main`
with the stable tag and the original **Release** workflow run ID. It verifies the original
tag/CI and image-smoke results (and successful publication for a main dispatch), checks GHCR's immutable digest and both architectures' revision
and version, and proposes the existing image without rebuilding, republishing, or deploying.
The retry does not treat the moving `:latest` alias as a deployment source.

The production service uses a local poller on Fénix, not the optional GitHub Actions → Tailscale
runner. Keep `MARGINDROP_AUTODEPLOY` unset for this installation. The local poller checks the
production
Compose file on `main` every five minutes and waits for successful main CI on the same Compose.
Dokploy stays on the private network; the scoped webhook credential is stored only on Fénix.

After merge, distinguish webhook acceptance from a healthy rollout: check the latest check timestamp
and whether a request remains pending, then verify Dokploy marked the rollout done, `web` 2/2 on
distinct nodes, `worker` 1/1, `scheduler` 1/1, the requested image digest on all three app services
(`web`, `worker`, and `scheduler`), healthy `scheduler` log activity for `webhooks:recover` and
`workspaces:purge-expired`, the unchanged database volume, and HTTP 200 on `/up`, `/login` and
`/feedback-loader.js`. An ambiguous webhook outcome pauses further
requests until an operator checks Dokploy; do not blindly retry. To roll back, restore the previous
reviewed Compose pin after confirming database schema compatibility. Never downgrade PostgreSQL in
place.

References: [Dokploy Docker Compose](https://docs.dokploy.com/docs/core/docker-compose),
[Dokploy Auto Deploy](https://docs.dokploy.com/docs/core/auto-deploy).

### Upgrade rehearsal

The container CI job runs more than the fresh-install smoke: it starts the image pinned in the
base commit against disposable PostgreSQL 18, seeds two synthetic workspaces, and verifies both
owners can sign in and read only their own report. It stops the old container, applies candidate
migrations to the **same database**, and repeats the checks in fresh sessions without provisioning
or seeding again.

For a promotion, the candidate is the exact GHCR image digest in the proposed Compose file.
For other changes, it is the image already built by CI. The rehearsal does not use production
data, attach to production networks, start a mail worker, or verify downgrade safety.

Run locally from the candidate checkout with Docker, Bash and OpenSSL:

```sh
docker build --tag feedback:upgrade-candidate .
bash scripts/test-container-upgrade.sh feedback:upgrade-candidate <base-commit>
```

## Transactional email

The web tasks remain on the internal overlay with the log mailer. Only the queue worker
uses Laravel Rust's Resend HTTPS transport and the additional egress overlay; no ports are
published.
Before merging the production Compose change:

1. Verify the outbound sending subdomain in Resend and create a sending-only key scoped to that
   domain.
2. Store the key as an external Swarm secret on the production manager. Set
   `MARGINDROP_RESEND_SECRET` in the same Dokploy service to its **name**, never the key.
3. Check that the reply queue has no unexpected pending records before enabling real delivery.
4. After rollout verify both `web` tasks (`2/2`), the queue `worker` (`1/1`), `scheduler` (`1/1`),
   and the existing database volume. Send at most one approved synthetic reply through the actual
   queue, then verify both provider delivery and receipt. Provider acceptance alone is not delivery.
5. Roll back by restoring the previous Compose revision. Never delete the database volume.

## Collaboration invitation pilot

Production Compose (`deploy/production/docker-compose.yml`) enables
`WORKSPACE_INVITATIONS_ENABLED: 'true'` on both `web` and `worker`, using the
same application image and the database queue. Keep Resend credentials and
egress worker-only. The feature exposes invitation management to workspace
owners and accepts only token-bound enrollment. Public registration remains
closed; when an invitation creates a new account, enrollment atomically
provisions one private personal workspace alongside the invited team
membership (see [personal workspace onboarding](../../docs/personal-workspace.md)).

Before any invitation rollout or re-enablement, check the invitation
migrations and confirm there are no unexpected pending invitation jobs. Prefer
the worker-first rollout, then confirm both web replicas, the worker, `/up`
and `/invitations/accept`. Use a separately approved test recipient to verify
delivery and acceptance before inviting new pilot participants. To suspend
invitations, set `WORKSPACE_INVITATIONS_ENABLED: 'false'` on both `web` and
`worker`, update this runbook, and roll the worker; do not change the image or
database volume.
