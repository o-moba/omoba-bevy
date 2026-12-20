"""Verify a freshly downloaded public playtest bundle and its GitHub body."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def verify(folder, body, version, commit):
    tag = f"v{version}"
    base = "https://github.com/o-moba/omoba-bevy"
    required = {
        f"Omoba-{version}-macos-arm64.zip",
        f"Omoba-{version}-windows-x64.zip",
        f"omoba-{version}-linux-x64.tar.gz",
        f"Omoba-{version}-android-arm64.apk",
        "SOURCES.txt", "compatibility.json", "SHA256SUMS.txt",
    }
    files = {p.name for p in folder.iterdir() if p.is_file()}
    require(required <= files, f"Missing assets: {sorted(required - files)}")
    require(any(n.startswith("OMOBA-") and n.endswith(".zip") for n in files),
            "Missing desktop launcher ZIP")
    manifest = json.loads((folder / "compatibility.json").read_text())
    require(manifest.get("release") == version, "Wrong compatibility version")
    sources = (folder / "SOURCES.txt").read_text()
    run = re.search(re.escape(base) + r"/actions/runs/[0-9]+", sources)
    require(run and run.group() in body, "Missing or inconsistent build URL")
    require(commit in sources and tag in sources, "Wrong source record")
    for link in (f"{base}/commit/{commit}", f"{base}/blob/{tag}/CHANGELOG.md"):
        require(link in body, f"Missing link: {link}")
    for section in ("What's new", "Downloads", "Play online", "Offline practice",
                    "Verify your download"):
        require(f"## {section}" in body, f"Missing section: {section}")
    for name in files:
        require(f"{base}/releases/download/{tag}/{name}" in body, f"Missing link: {name}")
    lines = (folder / "SHA256SUMS.txt").read_text().splitlines()
    expected = [f"{sha256(folder / name)}  {name}" for name in sorted(files - {"SHA256SUMS.txt"})]
    require(sorted(lines) == sorted(expected), "Checksum mismatch or incomplete inventory")
    print(f"{tag}: verified {len(expected)} files and release links")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets", type=Path)
    parser.add_argument("body", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[4]
    cargo = (root / "Cargo.toml").read_text().split("[workspace.package]", 1)[1]
    version = re.search(r'^version = "([^"]+)"', cargo, re.M)[1]
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    verify(args.assets, args.body.read_text(), version, sha)
