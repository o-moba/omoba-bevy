#!/usr/bin/env python3
"""Compare public deployments with the built release, without printing host details."""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

import release

MARKETS = ("ru", "global")
PUBLIC_CHECKS = ("lobby_dns", "lobby_udp", "account_api", "portal", "portal_account",
                 "portal_releases", "account_api_portal_routes_closed")
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9.-]+)?")


def sign_in(market, network, client_config):
    command = [sys.executable, str(Path(__file__).with_name("check_regional_sign_in.py")),
               "--market", market, "--network-region", network]
    if client_config:
        command.append("--client-config")
    # The detailed diagnostic contains endpoints. Only export the result.
    try:
        return subprocess.run(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                              timeout=120).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        return False


def inspect_market(market, version, dist, network=None, client_config=False):
    path = release.dist_path(version, dist, market=market) / "compatibility.json"
    try:
        contract = release.read_contract(path)
    except SystemExit:
        return {"ok": False, "failed": ["missing_or_invalid_contract"]}
    if contract["release"] != version:
        return {"ok": False, "failed": ["stale_contract"]}
    try:
        report = release.preflight_report(market, contract=contract)
    except (OSError, ValueError):
        return {"ok": False, "failed": ["probe_error"]}
    checks = report["checks"]
    lobby = checks.get("lobby_udp", {})
    server = lobby.get("server", {})
    # Protocol compatibility alone permits older release labels.
    actual = server.get("release", "")
    failed = [key for key in PUBLIC_CHECKS if not checks.get(key, {}).get("ok")]
    if not report["ready"] and not failed:
        failed.append("preflight")
    if actual != version:
        failed.append("lobby_release")
    if network and not sign_in(market, network, client_config):
        failed.append("regional_sign_in")
    return {
        "ok": not failed,
        "lobby_release": actual if VERSION.fullmatch(actual) else None,
        "protocol": server.get("protocol") if type(server.get("protocol")) is int else None,
        "expected_protocol": contract["protocol"],
        "failed": failed,
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--market", choices=MARKETS, help="default: both production regions")
    parser.add_argument("--dist", type=Path, help="root containing the versioned release directories")
    parser.add_argument("--network-region", choices=MARKETS, help="also check sign-in from this real network")
    parser.add_argument("--client-config", action="store_true", help="check discovery and client editions too")
    args = parser.parse_args(argv)
    if args.client_config and not args.network_region:
        parser.error("--client-config requires --network-region")
    version = release.workspace_version()
    if not VERSION.fullmatch(version):
        parser.error("invalid workspace version")
    markets = (args.market,) if args.market else MARKETS
    results = {key: inspect_market(key, version, args.dist, args.network_region, args.client_config)
               for key in markets}
    print(json.dumps({"expected_release": version, "network_region": args.network_region,
                      "client_config_requested": args.client_config, "markets": results}, indent=2))
    return 0 if all(row["ok"] for row in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
