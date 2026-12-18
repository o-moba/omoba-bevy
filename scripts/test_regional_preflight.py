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
