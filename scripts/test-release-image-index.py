"""Contract tests for combining architecture artifacts without registry writes."""

import hashlib
import io
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("release-image-index.py")
INDEX = "application/vnd.oci.image.index.v1+json"
MANIFEST = "application/vnd.oci.image.manifest.v1+json"


def artifact(path, arch, *, corrupt=False, extra_platform=False):
    blobs = {}

    def add(data, media, **metadata):
        raw = json.dumps(data).encode()
        digest = hashlib.sha256(raw).hexdigest()
        blobs[f"blobs/sha256/{digest}"] = raw
        return dict(mediaType=media, digest=f"sha256:{digest}", size=len(raw), **metadata)

    def image(platform, annotations=None):
        config = add({"architecture": platform["architecture"], "os": platform["os"]},
                     "application/vnd.oci.image.config.v1+json")
        return add({"schemaVersion": 2, "config": config, "layers": []},
                   MANIFEST, platform=platform, **({"annotations": annotations} if annotations else {}))

    runnable = image({"os": "linux", "architecture": arch})
    attestation = image({"os": "unknown", "architecture": "unknown"}, {
        "vnd.docker.reference.type": "attestation-manifest",
        "vnd.docker.reference.digest": runnable["digest"],
    })
    manifests = [runnable, attestation]
    if extra_platform:
        manifests.append(image({"os": "linux", "architecture": "riscv64"}))
    wrapped = add({"schemaVersion": 2, "manifests": manifests}, INDEX)
    if corrupt:
        blobs[runnable["digest"].replace("sha256:", "blobs/sha256/")] = b"corrupted"
    blobs["oci-layout"] = b'{"imageLayoutVersion":"1.0.0"}'
    blobs["index.json"] = json.dumps({"schemaVersion": 2, "manifests": [wrapped]}).encode()
    path.parent.mkdir(parents=True, exist_ok=True)
    with tarfile.open(path, "w") as archive:
        for name, data in blobs.items():
            entry = tarfile.TarInfo(name)
            entry.size = len(data)
            archive.addfile(entry, io.BytesIO(data))
    return manifests


class ReleaseIndexTest(unittest.TestCase):
    def run_merge(self, root, *args):
        return subprocess.run(
            ["python3", str(SCRIPT.resolve()), *args], cwd=root,
            capture_output=True, text=True, check=False)

    def test_refuses_path_arguments(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            result = self.run_merge(root, "../other", "amd64.tar", "arm64.tar")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("does not accept path arguments", result.stderr)
            self.assertFalse((root / "release-oci/index.json").exists())

    def test_keeps_both_platforms_and_attestations_in_stable_order(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            amd = artifact(root / "feedback-release-amd64/feedback.oci.tar", "amd64")
            arm = artifact(root / "feedback-release-arm64/feedback.oci.tar", "arm64")
            result = self.run_merge(root)
            self.assertEqual(result.returncode, 0, result.stderr)
            descriptor, = json.loads((root / "release-oci/index.json").read_text())["manifests"]
            self.assertEqual(descriptor["annotations"]["org.opencontainers.image.ref.name"], "release")
            release_index = root / "release-oci/blobs/sha256" / descriptor["digest"].split(":")[1]
            self.assertEqual(json.loads(release_index.read_text())["manifests"], amd + arm)
            self.assertEqual(result.stdout.strip(), descriptor["digest"])

    def test_rejects_bad_platform_missing_artifact_and_corruption(self):
        for failure in ("wrong-arch", "missing", "corrupt", "extra"):
            with self.subTest(failure=failure), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                artifact(root / "feedback-release-amd64/feedback.oci.tar", "amd64", corrupt=failure == "corrupt")
                if failure != "missing":
                    artifact(root / "feedback-release-arm64/feedback.oci.tar", "amd64" if failure == "wrong-arch" else "arm64",
                             extra_platform=failure == "extra")
                result = self.run_merge(root)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((root / "release-oci/index.json").exists(), result.stderr)


if __name__ == "__main__":
    unittest.main()
