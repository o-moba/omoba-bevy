"""Public checks must never accept an agreement or follow a provider redirect."""
from io import BytesIO
from unittest import TestCase
from unittest.mock import Mock
from urllib.error import HTTPError

import check_regional_sign_in as check


class TermsGate(TestCase):
    def probe(self, status, data, allowed=True):
        client = Mock()
        client.open.side_effect = HTTPError("https://portal.example", status, "", {}, BytesIO(data))
        check.oauth_start(client, "https://portal.example", "google", allowed)
        client.open.assert_called_once()

    def test_requires_an_explicit_agreement_gate(self):
        self.probe(428, b'{"code":"terms_required"}')
        self.probe(404, b'{}', allowed=False)
        for status in (302, 404, 428, 503):
            with self.subTest(status=status), self.assertRaises(ValueError):
                self.probe(status, b'{"code":"unrelated"}')


class UnifiedClient(TestCase):
    def run_check(self, *, api="2", portal="2", client="2", discovery="global"):
        from unittest.mock import patch

        config = {"OMOBA_RELEASE_DISCOVERY_ORIGIN": "https://region.omoba.io",
                  "OMOBA_RELEASE_GLOBAL_LEGAL_VERSION": client}
        seen = []

        def get(_, url):
            seen.append(url)
            headers = {"X-Omoba-Account-Region": "global"}
            if url == "https://region.omoba.io/v1/auth/region":
                return {"region": discovery}, {}
            if url.endswith("/region"):
                return {"region": "global"}, headers
            if url.endswith("/ready"):
                return {"status": "ready"}, headers
            self.assertTrue(url.endswith("/methods"))
            return {"account_region": "global", "methods": ["google", "email"],
                    "registration_version": api if "/v1/" in url else portal}, headers

        argv = ["check", "--market", "global", "--network-region", "global", "--client-config"]
        with (patch.dict(check.os.environ, config), patch("sys.argv", argv),
              patch.object(check, "get_json", side_effect=get), patch.object(check, "oauth_start"),
              patch.object(check, "legal_page", return_value="2"), patch("builtins.print")):
            result = check.main()
        self.assertIn("https://region.omoba.io/v1/auth/region", seen)
        return result

    def test_release_discovery_and_each_edition_must_match(self):
        self.assertEqual(self.run_check(), 0)
        for override in ({"api": "1"}, {"portal": "1"}, {"client": "1"}, {"discovery": "ru"}, {"api": None}):
            with self.subTest(override=override):
                self.assertEqual(self.run_check(**override), 1)


class IncompleteResponse(TestCase):
    def test_partial_response_does_not_hide_remaining_checks_or_print_payload(self):
        from http.client import IncompleteRead
        from unittest.mock import patch

        argv = ["check", "--network-region", "global"]
        with (patch("sys.argv", argv),
              patch.object(check, "get_json", return_value=({"unexpected": "private-example"}, {})),
              patch.object(check, "oauth_start"),
              patch.object(check, "legal_page", side_effect=IncompleteRead(b"private-example")) as pages,
              patch("builtins.print") as output):
            self.assertEqual(check.main(), 1)
        self.assertEqual(pages.call_count, 4)
        self.assertIn("IncompleteRead", str(output.call_args_list))
        self.assertNotIn("private-example", str(output.call_args_list))
