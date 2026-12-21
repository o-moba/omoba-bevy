"""Run with python3 -m unittest discover -s .agents/skills/omoba-commit/scripts."""

import unittest
from unittest.mock import patch

import check_identity


HUMAN = "Contributor <123+contributor@users.noreply.github.com>"
PLATFORM = "GitHub <noreply@github.com>"
LOCAL = "Unknown <codex@localhost>"


class IdentityChecks(unittest.TestCase):
    def test_effective_committer(self):
        with patch.object(check_identity, "git", side_effect=[HUMAN, LOCAL]):
            self.assertEqual(list(check_identity.findings(None)), [("worktree", "committer")])

    def test_all_commits_and_multiple_trailers(self):
        fields = [
            "a" * 40, HUMAN, PLATFORM, f"fix: first\n\nCo-authored-by: {HUMAN}\n",
            "b" * 40, LOCAL, HUMAN, "fix: second\n",
            "c" * 40, HUMAN, LOCAL, f"fix: third\n\nCo-authored-by: {HUMAN}\n"
            "CO-AUTHORED-BY: Other <123+copilot[bot]@users.noreply.github.com>\n",
            "",
        ]
        with patch.object(check_identity, "git", return_value="\0".join(fields)):
            self.assertEqual(
                list(check_identity.findings("base..head")),
                [("b" * 12, "author"), ("c" * 12, "committer"), ("c" * 12, "co-author")],
            )

    def test_name_and_address_checked_independently(self):
        self.assertTrue(check_identity.is_agent("Codex <unknown@example.org>"))
        self.assertTrue(check_identity.is_agent("Unknown <codex@openai.com>"))
        self.assertFalse(check_identity.is_agent("Claude Martin <cmartin@example.org>"))

    def test_empty_range_and_incomplete_data(self):
        with patch.object(check_identity, "git", return_value=""):
            self.assertEqual(list(check_identity.findings("HEAD..HEAD")), [])
        with patch.object(check_identity, "git", return_value="truncated\0"):
            with self.assertRaises(ValueError):
                list(check_identity.findings("base..head"))
