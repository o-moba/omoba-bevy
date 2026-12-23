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

    def test_offline_review_contains_all_local_files(self):
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / "review.html"
            subprocess.run([sys.executable, str(MIRROR / "export.py"), str(output)], check=True)
            text = output.read_text()
            self.assertIn("const screens =", text)
            self.assertIn("const evidence = {};", text)
            self.assertIn("data:image/webp;base64,", text)
            self.assertIn("data:font/ttf;base64,", text)
            self.assertNotIn("<script src=", text)
            self.assertNotIn('rel="stylesheet"', text)
            self.assertNotIn("../../client/assets/", text)
            self.assertNotIn('"art/', text)


if __name__ == "__main__":
    unittest.main()
