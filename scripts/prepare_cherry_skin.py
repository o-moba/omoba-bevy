#!/usr/bin/env python3
"""Prepare the Wildspark Cherry v2 rehearsal pack for sdk_avatar_pack.py.

Studio takes the original VRM and PNG. The loopback catalogue and its ID are
only for the local SDK and server test. Never import them into a live registry.
"""
import argparse
from pathlib import Path
import uuid

from ekza_build_rendition import build
from sdk_avatar_pack import PROFILE, digest, write_json

SOURCE = "040562fda6fcaf8c8e9256bbf8362cef91ed4ca47741893ff72fa2aa2ce5fa3e"
COVER = "70b9669b7233fbc7f59043b8f574756f923e5db34f26f4fbeab736f78bb78aac"


def prepare(source: Path, cover: Path, output: Path):
    vrm, png = source.read_bytes(), cover.read_bytes()
    if digest(vrm) != SOURCE or digest(png) != COVER:
        raise ValueError("Expected the reviewed Cherry v2 VRM and portrait")
    model, report = build(vrm)
    if model is None:
        raise ValueError(report)
    sha = digest(model)
    pin = Path(__file__).resolve().parents[1] / "assets-src/skins/wildspark-cherry/rendition.sha256"
    if sha != pin.read_text().strip():
        raise ValueError("Review the new rendition before changing the Wildspark binding")
    avatar_id = "ekza:avatar:" + str(uuid.uuid5(uuid.NAMESPACE_URL, "omoba-local-cherry:" + SOURCE))
    slug = "ekza-" + digest(f"{avatar_id}\n{sha}".encode())
    output.mkdir(parents=True, exist_ok=False)
    files = output / "files"
    files.mkdir()
    (files / f"{sha}.glb").write_bytes(model)
    (files / f"{COVER}.png").write_bytes(png)
    item = dict(
        id=avatar_id, name="Cherry", description="An alternate look for Wildspark in OMOBA.",
        access="free", creator={"name": "OMOBA local asset build"},
        license={"text": "VRM Public License 1.0", "attribution": "OMOBA local asset build"},
        thumbnailPath=f"/files/{COVER}.png",
        origin={"kind": "local-developer-pack", "sourceUrl": "https://github.com/o-moba/omoba-bevy"},
        renditions=[dict(platform="desktop", profile=PROFILE, format="glb", sha256=sha,
                         sizeBytes=len(model), assetPath=f"/files/{sha}.glb")],
        projectSupport=[dict(projectId="omoba", platform="desktop", profile=PROFILE, status="approved")],
    )
    write_json(output / "catalog.json", dict(schema="ekza.avatar.catalog.v2", count=1, items=[item]))
    entry = dict(name=item["name"], avatar_id=avatar_id, slug=slug, sha256=sha, builder_report=report)
    write_json(output / "pack.json", dict(schema="omoba.local-sdk-pack.v1", public_studio=False, items=[entry]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("cover", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    prepare(args.source, args.cover, args.output)
