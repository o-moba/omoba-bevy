#!/usr/bin/env python3
"""Run the Russian iPhone 16 Pro offline practice take against the installed Release app."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time

from verify import check

HERE = Path(__file__).resolve().parent
APP = "space.ekza.omoba.beta"


def device_info(work, *args):
    result = work / "device.json"
    subprocess.run(["xcrun", "devicectl", *args, "--json-output", result],
                   check=True, stdout=subprocess.DEVNULL, timeout=30)
    return json.loads(result.read_text())["result"]


def select_device(devices):
    phones = [d for d in devices
              if d.get("hardwareProperties", {}).get("productType") == "iPhone17,1"
              and d.get("connectionProperties", {}).get("transportType") == "wired"]
    if len(phones) != 1:
        raise SystemExit("Connect one unlocked iPhone 16 Pro over USB.")
    return phones[0]


def check_build(apps, bundle=APP):
    preview = bundle != APP
    if preview and not re.fullmatch(r"(?:[A-Za-z0-9-]+\.){2,}OMOBAPracticePreview", bundle):
        raise SystemExit("Expected a separate OMOBAPracticePreview bundle.")
    expected = "1" if preview else "24"
    if not any((a.get("bundleIdentifier"), a.get("version"), a.get("bundleVersion"))
               == (bundle, "0.48.0", expected) for a in apps):
        raise SystemExit(f"Expected OMOBA 0.48.0 ({expected}) in the requested bundle.")


def record(work, folder, device, command, bundle):
    movie = folder / "practice.mp4"
    log = folder / "test.log"
    capture = subprocess.Popen([work / "capture", device, movie])
    try:
        for _ in range(200):
            if Path(str(movie) + ".ready").exists():
                break
            if capture.poll() is not None:
                raise SystemExit("Screen capture failed to start.")
            time.sleep(0.1)
        else:
            raise SystemExit("USB display timed out.")
        with log.open("wb") as stream:
            test = subprocess.Popen(command, cwd=work, stdout=stream, stderr=subprocess.STDOUT)
            try:
                deadline = time.monotonic() + 170
                armed = False
                with log.open(errors="replace") as progress:
                    pending = ""
                    while test.poll() is None:
                        if time.monotonic() > deadline or capture.poll() is not None:
                            raise SystemExit("Recording interrupted. Check test.log.")
                        pending += progress.read()
                        lines = pending.split("\n")
                        pending = lines.pop()
                        for line in lines:
                            if "Launch " + bundle in line:
                                armed = True
                            if armed and "Setting up automation session" in line:
                                Path(str(movie) + ".go").touch()
                                print("Recording OMOBA", flush=True)
                                armed = False
                            if line.startswith("Practice checkpoint:"):
                                print(line.strip(), flush=True)
                        time.sleep(0.1)
            finally:
                if test.poll() is None:
                    test.terminate()
                    test.wait(timeout=20)
    finally:
        Path(str(movie) + ".stop").touch()
        try:
            capture.wait(timeout=20)
        except subprocess.TimeoutExpired:
            capture.kill()
            capture.wait()
        for suffix in (".ready", ".go", ".stop"):
            Path(str(movie) + suffix).unlink(missing_ok=True)
    if test.returncode or capture.returncode or not movie.exists():
        raise SystemExit("Incomplete take. Inspect test.log and Practice.xcresult.")
    check(movie)
    if bundle != APP:
        # Use full-size rendered pixels to catch square placeholders that
        # would be invisible to a test of the string stored in game state.
        frames = work / "combat"
        frames.mkdir()
        subprocess.run([
            "ffmpeg", "-nostdin", "-v", "error", "-ss", "35", "-i", movie,
            "-vf", "fps=1", "-frames:v", "60", frames / "%03d.png",
        ], check=True)
        subprocess.run(["xcrun", "swiftc", HERE / "CheckNames.swift", "-o", work / "names"], check=True)
        subprocess.run([work / "names", *sorted(frames.glob("*.png"))], check=True)
    print(movie)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="New private output directory")
    parser.add_argument("--team", required=True, help="Existing Apple development team ID")
    parser.add_argument("--runner", required=True, help="Separate test runner bundle ID")
    parser.add_argument("--preview-bundle", help="Installed local Release preview ending in .OMOBAPracticePreview")
    args = parser.parse_args()
    bundle = args.preview_bundle or APP
    if not re.fullmatch(r"[A-Z0-9]{10}", args.team):
        parser.error("Expected a ten-character development team ID")
    if args.runner == bundle or not re.fullmatch(r"(?:[A-Za-z0-9-]+\.){2,}[A-Za-z0-9-]+", args.runner) or args.runner.startswith("space.ekza.omoba"):
        parser.error("Use a dedicated test runner bundle ID outside the app namespace")
    os.umask(0o077)
    folder = args.folder.resolve()
    with tempfile.TemporaryDirectory(prefix="omoba-practice-") as temp:
        work = Path(temp)
        phone = select_device(device_info(work, "list", "devices")["devices"])
        udid = phone["hardwareProperties"]["udid"]
        apps = device_info(work, "device", "info", "apps", "--device", udid, "--bundle-id", bundle)
        check_build(apps["apps"], bundle)
        project = (HERE / "project.yml").read_text().replace("space.ekza.omoba.beta", bundle)
        (work / "project.yml").write_text(project)
        shutil.copytree(HERE / "UITests", work / "UITests")
        subprocess.run(["xcodegen", "generate"], cwd=work, check=True)
        subprocess.run(["xcrun", "swiftc", HERE / "Capture.swift", "-o", work / "capture"], check=True)
        folder.mkdir(mode=0o700)
        command = [
            "xcodebuild", "-project", "PracticeCapture.xcodeproj", "-scheme", "PracticeCapture",
            "-destination", "platform=iOS,id=" + udid, "-derivedDataPath", work / "build",
            "-resultBundlePath", folder / "Practice.xcresult", "DEVELOPMENT_TEAM=" + args.team,
            "PRACTICE_TEST_BUNDLE=" + args.runner, "-parallel-testing-enabled", "NO",
            "-only-testing:PracticeCaptureTests/PracticeCapture/testPractice", "test",
        ]
        record(work, folder, phone["deviceProperties"]["name"], command, bundle)


if __name__ == "__main__":
    main()
