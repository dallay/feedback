# Deploy with Fly.io

`fly.toml` uses the pinned Margindrop `0.16.1` image. It defines separate web, queue-worker and
scheduler process groups, and runs `migrate --force` once as a release command before deploying the new
Machines. Fly passes process-group commands to the image `ENTRYPOINT`, which is why the commands
are `queue:work` and `schedule:work` rather than shell commands.

This configuration does not provision PostgreSQL. Create a Fly Managed Postgres database or use
another reachable PostgreSQL provider, then set `DATABASE_URL`, `APP_KEY`,
`WIDGET_TURNSTILE_SITE_KEY` and `WIDGET_TURNSTILE_SECRET` as Fly secrets (the widget fails
closed in production without the Turnstile keys). Use
the same `APP_KEY` for all process groups. Change the placeholder app name and `APP_URL` in
`fly.toml` before deployment. Review current Fly pricing for the web, worker, scheduler and
database Machines.

From the repository root:

```sh
flyctl launch --config deploy/fly/fly.toml --no-deploy
flyctl deploy --config deploy/fly/fly.toml
```

After the first successful deployment, open a console for the web process and run
`/usr/local/bin/feedback owner:provision`. The command prompts for the first owner. Configure an
email transport separately if owners need to send replies, and enable database backups.
