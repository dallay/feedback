# Deploy with Render

The repository root contains a Render Blueprint in `render.yaml`. The Render button on the landing
page opens that Blueprint. It creates a web service, a queue worker, a scheduler and PostgreSQL
from the pinned `0.16.1` container image.

The Blueprint uses paid `0.5c-512mb` app services and a persistent PostgreSQL plan. Review Render's
current pricing and the plan choices before approving deployment. The database and app services
are placed in Frankfurt. The Blueprint prompts for `APP_KEY` on the web service; the worker and
scheduler reference the same key. It also references the managed database URL and runs migrations
before the web service starts. The worker and scheduler depend on the web service's `APP_URL`, so
they start after that migration step succeeds.

Generate the key with `openssl rand -base64 32` and enter it as `base64:<generated-value>` when
Render requests `APP_KEY`. Keep the key private and use the same value for all three app services.

After the Blueprint finishes:

1. Open the Render Shell for `margindrop-web` and run `/usr/local/bin/feedback owner:provision`.
   This command is interactive and creates the first owner account.
2. Verify the service's generated HTTPS URL and `/up` health endpoint.
3. Configure a custom domain and update `APP_URL` if you use one.
4. Configure an email transport if owners need to send replies. The default mailer writes to logs.
5. Set up database backups and review the provider's recovery options.

The Blueprint does not create resources until an operator approves deployment in Render. Service
plans and pricing can change; confirm the current cost in the Render dashboard.
