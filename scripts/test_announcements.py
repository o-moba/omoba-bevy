import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest

import announcements


class NewsTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.directory = Path(folder.name)
        self.feed = self.directory / "announcements.json"
        self.run_command("init")

    def run_command(self, *args, region="ru"):
        result = io.StringIO()
        with contextlib.redirect_stdout(result):
            announcements.main(["--region", region, "--directory", str(self.directory), *args])
        return json.loads(result.getvalue())

    def test_publish_preview_remove(self):
        args = ["publish", "--en", "First match", "--ru", "Первый матч",
                "--start", "2099-01-01T00:00:00Z", "--end", "2099-01-01T04:00:00+03:00"]
        before = self.feed.read_bytes()
        self.assertEqual(len(self.run_command("--dry-run", *args)["items"]), 1)
        self.assertEqual(self.feed.read_bytes(), before)
        post, = self.run_command(*args)["items"]
        self.assertEqual(post["ends_at"] - post["starts_at"], 3600)
        self.assertEqual(post["text"]["ru"], "Первый матч")
        self.assertEqual(self.run_command("list")["items"], [post])
        self.run_command("remove", str(post["id"]))
        self.assertEqual(self.feed.read_bytes(), before)

    def test_failure_keeps_previous_version(self):
        args = ["publish", "--end", "2099-01-01T00:00:00Z"]
        self.run_command(*args, "--en", "Event")
        previous = self.feed.read_bytes()
        for bad in (["init"], ["remove", "0"], args, args + ["--en", "x" * 181],
                    args + ["--en", "a\nb"], args + ["--en", "a", "--start", "2099-02-01T00:00:00Z"]):
            with self.assertRaises(ValueError):
                self.run_command(*bad)
        with self.assertRaises(ValueError):
            self.run_command(*args, "--en", "Test", region="global")
        self.assertEqual(previous, self.feed.read_bytes())
