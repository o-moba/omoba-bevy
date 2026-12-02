#!/usr/bin/env python3
"""Run the three desktop ARAM role fixtures against one native client."""
import argparse
import hashlib
from html import escape
import json
import os
from pathlib import Path
import platform
import socket
import struct
import subprocess
import tempfile

from qa_account_fixture import prepare_capture_account

ROOT = Path(__file__).resolve().parents[1]
VIEWPORT = (1280, 720)
FRAMES = {
    "warrior": (
        ("04-aram-action.png", "Rampage windup"),
        ("06-aram-receipt.png", "Sword contact"),
    ),
    "ranger": (
        ("04-aram-action.png", "Piercing Arrow draw"),
        ("05-aram-arrow.png", "Arrow in flight"),
        ("06-aram-receipt.png", "Impact on arrival"),
    ),
    "cleric": (
        ("06-aram-receipt.png", "Renew heals an ally"),
        ("06b-aram-shield.png", "Guardian’s Blessing on the ally"),
    ),
}


def png_size(path):
    with path.open("rb") as stream:
        header = stream.read(24)
    if len(header) != 24 or not header.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError(f"Not a PNG: {path}")
    return struct.unpack(">II", header[16:24])


def verify_run(directory, role):
    result = json.loads((directory / "result.json").read_text())
    proof = result["role_evidence"]
    receipt = proof["receipt"]
    hotbar = proof["hotbar"]
    if (
        not result["pass"]
        or result["role"] != role
        or tuple(result["viewport"]) != VIEWPORT
        or len(hotbar) != 4
        or hotbar != proof["rematch_hotbar"]
        or not proof["switched_in_picker"]
        or not proof["rematch_preserved_kit"]
        or not receipt["target"]["id"]
    ):
        raise ValueError("Role, hotbar, receipt or rematch did not pass")
    expected_slot = {"warrior": 3, "ranger": 2, "cleric": 1}[role]
    if receipt["action_slot"] != expected_slot:
        raise ValueError("Receipt came from an unexpected slot")
    if role == "cleric":
        if receipt["healing"] <= 0 or proof["shield_hp"] <= 0:
            raise ValueError("Healing or shield is missing")
    elif receipt["amount"] <= 0:
        raise ValueError("Damage is missing")
    if role == "ranger" and not (
        proof["arrow_in_flight"] and proof["opening_wave"]["ahead_of_ranger"] > 0
    ):
        raise ValueError("Arrow flight or the allied wave in front of the Ranger is missing")
    for name in [*(frame for frame, _ in FRAMES[role]), "07-aram-rematch.png"]:
        if png_size(directory / name) != VIEWPORT:
            raise ValueError(f"Unexpected viewport in {name}")
    return proof


def run_role(client, output, role):
    directory = output / role
    directory.mkdir()
    with tempfile.TemporaryDirectory(prefix=f"omoba-aram-{role}-") as scratch:
        prepare_capture_account(scratch, in_root=True)
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as socket_reservation:
            socket_reservation.bind(("127.0.0.1", 0))
            address = f"127.0.0.1:{socket_reservation.getsockname()[1]}"
        env = {key: value for key, value in os.environ.items() if not key.startswith("OMOBA_")}
        env.update(
            OMOBA_ASSET_DIR=str(ROOT / "client" / "assets"),
            OMOBA_CLIENT_CONFIG_DIR=scratch,
            OMOBA_LANGUAGE="en",
            OMOBA_QA_SYNTHETIC_FOCUS="1",
            OMOBA_ARAM_SMOKE_DIR=str(directory),
            OMOBA_ARAM_SMOKE_ROLE=role,
            GAME_SERVER_ADDR=address,
            RUST_LOG="warn,client::player::animation=debug,client::held_weapons=debug",
        )
        with (directory / "client.log").open("w") as log:
            subprocess.run(
                [str(client)], cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                check=True, timeout=120,
            )
    return verify_run(directory, role)


def frame_report(evidence):
    width, height = evidence["viewport"]
    meta = (
        f'{evidence["system"]} {evidence["architecture"]} · {width}×{height} · '
        f'{evidence["revision"][:12]}'
    )
    page = [
        "<!doctype html><html lang=en><meta charset=utf-8><title>Shard Causeway match evidence</title>",
        "<style>body{font:16px system-ui;margin:2rem;color:#102129;background:#f3f5f5}"
        "figure{margin:0}img{width:100%;height:auto}.strip{display:grid;"
        "grid-template-columns:repeat(auto-fit,minmax(min(100%,24rem),1fr));gap:1rem}"
        "a{color:#19576d}section{margin:2rem 0}</style>",
        f"<h1>Shard Causeway match evidence</h1><p>{escape(meta)}</p>",
    ]
    for role, frames in FRAMES.items():
        proof = evidence["roles"].get(role)
        if not proof:
            continue
        receipt = proof["receipt"]
        impact = f'{receipt["amount"]:.1f} damage'
        if role == "cleric":
            impact = f'+{receipt["healing"]:.1f} HP, {proof["shield_hp"]:.1f} shield HP'
        details = (
            f'{proof["avatar"]} · {proof["motion"]} · '
            f'{"QWER"[receipt["action_slot"]]} · player {receipt["target"]["id"]} · {impact}'
        )
        page.append(f"<section><h2>{role.title()}</h2><p>{escape(details)}</p><div class=strip>")
        for frame, caption in frames:
            path = f"{role}/{frame}"
            page.append(
                f'<figure><a href="{path}"><img src="{path}" alt="{escape(caption)}">'
                f'</a><figcaption>{escape(caption)}</figcaption></figure>'
            )
        page.append(f'</div><p><a href="{role}/07-aram-rematch.png">Rematch frame</a></p></section>')
    page.append("</html>")
    return "\n".join(page)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--client", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True, help="new output directory")
    args = parser.parse_args()
    client = args.client.resolve(strict=True)
    output = args.evidence.resolve()
    output.mkdir(parents=True)
    with client.open("rb") as stream:
        digest = hashlib.sha256()
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    evidence = dict(
        system=platform.system(),
        architecture=platform.machine(),
        os_version=platform.mac_ver()[0] or platform.release(),
        revision=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        source_dirty=bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)),
        client_sha256=digest.hexdigest(),
        viewport=VIEWPORT,
        roles={},
        failures={},
    )
    for role in FRAMES:
        try:
            evidence["roles"][role] = run_role(client, output, role)
            print(f"{role}: passed", flush=True)
        except (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError) as error:
            evidence["failures"][role] = str(error)
            print(f"{role}: failed; see {output / role}", flush=True)
    evidence["pass"] = not evidence["failures"]
    (output / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
    (output / "frames.html").write_text(frame_report(evidence), encoding="utf-8")
    raise SystemExit(0 if evidence["pass"] else 1)


if __name__ == "__main__":
    main()
