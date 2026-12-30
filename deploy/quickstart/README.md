# Docker Compose quickstart

This quickstart uses the published Margindrop `0.16.1` container image and a pinned PostgreSQL 18
image. It does not build the application from source. Use it for a small self-hosted deployment;
the web port binds to `127.0.0.1` so a reverse proxy on the same host can provide HTTPS.

Requirements: Docker Compose v2 and OpenSSL.

```sh
cd deploy/quickstart
./prepare.sh
```

The setup script creates a private `.env` file with a new application key and database password.
It refuses to overwrite an existing file. Keep `.env` backed up and private. Set `APP_URL` in that
file to the public HTTPS URL if you use a reverse proxy. Set it before starting the services.

```sh
docker compose up -d
docker compose run --rm web owner:provision
```

Compose waits for PostgreSQL, runs migrations, then starts the web app, queue worker and scheduler.
The owner provisioning command is interactive and refuses to create another owner after one exists.
The default mailer writes to the application log; configure a mail transport separately if owners
need to send email replies.

This file is a starting point, not a hardened public-internet deployment. Configure TLS, backups,
monitoring and host firewall rules before exposing the service. Back up the `pgdata` volume before
upgrading the database image or application schema.
