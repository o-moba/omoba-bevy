#!/usr/bin/env python3
"""Update the lobby and Account API on a provisioned international VPS."""

import argparse
import fcntl
import hashlib
import json
import os
import re
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
from pathlib import Path
from urllib.parse import unquote, urlsplit


ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "ops/vps/ru"))
from ru_host import parse_env

OPT = Path("/opt/omoba")
RELEASES = OPT / "releases"
CURRENT = OPT / "current"
BACKUPS = Path("/var/backups/omoba")
MIGRATION_FILE = OPT / "migration-url"
LOBBY = "omoba-lobby.service"
API = "omoba-account-api.service"
API_ORIGIN = "http://127.0.0.1:40550"
PORTAL = "https://app.omoba.io"
GRANTS = ROOT / "account-api/ops/grants.sql"


def refuse(message):
    raise SystemExit(message)


def root_owned(path, file_type, private=False):
    info = path.lstat()
    if not file_type(info.st_mode) or info.st_uid != 0 or info.st_mode & (0o077 if private else 0o022):
        refuse(f"Unexpected ownership, permissions, or file type for {path}")


def psql_env(value, role):
    url = urlsplit(value)
    if (url.scheme not in ("postgresql", "postgres") or url.hostname != "127.0.0.1"
            or url.path != "/omoba" or url.username != role or not url.password or url.query or url.fragment):
        refuse(f"Expected a loopback connection to the international database as {role}")
    env = {key: val for key, val in os.environ.items() if not key.startswith("PG")}
    return {**env, "PGHOST": "127.0.0.1", "PGPORT": str(url.port or 5432),
            "PGDATABASE": "omoba", "PGUSER": role, "PGPASSWORD": unquote(url.password)}


def checked(command, label, env=None, capture=False, timeout=600):
    result = subprocess.run(command, env=env, timeout=timeout, text=True, capture_output=True)
    if result.returncode:
        # Migration and PostgreSQL errors can contain private settings.
        refuse(f"{label} failed (exit {result.returncode})")
    return result.stdout.strip() if capture else None


def artifact(package, sha256):
    name = re.fullmatch(r"(omoba-\d+\.\d+\.\d+-server)-linux-x64\.tar\.gz", package.name)
    if not name:
        refuse("Expected the international Linux server archive from release.py")
    with package.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != sha256:
            refuse("The server archive SHA-256 does not match")
    binaries = {}
    with tarfile.open(package, "r:gz") as archive:
        note = archive.getmember(f"{name[1]}/README.txt")
        if not note.isfile() or not 1 <= note.size <= 16_384:
            refuse("The international archive lacks its release note")
        with archive.extractfile(note) as stream:
            if b"GLOBAL server bundle" not in stream.readline():
                refuse("The bundle is from another market")
        for source, output in (("omoba-server", "server"), ("omoba-account-api", "omoba-account-api")):
            matches = [item for item in archive.getmembers() if item.name == f"{name[1]}/{source}"]
            if len(matches) != 1 or not matches[0].isfile() or not 1 <= matches[0].size <= 100_000_000:
                refuse(f"Invalid archive member {source}")
            with archive.extractfile(matches[0]) as stream:
                data = stream.read()
            if not data.startswith(b"\x7fELF\x02\x01") or data[18:20] != b"\x3e\x00":
                refuse(f"{source} is not a Linux x86-64 binary")
            binaries[output] = data
    return binaries


def preflight():
    if os.geteuid() or os.uname().sysname != "Linux" or os.uname().machine != "x86_64":
        refuse("Run this on the international x86-64 VPS as root")
    for path in (OPT, RELEASES, BACKUPS):
        root_owned(path, stat.S_ISDIR, private=path == BACKUPS)
    marker = OPT / "host.json"
    root_owned(marker, stat.S_ISREG)
    if json.loads(marker.read_text()) != {"market": "global", "portal": PORTAL}:
        refuse("The host is not marked as the international production deployment")
    if Path("/opt/omoba-ru/host.json").exists() or Path("/opt/omoba-dev/host.json").exists():
        refuse("A Russian or dev host marker is present")
    if not CURRENT.is_symlink() or CURRENT.resolve().parent != RELEASES or not (CURRENT / "server").is_file():
        refuse("The current international lobby release must be installed first")
    for path in (OPT / "database.env", OPT / "account-api.env", MIGRATION_FILE):
        root_owned(path, stat.S_ISREG, private=True)
    game, game_problems = parse_env((OPT / "database.env").read_text())
    api, api_problems = parse_env((OPT / "account-api.env").read_text())
    if game_problems or api_problems:
        refuse("A runtime environment file is malformed")
    if (api.get("OMOBA_PORTAL_ORIGIN") != PORTAL or api.get("OMOBA_ACCOUNT_BIND") != "127.0.0.1:40550"
            or api.get("OMOBA_TRUST_LOOPBACK_PROXY") != "1"):
        refuse("Set up the international Account API's loopback ingress before deployment")
    for key in ("OMOBA_PORTAL_SECRET", "OMOBA_SOCIAL_SECRET", "OMOBA_GOOGLE_CLIENT_ID",
                "OMOBA_GOOGLE_CLIENT_SECRET", "OMOBA_SMTP_HOST", "OMOBA_SMTP_USER",
                "OMOBA_SMTP_PASSWORD", "OMOBA_SMTP_FROM", "OMOBA_AUTH_GEOIP_DB",
                "OMOBA_AUTH_GLOBAL_COUNTRIES", "OMOBA_GLOBAL_LEGAL_VERSION"):
        if not api.get(key) or "CHANGE_ME" in api[key]:
            refuse(f"Missing international Account API setting {key}")
    edition = api["OMOBA_GLOBAL_LEGAL_VERSION"]
    if ".." in edition or not re.fullmatch(r"[a-z0-9][a-z0-9.-]{0,31}", edition):
        refuse("Invalid international legal version")
    configured = api["OMOBA_AUTH_GLOBAL_COUNTRIES"]
    if configured != "ALL_EXCEPT_RU":
        supported = set((ROOT / "account-api/src/global_countries.txt").read_text().split())
        if any(country.strip() not in supported for country in configured.split(",")):
            refuse("Invalid international country list")
    geoip = Path(api["OMOBA_AUTH_GEOIP_DB"])
    if not geoip.is_absolute() or not geoip.is_file():
        refuse("The international GeoIP Country database is missing")
    url = MIGRATION_FILE.read_text().strip()
    owner = psql_env(url, "omoba_owner")
    psql = ["psql", "-XAtq", "-v", "ON_ERROR_STOP=1"]
    for settings, role in ((game, "omoba_game"), (api, "omoba_portal")):
        runtime = psql_env(settings.get("OMOBA_DATABASE_URL", ""), role)
        if runtime["PGPORT"] != owner["PGPORT"]:
            refuse("The runtime and migration connections do not target the same database")
        checked([*psql, "-c", "select 1"], f"Checking the {role} connection", runtime)
    checked(["systemctl", "cat", LOBBY, API], "Checking the international services")
    table = checked([*psql, "-c", "select to_regclass('public.career_account_region')"],
                    "Checking the international database", owner, capture=True)
    if table and checked([*psql, "-c", "select region from public.career_account_region"],
                         "Checking the database region", owner, capture=True) != "global":
        refuse("The existing database belongs to another region")
    return url, owner


def lobby_idle():
    lobby_pid = checked(["systemctl", "show", "-p", "MainPID", "--value", LOBBY],
                        "Checking the lobby PID", capture=True)
    for process in Path("/proc").glob("[0-9]*/exe"):
        try:
            executable = Path(os.readlink(process))
        except (FileNotFoundError, PermissionError, ProcessLookupError):
            continue
        if (executable.is_relative_to(RELEASES) and executable.name in ("server", "omoba-server")
                and process.parent.name != lobby_pid):
            refuse("An international match worker is running. Wait for the match to finish.")


def point(release):
    with tempfile.TemporaryDirectory(dir=OPT, prefix=".switch-") as directory:
        link = Path(directory) / "current"
        link.symlink_to(release)
        os.replace(link, CURRENT)


def ready(release):
    for _ in range(30):
        api = subprocess.run(["curl", "--max-time", "2", "--noproxy", "*", "--silent", "--fail",
                              "--dump-header", "-", API_ORIGIN + "/health/ready"],
                             text=True, capture_output=True)
        if (api.returncode == 0 and "x-omoba-account-region: global" in api.stdout.lower().splitlines()
                and runs_binary(LOBBY, release / "server")
                and runs_binary(API, release / "omoba-account-api")):
            return True
        time.sleep(1)
    return False


def runs_binary(unit, expected):
    process = subprocess.run(["systemctl", "show", "-p", "MainPID", "--value", unit],
                             text=True, capture_output=True)
    if process.returncode:
        return False
    try:
        return Path("/proc", process.stdout.strip(), "exe").resolve(strict=True) == expected
    except FileNotFoundError:
        return False


def ship(revision, binaries, url, owner):
    release = RELEASES / revision
    if not release.exists():
        with tempfile.TemporaryDirectory(dir=RELEASES, prefix=".incoming-") as directory:
            staged = Path(directory)
            for name, data in binaries.items():
                binary = staged / name
                binary.write_bytes(data)
                binary.chmod(0o755)
            staged.chmod(0o755)
            staged.rename(release)
    root_owned(release, stat.S_ISDIR)
    for name, data in binaries.items():
        root_owned(release / name, stat.S_ISREG)
        if (release / name).read_bytes() != data:
            refuse("This revision is already staged with different binaries")
    previous = CURRENT.resolve()
    if release == previous and ready(release):
        print("UNCHANGED")
        return
    lobby_idle()
    backup_path = None
    try:
        checked(["systemctl", "stop", LOBBY, API], "Stopping the international services")
        with tempfile.NamedTemporaryFile(dir=BACKUPS, prefix=f"before-{revision[:12]}-", suffix=".dump",
                                         delete=False) as backup:
            checked(["pg_dump", "--format=custom", "--file", backup.name], "Database backup", owner)
            checked(["pg_restore", "--list", backup.name], "Checking the database backup")
            backup_path = backup.name
        print(f"Pre-migration backup {backup_path}", flush=True)
        checked([release / "omoba-account-api", "migrate"], "Database migration",
                {**owner, "OMOBA_DATABASE_URL": url})
        checked(["psql", "-Xq", "--single-transaction", "-v", "ON_ERROR_STOP=1",
                 "-v", "game_role=omoba_game", "-v", "portal_role=omoba_portal",
                 "-f", GRANTS], "Applying database grants", owner)
        point(release)
        checked(["systemctl", "start", API, LOBBY], "Starting the international services")
        if not ready(release):
            refuse("The new release failed its loopback health check")
    except (OSError, SystemExit, subprocess.TimeoutExpired, KeyboardInterrupt):
        point(previous)
        subprocess.run(["systemctl", "restart", API, LOBBY], check=False)
        print("Restored the previous release pointer.", file=sys.stderr)
        if backup_path:
            print(f"Check schema compatibility and {backup_path} before reopening the service.", file=sys.stderr)
        raise
    print(f"DEPLOYED {revision}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("check", "apply"))
    parser.add_argument("--package", required=True, type=Path)
    parser.add_argument("--sha256", required=True)
    parser.add_argument("--revision", required=True)
    args = parser.parse_args()
    if not re.fullmatch(r"[a-f0-9]{64}", args.sha256) or not re.fullmatch(r"[a-f0-9]{40}", args.revision):
        parser.error("Provide the complete Git revision and SHA-256")
    binaries = artifact(args.package, args.sha256)
    if args.mode == "check":
        preflight()
        lobby_idle()
        print("READY")
    else:
        if os.geteuid():
            refuse("Run on the international VPS as root")
        with open("/run/lock/omoba-global-deploy.lock", "a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            url, owner = preflight()
            ship(args.revision, binaries, url, owner)


if __name__ == "__main__":
    main()
