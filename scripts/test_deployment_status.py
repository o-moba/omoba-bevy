import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

import deployment_status as status


class DeploymentStatus(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dist = Path(folder.name)
        self.version = status.release.workspace_version()
        self.contract = dict(status.release.market_probe.PROBE_CLIENT, release=self.version, protocol=16)
        for market in status.MARKETS:
            path = status.release.dist_path(self.version, self.dist, market=market)
            path.mkdir()
            (path / "compatibility.json").write_text(json.dumps(self.contract))

    def run_probe(self, *args):
        stream = io.StringIO()
        with redirect_stdout(stream):
            code = status.main(["--dist", str(self.dist), *args])
        self.assertNotIn("private-example", stream.getvalue())
        return code, json.loads(stream.getvalue())["markets"]

    def report(self, version):
        checks = {k: {"ok": True, "url": "private-example"} for k in status.PUBLIC_CHECKS}
        checks["lobby_udp"].update(server=dict(self.contract, release=version), address="private-example")
        return {"ready": True, "checks": checks}

    def test_compatible_old_release_fails_and_other_market_still_runs(self):
        with patch.object(status.release, "preflight_report",
                          side_effect=[self.report("0.0.1"), self.report(self.version)]):
            code, markets = self.run_probe()
        self.assertEqual(code, 1)
        self.assertEqual(markets["ru"]["failed"], ["lobby_release"])
        self.assertTrue(markets["global"]["ok"])

    def test_missing_or_stale_contract_does_not_skip_other_market(self):
        ru = status.release.dist_path(self.version, self.dist, market="ru") / "compatibility.json"
        ru.unlink()
        other = status.release.dist_path(self.version, self.dist, market="global") / "compatibility.json"
        other.write_text(json.dumps(dict(self.contract, release="0.0.1")))
        with patch.object(status.release, "preflight_report") as probe:
            code, markets = self.run_probe()
        probe.assert_not_called()
        self.assertEqual(code, 1)
        self.assertEqual(markets["ru"]["failed"], ["missing_or_invalid_contract"])
        self.assertEqual(markets["global"]["failed"], ["stale_contract"])

    def test_rejects_untrusted_labels_and_hides_network_errors(self):
        with patch.object(status.release, "preflight_report",
                          side_effect=[self.report("private-example"), OSError("private-example")]):
            code, markets = self.run_probe()
        self.assertEqual(code, 1)
        self.assertIsNone(markets["ru"]["lobby_release"])
        self.assertFalse(markets["global"]["ok"])

    def test_health_is_not_enough_when_sign_in_fails(self):
        with patch.object(status.release, "preflight_report", return_value=self.report(self.version)), \
                patch.object(status, "sign_in", return_value=False) as login:
            code, markets = self.run_probe("--market", "ru", "--network-region", "global", "--client-config")
        login.assert_called_once_with("ru", "global", True)
        self.assertEqual(code, 1)
        self.assertEqual(markets["ru"]["failed"], ["regional_sign_in"])

    def test_version_check_does_not_start_sign_in_by_default(self):
        with patch.object(status.release, "preflight_report", return_value=self.report(self.version)), \
                patch.object(status, "sign_in") as login:
            code, _ = self.run_probe()
        login.assert_not_called()
        self.assertEqual(code, 0)
