import re
import unittest
from pathlib import Path


REPOSITORY_ROOT = Path(__file__).resolve().parents[1]


def resolved_versions(lockfile: str, package: str) -> set[tuple[int, int, int]]:
    contents = (REPOSITORY_ROOT / lockfile).read_text(encoding="utf-8")
    entries = re.findall(
        rf"^  {re.escape(package)}@(\d+\.\d+\.\d+)(?:\([^)]*\))?:$",
        contents,
        re.MULTILINE,
    )
    return {tuple(int(part) for part in version.split(".")) for version in entries}


class DependencyAlertLocksTest(unittest.TestCase):
    def assert_package_is_patched(
        self,
        lockfile: str,
        package: str,
        vulnerable_from: tuple[int, int, int],
        first_patched: tuple[int, int, int],
    ) -> None:
        versions = resolved_versions(lockfile, package)
        self.assertTrue(versions, f"No {package} resolution found in {lockfile}")
        self.assertTrue(
            any(version >= first_patched for version in versions),
            f"{package} in {lockfile} does not resolve to {first_patched} or later",
        )
        vulnerable = sorted(
            version for version in versions if vulnerable_from <= version < first_patched
        )
        self.assertEqual(
            [],
            vulnerable,
            f"Vulnerable {package} versions remain in {lockfile}: {vulnerable}",
        )

    def test_katex_is_outside_the_advisory_range(self) -> None:
        self.assert_package_is_patched("pnpm-lock.yaml", "katex", (0, 11, 0), (0, 18, 2))

    def test_minimatch_is_outside_the_advisory_ranges(self) -> None:
        self.assert_package_is_patched("pnpm-lock.yaml", "minimatch", (7, 0, 0), (11, 0, 10))

    def test_css_what_is_outside_the_advisory_ranges(self) -> None:
        self.assert_package_is_patched("landing/pnpm-lock.yaml", "css-what", (2, 0, 0), (8, 1, 0))


if __name__ == "__main__":
    unittest.main()