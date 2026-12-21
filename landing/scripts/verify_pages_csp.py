"""Check the response policies for the landing and its embeddable form."""

from collections import Counter
from pathlib import Path
import sys

HEADER = "content-security-policy"
RULES_BY_ROUTE = {
    "/": ("/*",),
    "/beta/embed/": ("/*", "/beta/embed*"),
}


def expected_policies(config, route):
    rules = RULES_BY_ROUTE[route]
    policies = {rule: [] for rule in rules}
    selector = None
    for line in config.splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if not line[0].isspace():
            selector = stripped
            continue
        name, _, value = stripped.partition(":")
        if selector in policies and name.lower() == HEADER and value.strip():
            policies[selector].append(value.strip())
    for rule in rules:
        if not policies[rule]:
            raise ValueError(f"{route}: no configured CSP for {rule} in _headers")
    return Counter(policy for rule in rules for policy in policies[rule])


def response_policies(headers):
    policies = []
    for line in headers.splitlines():
        if line.startswith("HTTP/"):
            policies.clear()  # curl can record an earlier CONNECT or interim response.
        name, _, value = line.partition(":")
        if name.lower() == HEADER:
            # One field containing a comma-delimited list is equivalent to multiple fields.
            policies.extend(policy.strip() for policy in value.split(","))
    return Counter(policies)


def verify(config, homepage_headers, embed_headers):
    for route, headers in zip(RULES_BY_ROUTE, (homepage_headers, embed_headers), strict=True):
        expected = expected_policies(config, route)
        actual = response_policies(headers)
        if expected != actual:
            raise ValueError(
                f"{route}: published CSP does not match _headers; "
                f"missing {list((expected - actual).elements())!r}, "
                f"unexpected {list((actual - expected).elements())!r}"
            )


if __name__ == "__main__":
    try:
        verify(
            Path("dist/_headers").read_text(encoding="utf-8"),
            Path("published-headers.txt").read_text(encoding="utf-8"),
            Path("embed-headers.txt").read_text(encoding="utf-8"),
        )
    except ValueError as exc:
        sys.exit(str(exc))
    print("Cloudflare Pages CSP verified for / and /beta/embed/.")
