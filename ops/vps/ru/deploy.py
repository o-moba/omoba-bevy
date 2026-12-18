#!/usr/bin/env python3
"""Deploy a paired lobby, Account API, and portal release to the Russian VPS."""

import argparse
import json
import subprocess
import sys
from pathlib import Path


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import market_probe
import ru_host


def rollout(args):
    target = []
    for field in ("host", "ip"):
        value = getattr(args, field)
        if value:
            target.extend([f"--{field}", value])
    if args.behind_nat:
        target.append("--behind-nat")

    ingress = ["ingress"]
    if args.previous_caddy_sha256:
        ingress += ["--previous-sha256", args.previous_caddy_sha256]

    steps = [
        ["ship", "--package", str(args.server), "--revision", args.revision],
        ["ship-portal", "--bundle", str(args.portal)],
        ingress,
    ]

    def run_host(step, flag):
        subprocess.run([sys.executable, HERE / "ru_host.py", *step, *target, *flag], check=True)

    if args.mode == "plan":
        for step in steps:
            run_host(step, [])
        return

    # Check every component before the first upload or migration.
    for step in steps:
        run_host(step, ["--check"])

    if args.mode == "apply":
        for step in steps:
            run_host(step, ["--apply"])
        subprocess.run([sys.executable, ROOT / "scripts/release.py", "preflight",
                        "--market", "ru", "--contract", args.contract], check=True)
        subprocess.run([sys.executable, ROOT / "scripts/check_regional_sign_in.py", "--market", "ru",
                        "--network-region", args.network_region], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("plan", "check", "apply"))
    parser.add_argument("--server", required=True, type=Path, help="RU server archive from release.py")
    parser.add_argument("--portal", required=True, type=Path, help="RU archive from ru_host.py portal-bundle")
    parser.add_argument("--revision", required=True, help="Git commit used to build the server archive")
    parser.add_argument("--host", help="SSH alias of the RU host")
    parser.add_argument("--ip", help="public IPv4 of the RU host")
    parser.add_argument("--behind-nat", action="store_true")
    parser.add_argument("--previous-caddy-sha256", help="confirmed SHA-256 of the current Caddyfile, if it will change")
    parser.add_argument("--contract", type=Path, help="compatibility.json built alongside the RU server")
    parser.add_argument("--network-region", choices=("ru", "global"), help="region of the public verification client")
    args = parser.parse_args()
    if args.mode == "apply" and (not args.contract or not args.contract.is_file() or not args.network_region):
        parser.error("apply requires the release --contract and --network-region")
    if args.contract:
        try:
            contract = json.loads(args.contract.read_text())
        except (OSError, ValueError):
            parser.error("--contract must be a readable JSON compatibility contract")
        package = ru_host.RU_PACKAGE.fullmatch(args.server.name)
        if not package or not market_probe.valid_contract(contract) or contract["release"] != package.group(1):
            parser.error("--contract must correspond to the RU server archive's release")
    try:
        rollout(args)
    except subprocess.CalledProcessError as error:
        return error.returncode
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
