"""Keep the checked-in HTML design index aligned with native screens and data."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

MIRROR = Path(__file__).resolve().parents[1] / "prototypes/ui-mirror"


class UiMirrorTest(unittest.TestCase):
    def test_native_inventory_and_catalog_are_current(self):
        subprocess.run([sys.executable, str(MIRROR / "sync.py")], check=True)

    def test_lookup_connects_the_score_to_the_practice_return_path(self):
        result = subprocess.run(
            [sys.executable, str(MIRROR / "sync.py"), "--find", "#scoreboard"],
            check=True, capture_output=True, text=True,
        )
        self.assertIn("client/src/edge_hud.rs", result.stdout)
        self.assertIn("ScoreboardGreenRows", result.stdout)
        self.assertIn("#flow/practice-score/", result.stdout)
        self.assertIn("closeScore / #offline-practice", result.stdout)
        self.assertNotIn("#shard-score", result.stdout)

    def test_offline_review_contains_all_local_files(self):
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / "review.html"
            subprocess.run([sys.executable, str(MIRROR / "export.py"), str(output)], check=True)
            text = output.read_text()
            self.assertIn("const screens =", text)
            self.assertIn("const flows =", text)
            self.assertIn("function replayFlow(", text)
            self.assertIn("const evidence = {};", text)
            self.assertIn("data:image/webp;base64,", text)
            self.assertIn("data:font/ttf;base64,", text)
            self.assertNotIn("<script src=", text)
            self.assertNotIn('rel="stylesheet"', text)
            self.assertNotIn("../../client/assets/", text)
            self.assertNotIn('"art/', text)


if __name__ == "__main__":
    unittest.main()
