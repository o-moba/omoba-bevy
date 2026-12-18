"""Process one approved GitHub release from a trusted, clean operator checkout."""

import argparse
import fcntl
import hashlib
import ipaddress
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile
from datetime import datetime
from pathlib import Path

import release

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "ops/vps/ru"))
import ru_host

REPO = "o-moba/omoba-bevy"
WORKFLOW = "regional-deploy.yml"
ENVIRONMENT = "production-vps"
VERSION = release.workspace_version()
TAG = "v" + VERSION
PORTAL = (ROOT / "ops/vps/portal-revision.txt").read_text().strip()
SHA = re.compile("[0-9a-f]{40}")
DEADLINE = 45 * 60


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def api(path, *args):
    data = subprocess.check_output(["gh", "api", "--hostname", "github.com", "repos/" + REPO + "/" + path,
                                    *args], stderr=subprocess.DEVNULL, timeout=60)
    return json.loads(data)


def validate(sha, ref):
    require(SHA.fullmatch(sha) and SHA.fullmatch(PORTAL), "Invalid source revision")
    require(re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", TAG) and ref == "refs/tags/" + TAG, "Stable tag required")
    latest = api("releases/latest")
    require(latest["tag_name"] == TAG and not latest["draft"] and not latest["prerelease"],
            "Expected the latest published stable release")
    for name in ("refs/heads/main", "refs/tags/" + TAG):
        require(api("commits/" + name)["sha"] == sha, "The tag and main must point to this checkout")
    runs = api("actions/workflows/ci.yml/runs?branch=main&event=push&head_sha=" + sha)["workflow_runs"]
    require(runs and runs[0]["head_sha"] == sha and runs[0]["conclusion"] == "success",
            "A successful main CI run is required")


def receipt_open(step):
    if step["name"] != "Wait for VPS receipt" or step["status"] != "in_progress":
        return False
    # Leave time for the operator to report a failure before the job times out.
    started = datetime.fromisoformat(step["started_at"]).timestamp()
    return -60 <= time.time() - started < DEADLINE


def authorized(run, sha, reviewer):
    if not (run["path"] == ".github/workflows/" + WORKFLOW and run["event"] in ("release", "workflow_dispatch")
            and run["head_sha"] == sha and run["head_branch"] == TAG and run["run_attempt"] == 1
            and run["status"] == "in_progress" and run["head_repository"]["full_name"] == REPO):
        return False
    path = f"actions/runs/{run['id']}"
    if not any(job["name"] == "deploy" and job["status"] == "in_progress"
               and any(receipt_open(step) for step in job["steps"]) for job in api(path + "/jobs")["jobs"]):
        return False
    return any(review["state"] == "approved" and review["user"]["id"] == reviewer
               and any(env["name"] == ENVIRONMENT for env in review["environments"])
               for review in api(path + "/approvals"))


def expected():
    names = [f"portal-ru/omoba-portal-ru-{PORTAL[:7]}.tar.gz"]
    for suffix in ("-ru", ""):
        names += [f"{TAG}{suffix}/compatibility.json",
                  f"{TAG}{suffix}/server/omoba-{VERSION}{suffix}-server-linux-x64.tar.gz"]
    return names


def unpack(archive, digest, dist):
    with archive.open("rb") as stream:
        require("sha256:" + hashlib.file_digest(stream, "sha256").hexdigest() == digest, "Bad artifact digest")
    with zipfile.ZipFile(archive) as bundle:
        require(sorted(bundle.namelist()) == sorted(expected()), "Unexpected package layout")
        for item in bundle.infolist():
            require(0 < item.file_size <= 256 * 1024**2, "Invalid package size")
            dest = dist / item.filename
            dest.parent.mkdir(parents=True, exist_ok=True)
            with bundle.open(item) as source, dest.open("xb") as target:
                shutil.copyfileobj(source, target)
    for contract in dist.glob("*/compatibility.json"):
        require(release.read_contract(contract)["release"] == VERSION, "Stale compatibility contract")


def download(run_id, dist):
    items = api(f"actions/runs/{run_id}/artifacts")["artifacts"]
    require(len(items) == 1 and items[0]["name"] == "regional-vps" and not items[0]["expired"],
            "Missing unique regional artifact")
    item = items[0]
    archive = dist / "regional.zip"
    with archive.open("xb") as output:
        subprocess.run(["gh", "api", "--hostname", "github.com",
                        f"repos/{REPO}/actions/artifacts/{item['id']}/zip"],
                       stdout=output, stderr=subprocess.DEVNULL, check=True, timeout=300)
    unpack(archive, item["digest"], dist)


# Only these local source files and one verified package cross the Global boundary.
GLOBAL_FILES = ("ops/vps/global/deploy.py", "ops/vps/ru/ru_host.py",
                "account-api/ops/grants.sql", "account-api/src/global_countries.txt")
REMOTE = """
import json, pathlib, subprocess, sys, tarfile, tempfile
if json.loads(pathlib.Path('/opt/omoba/host.json').read_text()) != {'market':'global','portal':'https://app.omoba.io'}:
    sys.exit(1)
with tempfile.TemporaryDirectory() as tmp:
    with tarfile.open(fileobj=sys.stdin.buffer, mode='r|') as source:
        source.extractall(tmp, filter='data')
    subprocess.run(['python3','-B','ops/vps/global/deploy.py',*sys.argv[1:]], cwd=tmp, check=True)
"""


def global_step(mode, package, sha):
    alias = os.environ["GLOBAL_HOST"]
    require(ru_host.SSH_ALIAS.fullmatch(alias), "Invalid Global alias")
    config = ru_host.ssh_config(alias)
    ip = str(ipaddress.IPv4Address(os.environ["GLOBAL_IP"]))
    require(config and config.get("user") == "root" and config.get("hostname") == ip
            and ip != os.environ["RU_IP"], "Check Global SSH target")
    with package.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    command = shlex.join(["python3", "-B", "-c", REMOTE, mode, "--revision", sha,
                          "--package", package.name, "--sha256", digest])
    with tempfile.TemporaryFile() as data:
        with tarfile.open(fileobj=data, mode="w") as archive:
            for name in GLOBAL_FILES:
                archive.add(ROOT / name, arcname=name, recursive=False)
            archive.add(package, arcname=package.name)
        data.seek(0)
        subprocess.run(["ssh", "-T", *ru_host.DEPLOY_SSH_OPTIONS, alias, command],
                       stdin=data, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)


def local(*args):
    subprocess.run([sys.executable, *args], cwd=ROOT, stdout=subprocess.DEVNULL,
                   stderr=subprocess.DEVNULL, check=True)


def rollout(dist, sha, network, guard):
    portal, contract, ru, _, international = (dist / name for name in expected())
    for mode in ("check", "apply"):
        for market in ("ru", "global"):
            print(market, mode, flush=True)
            if mode == "apply":
                guard()
            if market == "ru":
                local("ops/vps/ru/deploy.py", mode, "--host", os.environ["RU_HOST"],
                      "--ip", os.environ["RU_IP"], "--server", ru, "--portal", portal,
                      "--revision", sha, "--contract", contract, "--network-region", network)
            else:
                global_step(mode, international, sha)
            if mode == "apply":
                local("scripts/deployment_status.py", "--dist", dist, "--market", market,
                      "--network-region", network)


def receipt(sha, run_id, state):
    api(f"statuses/{sha}", "-f", f"context=vps/{run_id}", "-f", "state=" + state,
        "-f", f"target_url=https://github.com/{REPO}/actions/runs/{run_id}")


def process(run_id, sha, reviewer, network, deadline):
    def guard():
        validate(sha, "refs/tags/" + TAG)
        require(time.monotonic() < deadline and authorized(api(f"actions/runs/{run_id}"), sha, reviewer),
                "Approval expired or run stopped")

    guard()
    statuses = api(f"commits/{sha}/status?per_page=100")["statuses"]
    require(not any(s["context"] == f"vps/{run_id}" for s in statuses), "Run already claimed")
    receipt(sha, run_id, "pending")
    try:
        with tempfile.TemporaryDirectory() as tmp:
            download(run_id, Path(tmp))
            rollout(Path(tmp), sha, network, guard)
    except BaseException:
        receipt(sha, run_id, "failure")
        raise
    receipt(sha, run_id, "success")


def watch(network):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True, stderr=subprocess.DEVNULL).strip()

    require(not git("status", "--porcelain"), "Use a clean release checkout")
    sha = git("rev-parse", "HEAD")
    reviewer = json.loads(subprocess.check_output(["gh", "api", "--hostname", "github.com", "user"],
                                                  stderr=subprocess.DEVNULL))["id"]
    deadline = time.monotonic() + DEADLINE
    print("Armed for one approved run of", TAG, sha, flush=True)
    while time.monotonic() < deadline:
        runs = api(f"actions/workflows/{WORKFLOW}/runs?head_sha={sha}&status=in_progress")["workflow_runs"]
        for run in runs:
            if authorized(run, sha, reviewer):
                require(not git("status", "--porcelain") and git("rev-parse", "HEAD") == sha, "Checkout changed")
                process(run["id"], sha, reviewer, network, time.monotonic() + DEADLINE)
                print("Both regions verified")
                return
        time.sleep(20)
    raise SystemExit("No approval received within the release window")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("validate", "watch"))
    parser.add_argument("--network-region", choices=("ru", "global"))
    args = parser.parse_args()
    if args.mode == "validate":
        validate(os.environ["GITHUB_SHA"], os.environ["GITHUB_REF"])
        return
    require(args.network_region and not os.getenv("GITHUB_ACTIONS"), "Use the trusted operator host and region")
    for name in ("RU_HOST", "RU_IP", "GLOBAL_HOST", "GLOBAL_IP"):
        require(os.getenv(name), "Missing " + name)
    with (Path.home() / ".omoba-vps.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        watch(args.network_region)


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        raise SystemExit(f"Stopped ({type(exc).__name__}). Check deployment state before retrying.") from None
