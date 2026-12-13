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
5. Manually deploy the unchanged image first. Check Dokploy deployment status, then verify web
   2/2 on distinct nodes, worker and DB 1/1 on the original node, the same database volume,
   and HTTP 200 on `/up`, `/login` and `/feedback-loader.js`. Do not submit a real report.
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

## Enable private autodeploy after verification

- Rotate the service webhook before use if it has been copied to chat, screenshots, logs or
  issues. Save the new full URL as the Actions secret `MARGINDROP_DEPLOYMENT_WEBHOOK_URL`.
- Configure a dedicated Tailscale OAuth client for this repo with only auth-key issuance for a
  dedicated ephemeral deploy tag. Its tailnet grant should reach only the Dokploy host and HTTPS
  port. Do not expose Dokploy publicly or reuse a credential shared with another app.
  Save `MARGINDROP_TAILSCALE_CLIENT_ID`, `MARGINDROP_TAILSCALE_OAUTH_SECRET` and
  `MARGINDROP_TAILSCALE_TAGS` as Actions secrets.
- Enable Auto Deploy for the GitHub-backed stack in Dokploy and leave Dokploy Watch Paths empty:
  the Actions workflow filters the Compose path and sends a synthetic push with an empty commits
  list. Do not configure a direct public GitHub webhook.
- Set repository variable `MARGINDROP_AUTODEPLOY=true` only when the above setup has been verified.
  Before that, both automatic and manual runs skip the deployment job.
- Dispatch one run from `main` to verify the private webhook, then verify rollout separately in
  Dokploy/Swarm. HTTP 2xx means accepted, not healthy.
- For future releases, promote an existing GHCR version and its immutable manifest digest via
  a reviewed change to this Compose file. Publishing a tag, pushing a landing change or merging
  unrelated application code does not deploy to production. Roll back by restoring the previously
  verified pin if the database schema remains compatible; never downgrade PostgreSQL in place.

References: [Dokploy Docker Compose](https://docs.dokploy.com/docs/core/docker-compose),
[Dokploy Auto Deploy](https://docs.dokploy.com/docs/core/auto-deploy),
[Tailscale GitHub Action](https://tailscale.com/docs/integrations/github/github-action).


## Transactional email

The web tasks remain on the internal overlay with the log mailer. Only the queue worker
uses Laravel Rust's Resend HTTPS transport and the additional egress overlay; no ports are published.
Before merging the production Compose change:

1. Verify the outbound sending subdomain in Resend and create a sending-only key scoped to that domain.
2. Store the key as an external Swarm secret on the production manager. Set
   `MARGINDROP_RESEND_SECRET` in the same Dokploy service to its **name**, never the key.
3. Check that the reply queue has no unexpected pending records before enabling real delivery.
4. After rollout verify both web tasks, the queue worker and the existing database volume. Send at
   most one approved synthetic reply through the actual queue, then verify both provider delivery
   and receipt. Provider acceptance alone is not delivery.
5. Roll back by restoring the previous Compose revision. Never delete the database volume.
