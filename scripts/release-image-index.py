"""Combine the two verified BuildKit OCI exports into one release index."""

import hashlib
import json
from pathlib import Path
import re
import sys
import tarfile

INDEX = "application/vnd.oci.image.index.v1+json"
MANIFEST = "application/vnd.oci.image.manifest.v1+json"
SHA256 = re.compile(r"[0-9a-f]{64}")


def import_archive(source, blobs, architecture):
    with tarfile.open(source, "r:*") as archive:
        root = json.load(archive.extractfile("index.json"))
        for member in archive:
            prefix = "blobs/sha256/"
            if not member.isfile() or not member.name.startswith(prefix):
                continue
            name = member.name[len(prefix):]
            if not SHA256.fullmatch(name):
                raise ValueError(f"{architecture}: unexpected blob name")
            target = blobs / name
            digest = hashlib.sha256()
            with archive.extractfile(member) as stream, target.open("wb") as out:
                while chunk := stream.read(1024 * 1024):
                    digest.update(chunk)
                    out.write(chunk)
            if digest.hexdigest() != name:
                raise ValueError(f"{architecture}: corrupt blob {name}")

    def blob(descriptor):
        value = descriptor["digest"]
        if not value.startswith("sha256:") or not SHA256.fullmatch(value[7:]):
            raise ValueError(f"{architecture}: invalid descriptor digest")
        path = blobs / value[7:]
        if path.stat().st_size != descriptor["size"]:
            raise ValueError(f"{architecture}: invalid descriptor size")
        return path

    descriptors = []
    for outer in root["manifests"]:
        path = blob(outer)
        if outer["mediaType"] == INDEX:
            descriptors.extend(json.loads(path.read_bytes())["manifests"])
        else:
            descriptors.append(outer)

    images = []
    attestations = []
    for descriptor in descriptors:
        if descriptor["mediaType"] != MANIFEST:
            raise ValueError(f"{architecture}: expected OCI image manifests")
        manifest = json.loads(blob(descriptor).read_bytes())
        config = json.loads(blob(manifest["config"]).read_bytes())
        for layer in manifest["layers"]:
            blob(layer)
        platform = descriptor.get("platform", config)
        annotation = descriptor.get("annotations", {})
        if annotation.get("vnd.docker.reference.type") == "attestation-manifest":
            attestations.append(descriptor)
        elif (
            (platform.get("os"), platform.get("architecture")) != ("linux", architecture)
            or (config.get("os"), config.get("architecture")) != ("linux", architecture)
        ):
            raise ValueError(f"{architecture}: unexpected runnable platform")
        else:
            images.append(dict(descriptor, platform={"os": "linux", "architecture": architecture,
                                                     **({"variant": platform["variant"]} if platform.get("variant") else {})}))
    if len(images) != 1 or any(
        item["annotations"].get("vnd.docker.reference.digest") != images[0]["digest"]
        for item in attestations
    ):
        raise ValueError(f"{architecture}: expected one image and only its attestations")
    return images + attestations


def main():
    layout = Path("release-oci")
    layout.mkdir(exist_ok=False)
    blobs = layout / "blobs" / "sha256"
    blobs.mkdir(parents=True)
    manifests = import_archive("feedback-release-amd64/feedback.oci.tar", blobs, "amd64")
    manifests.extend(import_archive("feedback-release-arm64/feedback.oci.tar", blobs, "arm64"))
    release = json.dumps({"schemaVersion": 2, "mediaType": INDEX, "manifests": manifests},
                         separators=(",", ":"), sort_keys=True).encode()
    digest = hashlib.sha256(release).hexdigest()
    (blobs / digest).write_bytes(release)
    (layout / "oci-layout").write_text('{"imageLayoutVersion":"1.0.0"}\n')
    (layout / "index.json").write_text(json.dumps({"schemaVersion": 2, "manifests": [{
        "mediaType": INDEX, "digest": f"sha256:{digest}", "size": len(release),
        "annotations": {"org.opencontainers.image.ref.name": "release"},
    }]}))
    print(f"sha256:{digest}")


if __name__ == "__main__":
    if len(sys.argv) != 1:
        raise SystemExit("The release assembler does not accept path arguments.")
    try:
        main()
    except (OSError, KeyError, ValueError, tarfile.TarError) as error:
        raise SystemExit(f"Cannot assemble release image: {error}") from error
