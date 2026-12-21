from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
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
    def test_cli_reads_fixed_deploy_inputs(self):
        script = Path(__file__).with_name("verify_pages_csp.py").resolve()
        with TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "dist").mkdir()
            (root / "dist" / "_headers").write_text(CONFIG, encoding="utf-8")
            (root / "published-headers.txt").write_text(headers(GLOBAL), encoding="utf-8")
            (root / "embed-headers.txt").write_text(headers(GLOBAL, EMBED), encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(script)], cwd=root, capture_output=True, text=True, check=False
            )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Cloudflare Pages CSP verified", result.stdout)

    def test_scopes_expected_policy_to_each_route(self):
        verify(CONFIG, headers(GLOBAL), headers(GLOBAL, EMBED))

    def test_accepts_combined_fields_and_ignores_interim_response(self):
        verify(CONFIG, headers(GLOBAL) + headers(GLOBAL), headers(f"{EMBED}, {GLOBAL}"))

    def test_rejects_missing_or_changed_embed_policy(self):
        homepage = headers(GLOBAL)
        for embed in (headers(GLOBAL), headers(GLOBAL, "frame-ancestors *")):
            with self.subTest(embed=embed), self.assertRaisesRegex(ValueError, "/beta/embed/"):
                verify(CONFIG, homepage, embed)

    def test_rejects_extra_homepage_policy(self):
        response = headers(GLOBAL, EMBED)
        with self.assertRaisesRegex(ValueError, "^/:"):
            verify(CONFIG, response, response)

    def test_fails_if_embed_policy_is_missing_from_artifact(self):
        config = f"/*\n  Content-Security-Policy: {GLOBAL}\n"
        response = headers(GLOBAL)
        with self.assertRaisesRegex(ValueError, "no configured CSP"):
            verify(config, response, response)
