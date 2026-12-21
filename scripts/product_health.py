#!/usr/bin/env python3
"""Read-only cross-service checks. Never print a response, network address or exception text."""
from __future__ import annotations

import argparse
import hashlib
from http.client import HTTPException, HTTPSConnection
import json
import re
import ssl
import sys
import time
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import urlsplit

import market_probe
from check_regional_sign_in import LegalPage, ORIGINS

ROOT = Path(__file__).resolve().parents[1]
LIMIT = 512 * 1024
MAP = "https://registry.ekza.io/v1/projects/omoba/map-visuals"
GEOMETRY = "verdant-confluence-compact-v2"


@dataclass
class Response:
    status: int
    mime: str
    region: str | None
    body: bytes


def get(url):
    # Fixed project routes only. No proxy credentials, cookies, redirects or requests
    # to URLs supplied by an API, a manifest, a PR or a workflow input.
    parts = urlsplit(url)
    if parts.scheme != "https" or not parts.hostname or parts.netloc != parts.hostname:
        raise ValueError()
    conn = HTTPSConnection(parts.hostname, timeout=8, context=ssl.create_default_context())
    try:
        conn.request("GET", parts.path or "/", headers={"User-Agent": "omoba-product-health/1"})
        with conn.getresponse() as res:
            data = res.read(LIMIT + 1)
            if len(data) > LIMIT or res.length:
                raise ValueError()
            return Response(res.status, res.headers.get_content_type(),
                            res.getheader("X-Omoba-Account-Region"), data)
    finally:
        conn.close()


def lobbies():
    # Global builds choose endpoints at runtime, so the packaging market alone
    # cannot supply both targets. Read the same two fixed profiles as the client.
    src = (ROOT / "shared/src/region.rs").read_text(encoding="utf-8")
    pairs = re.findall(r'id:\s*RegionId::(Ru|Global),\s*lobby:\s*"([^"]+)"', src)
    if sorted(k for k, _ in pairs) != ["Global", "Ru"]:
        raise ValueError()
    return {k.lower(): endpoint for k, endpoint in pairs}


class Gap(Exception):
    """A known missing rollout capability. Fatal in the release profile."""


def require(condition):
    if not condition:
        raise ValueError()


def capability(condition):
    if not condition:
        raise Gap()


def document(response):
    require(response.mime == "application/json")
    value = json.loads(response.body)
    require(isinstance(value, dict))
    return value


def page(response, marker):
    require(response.mime == "text/html" and marker in response.body.lower())


def legal(response, name, disabled=False):
    if disabled and name == "privacy" and response.mime == "text/html" and (
            b"Game privacy policy" in response.body and b"data-legal-document" not in response.body):
        raise Gap()
    page(response, b"data-legal-document")
    parser = LegalPage()
    parser.feed(response.body.decode())
    attrs = parser.document or {}
    require(not parser.unfinished and attrs.get("data-legal-document") == name
            and attrs.get("data-legal-status") == "final" and attrs.get("data-legal-version"))
    return attrs["data-legal-version"]


def methods(response, region, network):
    data = document(response)
    offered = data.get("methods")
    require(data.get("account_region") == region and isinstance(offered, list))
    allowed = {"vk", "email"} if region == "ru" else {"google", "email"}
    if region == "global" and network == "ru":
        allowed = set()
    require(all(isinstance(item, str) and item in allowed for item in offered))
    require(len(offered) == len(set(offered)))
    require(isinstance(data.get("email_password", False), bool))
    require(not data.get("email_password") or region == "ru")
    return (set(offered), data.get("registration_version"), data.get("email_password", False))


def package(response):
    data = document(response)
    require(isinstance(data.get("version"), str) and data["version"])
    require(data.get("renderer") == "webgl2-3d" and data.get("entry") == "index.html"
            and data.get("mode") == "local-practice" and data.get("networked") is False
            and data.get("ranked") is False and data.get("dirty") is False)
    files = data.get("sha256")
    require(isinstance(files, dict) and "index.html" in files
            and any(k.endswith(".wasm") for k in files)
            and all(isinstance(h, str) and re.fullmatch("[0-9a-f]{64}", h) for h in files.values()))
    return data


def directory(response, region, contract):
    if response.status == 503:
        require(document(response).get("code") == "game_directory_unavailable")
        raise Gap()
    envelope = document(response)
    require(len(response.body) <= 65536 and len(envelope["payload"].encode()) <= 49152
            and set(envelope) == {"key_id", "signature", "payload"}
            and re.fullmatch("[a-zA-Z0-9_-]{1,32}", envelope["key_id"])
            and re.fullmatch("[a-f0-9]{128}", envelope["signature"]))
    payload = json.loads(envelope["payload"])
    now = time.time() * 1000
    require(type(payload["issued_at_ms"]) is int and type(payload["expires_at_ms"]) is int
            and payload["issued_at_ms"] < payload["expires_at_ms"])
    require(payload["region"] == region and payload["contour"] == "production"
            and payload["version"] == 1 and payload["issued_at_ms"] <= now + 30000
            and now < payload["expires_at_ms"] <= payload["issued_at_ms"] + 604800000
            and type(payload["sequence"]) is int and payload["sequence"] > 0
            and payload["policy"]["maintenance"] is False
            and isinstance(payload["lobbies"], list) and 1 <= len(payload["lobbies"]) <= 32)
    require(any(row["status"] == "open" and row["addresses"] and 0 < row["port"] <= 65535
                and market_probe.valid_contract(row["contract"])
                and (contract is None or market_probe.contract_issue(contract, row["contract"]) is None)
                for row in payload["lobbies"]))


def scene(response):
    data = document(response)
    require(data.get("geometryId") == GEOMETRY and not data.get("unavailable")
            and type(data.get("revision")) is int and data["revision"] >= 0
            and isinstance(data.get("bindings"), list))
    items = {i["requirementId"]: i["sha256"] for i in data["bindings"]}
    require(len(items) == len(data["bindings"]) and all(
        isinstance(key, str) and key and re.fullmatch("[0-9a-f]{64}", value)
        for key, value in items.items()))
    return data["revision"], items


def run(*, strict=False, expected_region=None, contract=None, fetch=get, lobby=market_probe.lobby_check):
    results = {}

    def check(label, action):
        # Only fixed labels and enumerated outcomes leave the process.
        try:
            value = action()
        except Gap:
            results[label] = "FAIL" if strict else "GAP"
        except (OSError, HTTPException, ValueError, KeyError, IndexError, TypeError, AttributeError, RecursionError):
            results[label] = "FAIL"
        else:
            results[label] = "PASS"
            return value

    def http(label, url, validate, status=(200,), pending=()):
        def probe():
            response = fetch(url)
            if response.status in pending:
                raise Gap()
            require(response.status in status)
            return validate(response)
        return check(label, probe)

    bundles = {}
    servers = {}
    discovered = {}
    endpoints = lobbies()
    for region, (api, portal) in ORIGINS["production"].items():
        prefix = region + "."

        def account(path, validate, pending=()):
            def regional(response):
                require(response.region == region)
                return validate(response)
            return http(prefix + path.rsplit("/", 1)[1], api + path, regional, pending=pending)

        def handshake():
            reply = lobby(endpoints[region], expected=contract)
            require(reply["ok"] and market_probe.valid_contract(reply["server"])
                    and reply["server"]["handshake"] == market_probe.HANDSHAKE_VERSION)
            return reply["server"]

        servers[region] = check(prefix + "lobby", handshake)
        account("/health/ready", lambda r: require(document(r).get("status") == "ready"))

        def discovery(response):
            value = document(response)["region"]
            require(value in ("ru", "global") and (not expected_region or value == expected_region))
            return value

        observed = account("/v1/auth/region", discovery)
        discovered[region] = observed
        network = expected_region or observed
        direct = account("/v1/auth/methods", lambda r: methods(r, region, network),
                         pending=(403,) if region == "ru" else ())
        offered = http(prefix + "portal_methods", portal + "/api/auth/methods",
                       lambda r: methods(r, region, network))
        http(prefix + "guest", portal + "/api/me",
             lambda r: require(document(r).get("code") == "session_expired"), status=(401,))
        http(prefix + "private_route", api + "/v1/me", lambda r: None, status=(403,))
        # A deliberately closed registration has no published edition. Once
        # an edition is configured, a missing legal page is an outage.
        disabled = region == "global" and direct == offered == (set(), None, False)
        terms = http(prefix + "terms", portal + "/terms", lambda r: legal(r, "terms"),
                     pending=(404,) if disabled else ())
        privacy = http(prefix + "privacy", portal + "/privacy", lambda r: legal(r, "privacy", disabled))

        def registration():
            capability(not disabled)
            require(terms and terms == privacy and offered and offered[1] == terms)
            if region == "ru":
                require("vk" in offered[0])
            if direct is not None and offered is not None:
                require(direct == offered)
            if region == "global" and network == "ru":
                require(offered and not offered[0])
                return
            required = {"vk", "email"} if region == "ru" else {"google", "email"}
            require(offered[0])
            capability(offered == (required, terms, region == "ru") and direct == offered)

        check(prefix + "registration", registration)
        http(prefix + "directory", portal + "/api/game/directory", lambda r: directory(r, region, contract or servers[region]),
             status=(200, 503))
        http(prefix + "leaderboard", portal + "/leaderboard", lambda r: page(r, b"leaderboard"))
        http(prefix + "play", portal + "/play", lambda r: page(r, b"/game/"))
        info = http(prefix + "manifest", portal + "/game/BUILD_INFO.json", package)
        bundles[region] = info

        def entry(response):
            page(response, b"wasm")
            require(info and hashlib.sha256(response.body).hexdigest() == info["sha256"]["index.html"])

        http(prefix + "game", portal + "/game/index.html", entry)

    check("regions.agree", lambda: require(discovered["ru"] and discovered["ru"] == discovered["global"]))
    check("lobbies.compatible", lambda: require(all(servers.values()) and
          market_probe.contract_issue(servers["ru"], servers["global"]) is None))
    app = ORIGINS["production"]["global"][1]
    http("global.landing", "https://www.omoba.io/", lambda r: page(r, b"omoba"))
    http("ru.landing", ORIGINS["production"]["ru"][1] + "/", lambda r: page(r, b"omoba"))
    http("ekza.hub", "https://hub.ekza.io/studio", lambda r: page(r, b"ekza"))
    http("editor.page", app + "/creators/map", lambda r: page(r, b"verdant"))
    published = http("ekza.models", MAP, scene)

    def credits(response):
        data = document(response)
        rows = data["items"]
        require(published and data["schemaVersion"] == 1 and isinstance(rows, list) and len(rows) <= 64)
        authors = {}
        for row in rows:
            key = row["requirementId"]
            require(key not in authors and key in published[1] and published[1][key] == row["sha256"]
                    and re.fullmatch("[a-zA-Z0-9_.-]{3,64}", row["author"])
                    and re.fullmatch("[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}", row["assetId"]))
            authors[key] = (row["author"], "https://hub.ekza.io/authors/" + row["assetId"])
        return authors

    authors = http("ekza.credits", MAP + "/credits", credits, pending=(404,))

    def portal_scene(response):
        require(published and scene(response) == published)
        if authors is not None:
            for row in document(response)["bindings"]:
                require((row.get("author"), row.get("profile")) ==
                        authors.get(row["requirementId"], (None, None)))

    http("editor.scene", app + "/api/creator-map/scene", portal_scene, pending=(404,))

    def editor():
        info = bundles["global"]
        require(info)
        capability(all(info.get(key) == 1 for key in ("mapEditor", "mapExplorer", "mapDraft")))

    check("editor.bundle", editor)
    return results


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--strict", action="store_true", help="Treat rollout gaps as failures")
    parser.add_argument("--network-region", choices=("ru", "global"))
    parser.add_argument("--contract", type=Path, help="Check each lobby against a release manifest")
    output = parser.add_mutually_exclusive_group()
    output.add_argument("--json", action="store_true")
    output.add_argument("--summary", action="store_true", help="Print a Markdown status table")
    args = parser.parse_args(argv)
    contract = None
    if args.contract:
        try:
            contract = json.loads(args.contract.read_bytes())
            require(market_probe.valid_contract(contract))
        except (ValueError, OSError):
            parser.error("invalid compatibility manifest")
    try:
        results = run(strict=args.strict, expected_region=args.network_region, contract=contract)
    except (ValueError, OSError):
        results = {"configuration": "FAIL"}
    if args.json:
        print(json.dumps(results, sort_keys=True))
    elif args.summary:
        print("## OMOBA product checks\n")
        print("GAP means an incomplete rollout. Strict runs count each gap as a failure.\n")
        if "GAP" in results.values():
            print("**Release capabilities incomplete.** See the checks marked GAP below.\n")
        print("| Check | Status |\n| --- | --- |")
        for label, status in results.items():
            print(f"| {label} | {status} |")
    else:
        for label, status in results.items():
            print(status, label)
    return int("FAIL" in results.values())


if __name__ == "__main__":
    sys.exit(main())
