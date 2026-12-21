"""Offline contract and failure-path checks for the public probe."""

import hashlib
import io
import json
import time
import unittest
from contextlib import redirect_stdout
from unittest.mock import patch

import product_health as health

GLOBAL, APP = health.ORIGINS["production"]["global"]
RU, SITE = health.ORIGINS["production"]["ru"]
ENTRY = b"<html>WebAssembly wasm</html>"
DIGEST = hashlib.sha256(ENTRY).hexdigest()
ASSET = "11111111-1111-1111-1111-111111111111"
CONTRACT = dict(health.market_probe.PROBE_CLIENT, protocol=16, release="0.48.0")


def api(data, region=None, status=200):
    return health.Response(status, "application/json", region, json.dumps(data).encode())


def html(body):
    return health.Response(200, "text/html", None, body)


def services(network="global"):
    models = dict(geometryId=health.GEOMETRY, revision=5, bindings=[
        dict(requirementId="tree", sha256=DIGEST)])
    routes = {
        "https://www.omoba.io/": html(b"OMOBA"),
        SITE + "/": html(b"OMOBA"),
        "https://hub.ekza.io/studio": html(b"Ekza Hub"),
        APP + "/creators/map": html(b"Verdant"),
        APP + "/api/creator-map/scene": api(models),
        health.MAP: api(models),
        health.MAP + "/credits": api({"schemaVersion": 1, "items": []}),
    }
    for market, (account, portal) in health.ORIGINS["production"].items():
        choices = ["vk", "email"] if market == "ru" else (["google", "email"] if network == "global" else [])
        methods = dict(account_region=market, methods=choices, registration_version="2",
                       email_password=market == "ru")
        routes[account + "/health/ready"] = api(dict(status="ready"), market)
        routes[account + "/v1/auth/region"] = api(dict(region=network), market)
        routes[account + "/v1/auth/methods"] = api(methods, market)
        routes[portal + "/api/auth/methods"] = api(methods)
        routes[account + "/v1/me"] = api({}, status=403)
        routes[portal + "/api/me"] = api(dict(code="session_expired"), status=401)
        for name in ("privacy", "terms"):
            routes[portal + "/" + name] = html(
                f'<article data-legal-document="{name}" data-legal-version="2" data-legal-status="final">'.encode())
        now = int(time.time() * 1000)
        payload = dict(region=market, contour="production", version=1, sequence=3,
                       policy=dict(maintenance=False, min_release="0.47.0"),
                       lobbies=[dict(status="open", addresses=["192.0.2.1"], port=9000, contract=CONTRACT)],
                       issued_at_ms=now - 1000, expires_at_ms=now + 60000)
        routes[portal + "/api/game/directory"] = api(
            dict(payload=json.dumps(payload), key_id="test", signature="a" * 128))
        routes[portal + "/leaderboard"] = html(b"Leaderboard")
        routes[portal + "/play"] = html(b"/game/")
        routes[portal + "/game/BUILD_INFO.json"] = api(dict(
            renderer="webgl2-3d", mode="local-practice", entry="index.html", version="0.48.0",
            dirty=False, networked=False, ranked=False, mapEditor=1, mapExplorer=1, mapDraft=1,
            sha256={"index.html": DIGEST, "game.wasm": DIGEST}))
        routes[portal + "/game/index.html"] = html(ENTRY)
    return routes


def healthy(endpoint, expected):
    return {"ok": True, "server": CONTRACT}


class HealthTests(unittest.TestCase):
    def setUp(self):
        self.routes = services()

    def run_checks(self, **kwargs):
        return health.run(fetch=self.routes.__getitem__, lobby=healthy, **kwargs)

    def test_both_networks_and_all_routes(self):
        for network in ("ru", "global"):
            self.routes = services(network)
            seen = []

            def fetch(url):
                seen.append(url)
                return self.routes[url]

            result = health.run(strict=True, expected_region=network, fetch=fetch, lobby=healthy)
            self.assertEqual(set(result.values()), {"PASS"}, result)
            self.assertCountEqual(seen, self.routes.keys())

    def test_region_isolation_and_origin_agreement(self):
        self.routes[RU + "/health/ready"].region = "global"
        self.routes[GLOBAL + "/v1/auth/region"] = api(dict(region="ru"), "global")
        self.routes[SITE + "/api/auth/methods"] = api(dict(account_region="ru", methods=["google"]))
        result = self.run_checks()
        for name in ("ru.ready", "ru.portal_methods", "global.methods", "regions.agree"):
            self.assertEqual(result[name], "FAIL", name)

    def test_geo_detection_cannot_self_certify(self):
        self.assertEqual(self.run_checks(expected_region="ru")["ru.region"], "FAIL")

    def test_gaps_block_release_but_not_liveness(self):
        self.routes[health.MAP + "/credits"] = api({}, status=404)
        self.routes[RU + "/v1/auth/methods"] = api({}, status=403)
        self.routes[APP + "/api/game/directory"] = api(dict(code="game_directory_unavailable"), status=503)
        self.routes[SITE + "/api/game/directory"] = html(b"Login")
        self.routes[SITE + "/api/game/directory"].status = 503
        live, strict = self.run_checks(), self.run_checks(strict=True)
        for name in ("ekza.credits", "ru.methods", "global.directory"):
            self.assertEqual((live[name], strict[name]), ("GAP", "FAIL"))
        self.assertEqual(live["ru.directory"], "FAIL")

    def test_account_denials_and_wrong_edition(self):
        self.routes[RU + "/v1/me"] = api({})
        self.routes[APP + "/api/me"] = api({}, status=403)
        self.routes[SITE + "/terms"] = html(
            b'<article data-legal-document="terms" data-legal-version="1" data-legal-status="final">')
        result = self.run_checks()
        for name in ("ru.private_route", "global.guest", "ru.registration"):
            self.assertEqual(result[name], "FAIL", name)

    def test_empty_methods_and_disabled_registration(self):
        for url in (APP + "/api/auth/methods", GLOBAL + "/v1/auth/methods"):
            self.routes[url] = api(dict(account_region="global", methods=[]), "global")
        self.assertEqual(self.run_checks()["global.registration"], "GAP")
        self.assertEqual(self.run_checks(strict=True)["global.registration"], "FAIL")
        self.routes[APP + "/api/auth/methods"] = api(dict(account_region="global", methods=["email"]))
        self.assertEqual(self.run_checks()["global.registration"], "FAIL")

    def test_wrong_body_redirect_tampered_package_and_map_drift(self):
        self.routes[APP + "/api/creator-map/scene"] = api(
            dict(geometryId=health.GEOMETRY, revision=5, bindings=[]))
        self.routes[SITE + "/game/index.html"] = html(ENTRY + b"!")
        self.routes[RU + "/health/ready"] = html(b"ok")
        self.routes[APP + "/play"].status = 302
        result = self.run_checks()
        for name in ("editor.scene", "ru.game", "ru.ready", "global.play"):
            self.assertEqual(result[name], "FAIL", name)
        self.assertEqual(result["global.game"], "PASS")

    def test_unavailable_lobby_does_not_hide_other_region(self):
        def partial(endpoint, expected):
            if endpoint == health.lobbies()["ru"]:
                raise TimeoutError()
            return healthy(endpoint, expected)
        result = health.run(fetch=self.routes.__getitem__, lobby=partial)
        self.assertEqual(result["ru.lobby"], "FAIL")
        self.assertEqual(result["global.lobby"], "PASS")
        self.assertEqual(result["lobbies.compatible"], "FAIL")

    def test_credit_must_match_active_digest_and_directory_must_be_current(self):
        self.routes[health.MAP + "/credits"] = api(dict(schemaVersion=1, items=[
            dict(requirementId="tree", sha256="f" * 64, author="fixture", assetId=ASSET)]))
        with patch.object(health.time, "time", return_value=time.time() + 3600):
            result = self.run_checks()
        self.assertEqual(result["ekza.credits"], "FAIL")
        self.assertEqual(result["global.directory"], "FAIL")

    def test_portal_must_link_the_published_creator(self):
        self.routes[health.MAP + "/credits"] = api(dict(schemaVersion=1, items=[
            dict(requirementId="tree", sha256=DIGEST, author="fixture", assetId=ASSET)]))
        path = APP + "/api/creator-map/scene"
        data = health.document(self.routes[path])
        row = data["bindings"][0]
        row.update(author="fixture", profile="https://example.org/authors/" + ASSET)
        self.routes[path] = api(data)
        self.assertEqual(self.run_checks()["editor.scene"], "FAIL")
        row["profile"] = "https://hub.ekza.io/authors/" + ASSET
        self.routes[path] = api(data)
        self.assertEqual(self.run_checks()["editor.scene"], "PASS")

    def test_directory_must_offer_a_compatible_open_server(self):
        path = APP + "/api/game/directory"
        data = health.document(self.routes[path])
        payload = json.loads(data["payload"])
        payload["lobbies"][0]["contract"]["protocol"] += 1
        self.routes[path] = api(dict(data, payload=json.dumps(payload)))
        self.assertEqual(self.run_checks()["global.directory"], "FAIL")

    def test_protocol_drift(self):
        def other(endpoint, expected):
            self.assertEqual(expected, CONTRACT)
            server = dict(CONTRACT, protocol=17) if endpoint == health.lobbies()["global"] else CONTRACT
            return {"ok": True, "server": server}

        result = health.run(fetch=self.routes.__getitem__, lobby=other, contract=CONTRACT)
        self.assertEqual(result["lobbies.compatible"], "FAIL")

    def test_network_failure_cannot_leak_into_output_or_stop_other_checks(self):
        def fail(url):
            if url == APP + "/api/me":
                raise TimeoutError("private-value")
            return self.routes[url]

        result = health.run(fetch=fail, lobby=healthy)
        self.assertEqual(result["global.guest"], "FAIL")
        self.assertEqual(result["editor.scene"], "PASS")
        for argv in ([], ["--json"], ["--summary"]):
            output = io.StringIO()
            with patch.object(health, "run", return_value=result), redirect_stdout(output):
                self.assertEqual(health.main(argv), 1)
            self.assertNotIn("private-value", output.getvalue())
            self.assertNotIn("https://", output.getvalue())


if __name__ == "__main__":
    unittest.main()
