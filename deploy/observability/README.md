# Margindrop observability

Before: operators could check `/up` and inspect container logs, but could not compare HTTP
traffic, errors or latency across web replicas. After:

```text
Web task A ─┐
            ├─ bearer-protected scrape on the private overlay → Prometheus → Grafana
Web task B ─┘
Docker stdout/stderr → existing Alloy collector, where installed → existing Loki
```

The application dashboard remains for workspace feedback. This Grafana dashboard is for
operators: healthy scrape targets, request rate, 5xx ratio and p95 request latency. The
HTTP metrics count responses observed by the app, not failures at Cloudflare or Traefik.
`/up` and `/metrics` are excluded from traffic. Paths are mapped to fixed route groups
and statuses to classes. Raw URLs, query strings, emails, workspace IDs and payloads are
never exported. No new tracing or log destinations are enabled. This baseline does not
measure queue lag or PostgreSQL performance.

## Production rollout

1. Promote a release containing the instrumentation through the normal release workflow.
   Do not merge a production Compose change or roll the application just to import a dashboard.
2. On Fénix, verify the existing Prometheus/Grafana deployment and use its durable configuration.
   Preserve existing jobs, alert rules and data sources. Attach the scraper to the existing
   internal Margindrop overlay via reviewed infrastructure configuration. Do not mount the
   Docker socket for discovery, publish an extra port or scrape the public hostname. Ensure
   the network transport is private and encrypted between nodes before sending credentials.
3. Generate a dedicated random 32-byte bearer token (64 hexadecimal characters). Keep the
   raw token in a secret mounted **only** on the scraper at
   `/run/secrets/margindrop_metrics_token`, readable by its service account. Set
   `MARGINDROP_METRICS_TOKEN_SHA256` on both **web** tasks to the hex SHA-256 digest of the
   token without a trailing newline. The application stores only the digest. Missing or
   malformed digest leaves the endpoint disabled. Block public ingress to `/metrics` even
   though the endpoint independently rejects missing or invalid credentials.
4. Copy the job from [prometheus.example.yml](prometheus.example.yml), replacing the sample
   DNS name with `tasks.<existing Swarm web service name>` and merge [alerts.yml](alerts.yml)
   into the existing rules. DNS discovery avoids scraping only one replica through the VIP.
   Check the config before reload. Use the existing alert routing if available; do not turn
   on outbound notifications until alert routing has been verified.
5. Import [grafana-dashboard.json](grafana-dashboard.json) into the private Grafana and select
   the existing Prometheus data source. Verify **2 distinct healthy targets**, HTTP request
   counts after a harmless request, p95 and 5xx queries, and a public `/metrics` response that
   cannot return metrics. Use Grafana Explore with the verified `service` label for Loki;
   Alloy on one node only sees the local containers unless another collector is configured.
6. Rollback: remove the scrape/alert job and web digest setting; keep the existing metrics
   data and unrelated jobs. Rotate the token if it was exposed. Prometheus connectivity
   is not required for Margindrop to handle requests.

## Validate

```sh
cargo test --locked --test observability
promtool check config --syntax-only deploy/observability/prometheus.example.yml
promtool test rules deploy/observability/alerts.test.yml
```

References: [Prometheus instrumentation](https://prometheus.io/docs/practices/instrumentation/),
[Prometheus configuration](https://prometheus.io/docs/prometheus/latest/configuration/configuration/),
[Grafana Prometheus data source](https://grafana.com/docs/grafana/latest/datasources/prometheus/).
