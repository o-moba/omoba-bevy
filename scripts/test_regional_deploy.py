import hashlib
import tempfile
import unittest
import zipfile
from datetime import datetime, timezone
from pathlib import Path
from unittest.mock import Mock, patch

import regional_deploy as deploy

SHA = "a" * 40
REF = "refs/tags/" + deploy.TAG
RUN = dict(path=".github/workflows/regional-deploy.yml", id=23, head_sha=SHA, event="release",
           head_branch=deploy.TAG, status="in_progress", run_attempt=1, head_repository={"full_name": deploy.REPO})
APPROVED = dict(user={"id": 12}, state="approved", environments=[{"name": "production-vps"}])
JOBS = {"jobs": [dict(name="deploy", status="in_progress",
                      steps=[dict(name="Wait for VPS receipt", status="in_progress",
                                  started_at=datetime.now(timezone.utc).isoformat())])]}


class Deployment(unittest.TestCase):
    def test_success_only_on_green_main_and_matching_stable_tag(self):
        latest = dict(tag_name=deploy.TAG, draft=False, prerelease=False)
        ci = {"workflow_runs": [dict(head_sha=SHA, conclusion="success")]}
        replies = [latest, dict(sha=SHA), dict(sha=SHA), ci]
        with patch.object(deploy, "api", side_effect=replies) as api:
            deploy.validate(SHA, REF)
            self.assertEqual(api.call_args_list[2].args, ("commits/" + REF,))
        for i, replacement in enumerate([dict(latest, prerelease=True), dict(sha="b"*40),
                                         dict(sha="c"*40), {"workflow_runs": []}]):
            with patch.object(deploy, "api", side_effect=replies[:i] + [replacement]), self.assertRaises(SystemExit):
                deploy.validate(SHA, REF)
        with self.assertRaises(SystemExit):
            deploy.validate(SHA, "refs/heads/main")

    def test_no_pr_fork_rerun_different_tag_or_inactive_job(self):
        for change in [dict(event="pull_request"), dict(head_repository={"full_name": "fork/repo"}),
                       dict(head_sha="b"*40), dict(run_attempt=2), dict(head_branch="main"), dict(status="completed"),
                       dict(path="unrelated.yml")]:
            self.assertFalse(deploy.authorized(dict(RUN, **change), SHA, 12))
        with patch.object(deploy, "api", return_value={"jobs": []}):
            self.assertFalse(deploy.authorized(RUN, SHA, 12))

    def test_expired_receipt_window_blocks_even_an_approved_run(self):
        with patch.object(deploy, "api", side_effect=[JOBS, [APPROVED]]), \
                patch.object(deploy.time, "time", return_value=deploy.time.time() + 3600):
            self.assertFalse(deploy.authorized(RUN, SHA, 12))

    def test_review_must_match_authenticated_owner_and_environment(self):
        for review in [dict(APPROVED, state="rejected"), dict(APPROVED, user={"id": 13}),
                       dict(APPROVED, environments=[{"name": "staging"}]), APPROVED]:
            with patch.object(deploy, "api", side_effect=[JOBS, [review]]):
                self.assertEqual(deploy.authorized(RUN, SHA, 12), review == APPROVED)

    def test_refuse_corrupt_or_extra_files_before_unpacking(self):
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            path = dist / "test.zip"
            with zipfile.ZipFile(path, "w") as archive:
                for name in deploy.expected() + ["../extra"]:
                    archive.writestr(name, "payload")
            with self.assertRaisesRegex(SystemExit, "digest"):
                deploy.unpack(path, "bad", dist)
            with self.assertRaisesRegex(SystemExit, "layout"):
                deploy.unpack(path, "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest(), dist)
            self.assertEqual(list(dist.iterdir()), [path])

    @patch.dict("os.environ", RU_HOST="fixture", RU_IP="192.0.2.10")
    def test_both_checks_before_first_apply_and_guard_each_switch(self):
        steps = []
        def local(script, *args):
            steps.append("ru " + args[0] if "ru/deploy" in script else "verify " + args[3])

        with patch.object(deploy, "local", local), patch.object(deploy, "global_step",
                side_effect=lambda mode, *a: steps.append("global " + mode)):
            deploy.rollout(Path("."), SHA, "global", lambda: steps.append("guard"))
        self.assertEqual(steps, ["ru check", "global check", "guard", "ru apply", "verify ru",
                                 "guard", "global apply", "verify global"])

    @patch.dict("os.environ", RU_HOST="fixture", RU_IP="192.0.2.10")
    def test_global_preflight_failure_never_switches_ru(self):
        guard = Mock()
        with patch.object(deploy, "local") as local, patch.object(deploy, "global_step",
                side_effect=RuntimeError), self.assertRaises(RuntimeError):
            deploy.rollout(Path("."), SHA, "global", guard)
        local.assert_called_once()
        self.assertEqual(local.call_args.args[1], "check")
        guard.assert_not_called()

    def test_failed_rollout_reports_failure_and_never_claims_a_previous_run(self):
        statuses = {"statuses": []}
        with patch.object(deploy, "validate"), patch.object(deploy, "authorized", return_value=True), \
                patch.object(deploy, "api", return_value=statuses), patch.object(deploy, "receipt") as receipt, \
                patch.object(deploy, "download", side_effect=RuntimeError):
            with self.assertRaises(RuntimeError):
                deploy.process(23, SHA, 12, "ru", float("inf"))
            self.assertEqual([c.args[-1] for c in receipt.call_args_list], ["pending", "failure"])
            statuses["statuses"].append({"context": "vps/23"})
            with self.assertRaisesRegex(SystemExit, "already claimed"):
                deploy.process(23, SHA, 12, "ru", float("inf"))
            self.assertEqual(receipt.call_count, 2)
