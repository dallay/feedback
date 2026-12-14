# Widget write performance

GitHub Actions runs **smoke** for relevant pull requests: 20 virtual visitors each submit one message to one synthetic project. All HTTP responses must be 201, all iterations must complete, all 20 distinct messages must persist in PostgreSQL, and p95 must stay below 2 seconds. This is a regression guard, not a production capacity estimate.

In **Actions → Widget performance → Run workflow**, select **capacity** for a burst of 10,000 virtual visitors submitting once each. The job reports p95 and retains raw measurements, and fails if any of the 10,000 submissions do not succeed and persist. No latency SLO is asserted for capacity until there is an observed baseline. It measures the HTTP path on a shared runner with a debug application build and a local PostgreSQL service, not authenticated browser sessions, production topology, a sustained request rate, or 10,000 sustained connections.

Each k6 virtual user uses a different Linux loopback source address; the regular per-project, per-client-IP rate limit is unchanged. The target and widget origin are fixed loopback addresses, redirects are disabled, the database is disposable, and no mail or webhook is sent. The [k6 options reference](https://grafana.com/docs/k6/latest/using-k6/k6-options/reference/#local-ips) explains source-IP binding.
