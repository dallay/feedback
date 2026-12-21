import unittest

from verify_pages_csp import verify

GLOBAL = "script-src 'self' https://analytics.example"
EMBED = "form-action 'self'; frame-ancestors 'self' https://embed.example"
CONFIG = f"/*\n  Content-Security-Policy: {GLOBAL}\n\n/beta/embed*\n  Content-Security-Policy: {EMBED}\n"


def headers(*policies):
    return "HTTP/2 200\r\n" + "".join(
        f"content-security-policy: {policy}\r\n" for policy in policies
    ) + "\r\n"


class PublishedCspTest(unittest.TestCase):
    def test_scopes_expected_policy_to_each_route(self):
        verify(CONFIG, headers(GLOBAL), headers(GLOBAL, EMBED))

    def test_accepts_combined_fields_and_ignores_interim_response(self):
        verify(CONFIG, headers(GLOBAL) + headers(GLOBAL), headers(f"{EMBED}, {GLOBAL}"))

    def test_rejects_missing_or_changed_embed_policy(self):
        for embed in (headers(GLOBAL), headers(GLOBAL, "frame-ancestors *")):
            with self.subTest(embed=embed), self.assertRaisesRegex(ValueError, "/beta/embed/"):
                verify(CONFIG, headers(GLOBAL), embed)

    def test_rejects_extra_homepage_policy(self):
        with self.assertRaisesRegex(ValueError, "^/:"):
            verify(CONFIG, headers(GLOBAL, EMBED), headers(GLOBAL, EMBED))

    def test_fails_if_embed_policy_is_missing_from_artifact(self):
        with self.assertRaisesRegex(ValueError, "no configured CSP"):
            verify(f"/*\n  Content-Security-Policy: {GLOBAL}\n", headers(GLOBAL), headers(GLOBAL))
