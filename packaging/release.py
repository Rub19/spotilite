"""Builds a signed Windows release of Spotilite, and publishes it when asked.

    python packaging/release.py             build into dist/, publish nothing
    python packaging/release.py --publish   also create the GitHub release

The release notes are the version's section in CHANGELOG.md.

Installed copies accept only what the private key signs. It lives outside the
repository; losing it means they can never update again, so back it up.
"""

import hashlib
import os
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

ROOT = Path(__file__).resolve().parent.parent
REPOSITORY = "Rub19/spotilite"
KEY = Path.home() / ".spotilite-release" / "private-key.hex"
PUBLIC_KEY = ROOT / "assets" / "update-public-key.hex"
MARKER = "spotilite-portable.txt"


def package(executable: Path, version: str, out: Path) -> list[Path]:
    """The three files the updater reads, named as fastframe-update expects."""
    key = Ed25519PrivateKey.from_private_bytes(bytes.fromhex(KEY.read_text().strip()))
    public = key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw).hex()
    if public != PUBLIC_KEY.read_text().strip():
        sys.exit("The private key does not match assets/update-public-key.hex.")
    said = subprocess.run(
        [executable, "--version"], capture_output=True, text=True, check=True
    ).stdout.strip()
    if said != f"spotilite {version}":
        sys.exit(f"The build says {said!r}, not version {version}.")
    out.mkdir(parents=True, exist_ok=True)
    stem = f"spotilite-v{version}-x86_64-pc-windows-msvc"
    archive = out / f"{stem}.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as zipped:
        zipped.write(executable, f"{stem}/spotilite.exe")
        zipped.write(ROOT / "LICENSE", f"{stem}/LICENSE")
        zipped.writestr(f"{stem}/{MARKER}", "spotilite-portable-v1\n")
    checksums = out / "checksums.txt"
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    checksums.write_bytes(f"{digest}  {archive.name}\n".encode())
    signature = out / "checksums.txt.sig"
    signature.write_bytes(key.sign(checksums.read_bytes()))
    return [archive, checksums, signature]


def notes(changelog: str, version: str) -> str:
    """What CHANGELOG.md says of this version."""
    section = re.search(
        rf"^## {re.escape(version)}\b[^\n]*\n(.*?)(?=^## |\Z)", changelog, re.M | re.S
    )
    text = section.group(1).strip() if section else ""
    if not text:
        sys.exit(f"Write what changed in {version} in CHANGELOG.md first.")
    return text


def main() -> None:
    publish = "--publish" in sys.argv[1:]
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    version = re.search(r'^version = "(.+)"$', manifest, re.M).group(1)
    git = lambda *args: subprocess.run(
        ["git", *args], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.strip()
    if publish and git("status", "--porcelain"):
        sys.exit("Commit your changes first: a release must match its source.")
    changes = notes((ROOT / "CHANGELOG.md").read_text(encoding="utf-8"), version)
    # A short path: the linker fails on long ones under Windows.
    target = Path(os.environ.get("CARGO_TARGET_DIR", r"C:\sfbuild"))
    subprocess.run(
        ["cargo", "build", "--release", "--locked"],
        cwd=ROOT,
        env={**os.environ, "CARGO_TARGET_DIR": str(target)},
        check=True,
    )
    out = ROOT / "dist" / f"v{version}"
    shutil.rmtree(out, ignore_errors=True)
    files = package(target / "release" / "spotilite.exe", version, out)
    print(f"Ready in {out}")
    if publish:
        subprocess.run(
            ["gh", "release", "create", f"v{version}", *files, "--repo", REPOSITORY,
             "--target", git("rev-parse", "HEAD"), "--title", f"Spotilite {version}",
             "--notes", changes],
            check=True,
        )


if __name__ == "__main__":
    main()
