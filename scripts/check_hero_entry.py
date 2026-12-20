#!/usr/bin/env python3
"""Exercise native hero preferences with isolated settings, then optionally join a local worker."""

import argparse
import json
import subprocess
import tempfile
from pathlib import Path

from capture_showcase import base_env, free_address
from capture_ui_audit import capture, load_map

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "client" / "assets"
SIZES = {"phone": (852, 393), "tablet": (1180, 820), "desktop": (1280, 720)}


def preferences(client, output, profile, language):
    with tempfile.TemporaryDirectory(prefix="omoba-hero-") as workdir:
        for mode in ("change", "reload"):
            folder = output / f"{profile}-{mode}"
            folder.mkdir()
            env = base_env(dict(size=SIZES[profile], profile=profile), ASSETS, workdir, folder)
            host, port = free_address()
            env.update(
                OMOBA_QA_OFFSCREEN="1",
                OMOBA_TOUCH_CONTROLS="0" if profile == "desktop" else "1",
                OMOBA_LANGUAGE=language,
                OMOBA_HERO_QA=mode,
                OMOBA_FRONTEND_QA_OUTPUT=str(folder),
                OMOBA_QA_CLEAN_FRAME="1",
                GAME_SERVER_ADDR=f"{host}:{port}",
                SERVER_ADDR=f"{host}:{port}",
            )
            with (folder / "client.log").open("w") as log:
                subprocess.run([str(client)], cwd=workdir, env=env, stdout=log,
                               stderr=subprocess.STDOUT, timeout=110, check=True)
            if not (folder / "passed.txt").is_file():
                raise RuntimeError(f"Missing completion marker in {folder}")
            print(profile, mode, "passed", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--client", required=True, type=Path)
    parser.add_argument("--server", type=Path, help="Also run two local UDP admissions")
    parser.add_argument("--output", required=True, type=Path, help="New evidence directory")
    parser.add_argument("--language", choices=["en", "ru", "zh-Hans"], default="en")
    parser.add_argument("--profile", choices=SIZES)
    args = parser.parse_args()
    client = args.client.resolve(strict=True)
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    for profile in [args.profile] if args.profile else SIZES:
        preferences(client, output, profile, args.language)
    if args.server:
        screen_map = load_map()
        screen_map["profiles"]["phone"] = SIZES["phone"]
        run = screen_map["runs"]["flow"]
        run["env"].update(OMOBA_QA_OFFSCREEN="1", OMOBA_LANGUAGE=args.language,
                          OMOBA_FRONTEND_QA_CLASS_DEFAULTS="1")
        folder = output / "udp"
        record, *_ = capture("flow", run, "phone",
                             dict(client=client, server=args.server.resolve(strict=True)),
                             ASSETS, folder, 190, screen_map)
        report = json.loads((folder / "qa-flow.json").read_text())
        if (not record["pass"] or report["status"] != "passed"
                or not report["rejoined_after_leave"] or len(report["verified_class_avatars"]) != 2):
            raise RuntimeError(f"Check the UDP evidence in {folder}")
        print("UDP re-entry passed")


if __name__ == "__main__":
    main()
