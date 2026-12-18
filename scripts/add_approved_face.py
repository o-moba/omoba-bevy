#!/usr/bin/env python3
"""Append one operator-approved SDK animation to a game build's face catalog."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

DEFAULT = Path(__file__).resolve().parents[1] / "client/assets/faces/defaults.json"


def stage(api, submission, digest, catalog):
    if not all(re.fullmatch("[0-9a-f]{64}", key) for key in (submission, digest)):
        raise ValueError("Expected a submission ID and SHA-256")
    # Never take a browser draft directly. The reviewer command checks the
    # current status, digest and SDK validity before returning the document.
    raw = subprocess.check_output(
        [api, "faces", "export", submission, digest], timeout=20
    )
    if len(raw) > 16384 or hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError("Review digest mismatch")
    face = json.loads(raw)
    entries = json.loads(catalog.read_bytes())
    if any(entry["name"].casefold() == face["name"].casefold() for entry in entries):
        raise ValueError("Name already in the catalog")
    if len(entries) >= 252:
        raise ValueError("No free face slots")
    entries.append(face)
    lines = [json.dumps(entry, separators=(",", ":")) for entry in entries]
    with tempfile.NamedTemporaryFile(mode="w", dir=catalog.parent, delete=False) as file:
        file.write("[\n" + ",\n".join(lines) + "\n]\n")
    staged = Path(file.name)
    staged.chmod(catalog.stat().st_mode & 0o777)
    staged.replace(catalog)
    return face["name"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("id")
    parser.add_argument("sha256")
    parser.add_argument("--api", default="omoba-account-api")
    parser.add_argument("--catalog", type=Path, default=DEFAULT)
    args = parser.parse_args()
    print("Staged", stage(args.api, args.id, args.sha256, args.catalog))
