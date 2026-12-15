# Deploy with Coolify

Use the Compose file in `deploy/quickstart/docker-compose.yml` as a Git-backed Coolify Compose
application. It runs the published image, PostgreSQL, migrations, the queue worker and the
scheduler. It does not build the application from source.

1. Create a Git-based application from `https://github.com/dallay/feedback`.
2. Select **Docker Compose** as the build strategy and set the base directory to
   `deploy/quickstart`.
3. Add `APP_KEY`, `DB_PASSWORD` and `APP_URL` in the Coolify environment settings. Set `APP_KEY`
   to `base64:<output of openssl rand -base64 32>` and generate a 64-character hexadecimal database
   password. Keep the same values across all app services and redeploys. Set `APP_URL` to the
   HTTPS domain configured in Coolify.
4. Attach the Coolify domain to the `web` service on port `8000`. The PostgreSQL volume is named
   `pgdata`; keep it when updating or redeploying.
5. After the first successful deployment, open a shell for `web` and run
   `/usr/local/bin/feedback owner:provision` to create the first owner.

The Compose file binds the host port to `127.0.0.1` and keeps the database without a published
host port. Configure and verify Coolify's proxy route before exposing the app. The default mailer
writes to logs; configure a mail transport to send replies.

This is a repository Compose deployment, not a Coolify marketplace service template. Coolify's
documented one-click service catalog requires an upstream template contribution, a matching docs
contribution, and at least 1,000 repository stars. External service contributions are currently
paused with no published resume date.
