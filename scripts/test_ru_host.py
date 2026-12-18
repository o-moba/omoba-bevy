"""ops/vps/ru/ru_host.py: the RU host tool only ever targets the RU VPS (LR-01).

The host half runs against a temporary filesystem root with fake apt / dpkg-query /
systemctl / ufw / sshd / caddy / runuser psql / useradd / install / ss / ip / pgrep /
node / omoba-account-api / the installed ru_backup.py (LR-03, tested on its own in
test_ru_backup.py) and ru_monitor.py (LR-17, test_ru_monitor.py), fake DNS and fake loopback HTTP, so nothing here needs ssh, root,
PostgreSQL, Caddy or systemd. The Mac half is exercised with ssh, scp and
whois mocked. A bootstrap → ship → ship-portal → status → reboot round runs end to end
against the fakes.
"""
from __future__ import annotations

import contextlib
import dataclasses
import hashlib
import io
import json
import os
import re
import socket
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "ops/vps/ru"))
sys.path.insert(0, str(ROOT / "scripts"))

import markets  # noqa: E402
import ru_host  # noqa: E402

RU_IP = "95.163.10.20"
DEV_IP = "203.0.113.10"
PROD_IP = "77.246.105.57"
VK_ID = "51234567"
GRANTS = (ROOT / ru_host.GRANTS).read_text()
KIT = ru_host.kit()
NAMES = KIT["names"]   # the RU profile of scripts/markets.py
RU_PORTAL = markets.MARKETS["ru"].portal
PASSWORD_IN_SQL = re.compile(r"ALTER ROLE (\w+) LOGIN PASSWORD '([^']+)'")
HAS_DATA_FILTER = hasattr(tarfile, "data_filter")
HEX64 = re.compile(r"[0-9a-f]{64}")


def elf(body: bytes = b"server", machine: bytes = b"\x3e\x00") -> bytes:
    return b"\x7fELF" + bytes([2, 1, 1, 0]) + bytes(8) + b"\x02\x00" + machine + bytes(44) + body


SERVER = elf(b"omoba-server ru 1")
ACCOUNT_API = elf(b"omoba-account-api ru 1")
SERVER_SERVICES = ("omoba-lobby-ru", "omoba-account-api-ru")
TIMERS = (*ru_host.BACKUP_TIMERS, ru_host.MONITOR_TIMER)


def ufw_line(to: str, action: str, source: str, comment: str) -> str:
    return f"{to:<27}{action:<12}{source:<27}" + (f"# {comment}" if comment else "")


class FakeSystem:
    """Just enough of Ubuntu (apt, systemd, ufw, OpenSSH, Caddy, PostgreSQL) for the host half."""

    def __init__(self, root: str):
        self.root = root
        self.calls = []
        self.users = {}
        self.packages = {"openssh-server"}
        self.node_candidate = "18.19.1+dfsg-6ubuntu5"
        self.arch = "x86_64"
        self.ipv4 = {"127.0.0.1", RU_IP}
        self.units = {}
        self.enabled = set()
        self.udp, self.tcp = set(), set()
        self.extra_workers = []
        self.next_pid = 7000
        self.fail_start = set()
        self.fail_sshd_test = False
        self.fail_caddy_validate = False
        self.fail_migrate = False
        self.fail_nft_check = False
        self.nft_loaded = False
        self.ufw = {"active": False, "incoming": "deny", "rules": []}
        self.dns = {NAMES[key]: {socket.AF_INET: {RU_IP}, socket.AF_INET6: set()} for key in ru_host.HOST_KEYS}
        # PostgreSQL after `apt-get install postgresql` (Ubuntu 24.04: 16 with ICU, localhost).
        self.pg = {"version": 160004, "icu": True, "listen": "localhost", "port": 5432}
        self.roles, self.passwords = {}, {}
        self.database_owner = None
        self.schema = False
        self.sql, self.migrations, self.dumps = [], [], []
        self.grants = 0
        # ru_backup.py: whether the owner has filled backup.env and the keys; its runs.
        self.backups_configured = False
        self.fail_backup = False
        self.backup_runs = []
        # ru_monitor.py check (LR-17): [(code, text)] it finds.
        self.monitor_problems = []
        self.write("/etc/os-release", 'ID=ubuntu\nVERSION_ID="24.04"\n')
        self.write("/proc/meminfo", "MemTotal: 4014000 kB\nMemAvailable: 2500000 kB\n")
        self.write("/proc/sys/kernel/random/boot_id", "boot-1\n")
        self.write("/root/.ssh/authorized_keys", "ssh-ed25519 AAAA owner@mac\n")
        os.makedirs(self.p("/etc/systemd/system"))
        os.makedirs(self.p("/etc/ssh/sshd_config.d"))

    def p(self, path):
        return os.path.join(self.root, path.lstrip("/"))

    def write(self, path, text):
        os.makedirs(os.path.dirname(self.p(path)), exist_ok=True)
        Path(self.p(path)).write_text(text)

    def unit(self, name):
        return self.units.setdefault(name, {"active": False, "MainPID": "0", "NRestarts": "0"})

    def resolve(self, host, family):
        return set(self.dns.get(host, {}).get(family, set()))

    def fetch(self, url):
        if url == "http://127.0.0.1:40550/health/ready":
            return (200 if self.schema else 503) if self.unit("omoba-account-api-ru")["active"] else 0
        if url == "http://127.0.0.1:3010/":
            return 200 if self.unit("omoba-portal-ru")["active"] else 0
        raise AssertionError(f"unexpected fetch {url}")

    def __call__(self, args, check=True, input=None, env=None, timeout=None):
        self.calls.append(list(args))
        code, out, *err = self.dispatch(list(args), input, env)
        if check and code:
            raise SystemExit(f"{' '.join(args)} failed")
        return subprocess.CompletedProcess(args, code, out, err[0] if err else "")

    # ---- commands

    def dispatch(self, args, stdin, env):
        name = args[0]
        if name == "systemctl":
            return self.systemctl(args[1:])
        if name == "dpkg-query":
            return (0, "install ok installed") if args[-1] in self.packages else (1, "", "not installed")
        if name == "apt-get":
            if args[1] == "install":
                assert env and env.get("DEBIAN_FRONTEND") == "noninteractive", env
                for package in args[args.index("--no-install-recommends") + 1:]:
                    self.install_package(package)
            return 0, ""
        if name == "apt-cache":
            return 0, f"nodejs:\n  Installed: (none)\n  Candidate: {self.node_candidate}\n"
        if name == "uname":
            return 0, self.arch + "\n"
        if name == "ip":
            return 0, "".join(f"2: eth0    inet {ip}/24 brd x scope global eth0\n" for ip in sorted(self.ipv4))
        if name == "ss":
            sockets = self.udp if args[1] == "-Hlun" else self.tcp
            state = "UNCONN" if args[1] == "-Hlun" else "LISTEN"
            return 0, "".join(f"{state} 0 0 {address}:{port} 0.0.0.0:*\n" for address, port in sorted(sockets))
        if name == "getent":
            user = self.users.get(args[2])
            return (0, f"{args[2]}:x:{user['uid']}:{user['uid']}::{user['home']}:{user['shell']}\n") if user else (2, "")
        if name == "id":
            return (0, f"{os.getuid()}\n") if args[2] in self.users else (1, "")
        if name == "useradd":
            self.users[args[-1]] = {"uid": 990 + len(self.users), "home": args[args.index("--home-dir") + 1],
                                    "shell": args[args.index("--shell") + 1]}
            return 0, ""
        if name == "install":
            assert args[1] == "-d", args
            os.makedirs(args[-1], exist_ok=True)
            os.chmod(args[-1], int(args[args.index("-m") + 1], 8))
            return 0, ""
        if name == "chmod":
            os.chmod(args[2], int(args[1], 8))
            return 0, ""
        if name == "chown":
            return 0, ""
        if name == "ufw":
            return self.ufw_command(args[1:])
        if name == "nft":
            return self.nft(args[1:])
        if name == "sshd":
            return self.sshd(args[1:])
        if name == "caddy":
            if args[1] == "adapt":
                assert args[2:] == ["--adapter", "caddyfile", "--config", "/dev/stdin"], args
                return (0, "{}\n")
            if args[1] == "version":
                return 0, "v2.6.2 h1:abc=\n"
            assert args[1:4] == ["validate", "--adapter", "caddyfile"], args
            return (1, "", "Error: adapting config") if self.fail_caddy_validate else (0, "Valid configuration\n")
        if name == "runuser":
            assert args[1:4] == ["-u", "postgres", "--"], args
            if args[4] == "psql":
                return self.psql(args[4:], stdin)
            raise AssertionError(f"unexpected runuser {args}")
        if name == "pgrep":
            assert args[1:] == ["-u", "omoba-ru", "-x", "omoba-server"], args
            lobby = self.unit("omoba-lobby-ru")
            pids = ([lobby["MainPID"]] if lobby["active"] else []) + [str(pid) for pid in self.extra_workers]
            return (0, "\n".join(pids) + "\n") if pids else (1, "")
        if name == "systemd-analyze":
            return 0, ""
        if name.endswith("/bin/node"):
            found = re.search(rb"v\d+\.\d+\.\d+", Path(name).read_bytes())
            return 0, found.group().decode() + "\n"
        if name.endswith("/omoba-account-api"):
            return self.migrate(args, env)
        if name == "/usr/bin/python3" and args[1] == self.p(ru_host.MONITOR_SCRIPT):
            return self.monitor_tool(args[1:])
        if name == "/usr/bin/python3":
            return self.backup_tool(args[1:])
        raise AssertionError(f"unexpected command {args}")

    def backup_tool(self, args):
        """The installed ru_backup.py (its own behaviour is test_ru_backup.py's)."""
        assert args[0] == self.p(ru_host.BACKUP_SCRIPT) and os.path.isfile(args[0]), args
        command = args[1]
        not_configured = ["OMOBA_BACKUP_TARGET is not set: name the off-host storage in Russia"]
        if command == "config":
            assert args[2:] == ["--json"], args
            ok = self.backups_configured
            return (0 if ok else 1), json.dumps({"ok": ok, "problems": [] if ok else not_configured})
        if command == "check":
            assert args[2:] == ["--json", "--remote"], args
            ok = self.backups_configured
            return (0 if ok else 1), json.dumps({"ok": ok, "problems": [] if ok else not_configured,
                                                 "warnings": [], "facts": {"off_host_sets": 3 if ok else 0}})
        assert command == "backup" and args[2:6] == ["--reason", "pre-migration", "--release", args[5]], args
        local_only = args[6:] == ["--local-only"]
        assert local_only or args[6:] == [], args
        self.backup_runs.append(args[5:])
        if self.fail_backup:
            return 1, "", "ERROR: sftp://backup@store.example:22/omoba failed: Connection refused"
        dump = f"/var/backups/omoba-ru/omoba_ru-before-{args[5]}-20260921T000000Z.dump"
        self.write(dump, "PGDMP")
        self.dumps.append(dump)
        return 0, json.dumps({"name": None if local_only else "omoba-ru-20260921T000000Z-pre-migration.tar.gpg",
                              "rollback_dump": dump, "uploaded": [] if local_only else ["x"],
                              "mode": "local-only" if local_only else None}) + "\n"

    def monitor_tool(self, args):
        """The installed ru_monitor.py (its own behaviour is test_ru_monitor.py's)."""
        assert os.path.isfile(args[0]) and args[1:] == ["check", "--json"], args
        problems = self.monitor_problems
        return (1 if problems else 0), json.dumps({
            "ok": not problems, "problems": [text for _, text in problems], "codes": [code for code, _ in problems],
            "warnings": ["no Telegram bot in /opt/omoba-ru/alerts.env: alerts reach the journal only"],
            "facts": {"disk": {"/": {"free_percent": 71.0}}, "workers": {"live": 0}, "units": {}}})

    def install_package(self, package):
        self.packages.add(package)
        if package == "postgresql":
            self.enabled.add("postgresql")
            self.unit("postgresql")["active"] = True
            self.tcp.add(("127.0.0.1", 5432))
        if package == "caddy":
            # Ubuntu's caddy package brings its system user (Caddy runs as it).
            self.users["caddy"] = {"uid": 985, "home": "/var/lib/caddy", "shell": "/usr/sbin/nologin"}
            self.enabled.add("caddy")
            self.unit("caddy")["active"] = True
            self.tcp.add(("*", 443))
            self.write("/etc/caddy/Caddyfile", ":80 {\n\troot * /usr/share/caddy\n\tfile_server\n}\n")

    def systemctl(self, args):
        verb = args[0]
        if verb == "show":
            unit = args[1]
            if args[3] == "LoadState":
                return 0, ("loaded" if unit in self.units else "not-found") + "\n"
            return 0, str(self.unit(unit).get(args[3], "")) + "\n"
        if verb == "is-active":
            return (0 if self.units.get(args[2], {}).get("active") else 3), ""
        if verb == "is-enabled":
            return (0, "enabled\n") if args[1] in self.enabled else (1, "disabled\n")
        if verb == "daemon-reload":
            return 0, ""
        unit = args[1]
        assert unit in ("caddy", "postgresql", "ssh.service", "systemd-journald", *SERVER_SERVICES, "omoba-portal-ru",
                        "omoba-limits-ru", *TIMERS), args
        if verb == "enable":
            self.enabled.add(unit)
        elif verb == "disable":
            self.enabled.discard(unit)
        elif verb == "stop":
            self.stop(unit)
        elif verb in ("start", "restart"):
            self.stop(unit)
            return self.start(unit)
        elif verb not in ("reload", "try-reload-or-restart"):
            raise AssertionError(f"unexpected systemctl {args}")
        return 0, ""

    def nft(self, args):
        if args[:2] == ["-c", "-f"]:
            assert os.path.isfile(args[2]), args
            return (1, "", "Error: syntax error, unexpected newline") if self.fail_nft_check else (0, "")
        if args == ["list", "table", "inet", "omoba_limits"]:
            return (0, "table inet omoba_limits {\n}\n") if self.nft_loaded else (1, "", "Error: No such file or directory")
        raise AssertionError(f"unexpected nft {args}")

    def stop(self, unit):
        state = self.unit(unit)
        state.update(active=False, MainPID="0")
        if unit == "omoba-limits-ru":
            self.nft_loaded = False
        if unit == "omoba-lobby-ru":
            self.udp.discard(("0.0.0.0", 4000))
        self.tcp.discard({"omoba-account-api-ru": ("127.0.0.1", 40550),
                          "omoba-portal-ru": ("127.0.0.1", 3010)}.get(unit))

    def start(self, unit):
        state = self.unit(unit)
        if unit in self.fail_start:
            return 1, "", "start failed"
        if unit in SERVER_SERVICES:
            name = "omoba-server" if unit == "omoba-lobby-ru" else "omoba-account-api"
            binary = self.p(f"/opt/omoba-ru/current/{name}")
            if not os.path.isfile(binary):
                return 1, "", "exec failed"
            pid = self.next_pid
            self.next_pid += 1
            os.makedirs(self.p(f"/proc/{pid}"), exist_ok=True)
            os.symlink(os.path.realpath(binary), self.p(f"/proc/{pid}/exe"))
            state["MainPID"] = str(pid)
            if unit == "omoba-lobby-ru":
                self.udp.add(("0.0.0.0", 4000))
            else:
                self.tcp.add(("127.0.0.1", 40550))
        elif unit == "omoba-portal-ru":
            if not os.path.isfile(self.p("/opt/omoba-ru/portal/current/server.js")):
                return 1, "", "exec failed"
            self.tcp.add(("127.0.0.1", 3010))
        elif unit == "omoba-limits-ru":
            if not os.path.isfile(self.p(ru_host.NFT_RULES)) or "nftables" not in self.packages:
                return 1, "", "nft: no such file"
            self.nft_loaded = True
        state["active"] = True
        state["NRestarts"] = "0"
        return 0, ""

    def boot(self):
        """A reboot: everything stops, then systemd starts what is enabled, in dependency order."""
        for unit in list(self.units):
            self.stop(unit)
        Path(self.p("/proc/sys/kernel/random/boot_id")).write_text("boot-2\n")
        for unit in ("postgresql", "caddy", "omoba-limits-ru", "omoba-lobby-ru", "omoba-account-api-ru",
                     "omoba-portal-ru", *TIMERS):
            if unit in self.enabled:
                self.start(unit)

    def ufw_command(self, args):
        if args == ["status", "verbose"]:
            if not self.ufw["active"]:
                return 0, "Status: inactive\n"
            lines = ["Status: active", "Logging: on (low)",
                     f"Default: {self.ufw['incoming']} (incoming), allow (outgoing), disabled (routed)",
                     "New profiles: skip", "", ufw_line("To", "Action", "From", ""), ufw_line("--", "------", "----", "")]
            lines += [ufw_line(to, f"{action.upper()} IN", "Anywhere", comment) for action, to, comment in self.ufw["rules"]]
            lines += [ufw_line(f"{to} (v6)", f"{action.upper()} IN", "Anywhere (v6)", comment)
                      for action, to, comment in self.ufw["rules"]]
            return 0, "\n".join(lines) + "\n"
        if args[0] == "default":
            if args[2] == "incoming":
                self.ufw["incoming"] = args[1]
            return 0, ""
        if args[0] in ("allow", "limit", "deny"):
            assert args[2] == "comment", args
            if not any(rule[1] == args[1] for rule in self.ufw["rules"]):
                self.ufw["rules"].append((args[0], args[1], args[3]))
            return 0, ""
        if args[:2] == ["--force", "delete"]:
            self.ufw["rules"] = [rule for rule in self.ufw["rules"] if rule[1] != args[3]]
            return 0, ""
        if args == ["--force", "enable"]:
            self.ufw["active"] = True
            return 0, ""
        raise AssertionError(f"unexpected ufw {args}")

    def sshd(self, args):
        if args == ["-t"]:
            return (255, "", "line 3: Bad configuration option") if self.fail_sshd_test else (0, "")
        assert args == ["-T"], args
        keys_only = os.path.isfile(self.p("/etc/ssh/sshd_config.d/00-omoba-ru.conf"))
        values = {"port": "22", "pubkeyauthentication": "yes",
                  "passwordauthentication": "no" if keys_only else "yes",
                  "kbdinteractiveauthentication": "no",
                  "permitemptypasswords": "no",
                  "permitrootlogin": "without-password" if keys_only else "yes",
                  "authenticationmethods": "publickey" if keys_only else "any"}
        return 0, "".join(f"{key} {value}\n" for key, value in values.items())

    def psql(self, args, sql):
        database = args[args.index("-d") + 1]
        assert "ON_ERROR_STOP=1" in args and database in ("postgres", "omoba_ru"), args
        tag = sql.splitlines()[0]
        self.sql.append((database, tag))
        if "postgresql" not in self.packages:
            return 2, "", "psql: not found"
        if tag == "-- ru_host:state":
            return 0, json.dumps({**self.pg, "roles": self.roles, "database_owner": self.database_owner}) + "\n"
        if tag == "-- ru_host:schema":
            return 0, "t\n" if self.schema else "f\n"
        if tag == "-- ru_host:bootstrap":
            assert "LOCALE ''C.UTF-8''" in sql and "TEMPLATE template0" in sql
            for role in ru_host.DB_ROLES:
                self.roles.setdefault(role, False)
            self.database_owner = self.database_owner or "omoba_owner"
            for role, password in PASSWORD_IN_SQL.findall(sql):
                self.roles[role] = True
                self.passwords[role] = password
            return 0, ""
        if tag == "-- ru_host:owner-login":
            assert "VALID UNTIL" in sql
            role, password = PASSWORD_IN_SQL.search(sql).groups()
            self.roles[role] = True
            self.passwords[role] = password
            return 0, ""
        if tag == "-- ru_host:grants":
            assert database == "omoba_ru" and "SET ROLE omoba_owner;" in sql and ':"game_role"' in sql
            assert "\\set game_role omoba_game" in sql and "\\set portal_role omoba_portal" in sql
            self.grants += 1
            return 0, ""
        if tag == "-- ru_host:owner-nologin":
            self.roles["omoba_owner"] = False
            self.passwords.pop("omoba_owner", None)
            return 0, ""
        raise AssertionError(f"unexpected SQL batch {tag}")

    def migrate(self, args, env):
        assert args[1:] == ["migrate"], args
        url = urlsplit(env["OMOBA_DATABASE_URL"])
        assert (url.username, url.hostname, url.port, url.path) == ("omoba_owner", "127.0.0.1", 5432, "/omoba_ru")
        assert self.roles.get("omoba_owner") and url.password == self.passwords["omoba_owner"]
        self.migrations.append(env["OMOBA_DATABASE_URL"])
        if self.fail_migrate:
            return 1, "", f"migration failed for {env['OMOBA_DATABASE_URL']}"
        self.schema = True
        return 0, "Career and Account API migrations ready.\n"


def tree(root: str) -> dict:
    found = {}
    for directory, dirs, files in os.walk(root):
        for name in dirs + files:
            path = os.path.join(directory, name)
            if os.path.islink(path):
                found[path] = "-> " + os.readlink(path)
            elif os.path.isfile(path):
                found[path] = Path(path).read_bytes()
            else:
                found[path] = "dir"
    return found


def node_tarball(directory: str, version: str = "22.11.0") -> Path:
    path = Path(directory) / f"node-v{version}-linux-x64.tar.xz"
    top = f"node-v{version}-linux-x64"
    with tarfile.open(path, "w:xz") as archive:
        def add(name, data=None, link=None, mode=0o644):
            info = tarfile.TarInfo(f"{top}/{name}")
            if link:
                info.type, info.linkname = tarfile.SYMTYPE, link
                archive.addfile(info)
            else:
                info.size, info.mode = len(data), mode
                archive.addfile(info, io.BytesIO(data))
        add("bin/node", elf(f"node v{version}".encode()), mode=0o755)
        add("lib/node_modules/npm/bin/npm-cli.js", b"// npm\n")
        add("bin/npm", link="../lib/node_modules/npm/bin/npm-cli.js")
    return path


def portal_tree(directory: Path, market: str = "ru (ekza off, supporter off, vk_sign_in on)",
                contour: str = "production", extra=None) -> Path:
    env = json.dumps({"OMOBA_BUILT_CONTOUR": contour, "OMOBA_BUILT_MARKET": market}, separators=(",", ":"))
    files = {"server.js": f"const nextConfig = {{\"env\":{env}}};\nrequire('next')\n",
             "package.json": "{}\n", ".next/BUILD_ID": "build-1\n", ".next/static/chunks/app.js": "x\n",
             "node_modules/next/package.json": "{}\n", "public/brand/logo.svg": "<svg/>\n", **(extra or {})}
    for name, text in files.items():
        (directory / name).parent.mkdir(parents=True, exist_ok=True)
        (directory / name).write_bytes(text if isinstance(text, bytes) else text.encode())
    return directory


def portal_bundle(directory: str, revision: str = "abc1234", **kwargs) -> Path:
    name = f"omoba-portal-ru-{revision}"
    stage = Path(directory) / "stage" / name
    stage.mkdir(parents=True)
    portal_tree(stage, **kwargs)
    (stage / "server.js").chmod(0o600)   # as from a Mac with umask 077
    bundle = Path(directory) / f"{name}.tar.gz"
    with tarfile.open(bundle, "w:gz") as archive:
        archive.add(str(stage), arcname=name)
    return bundle


class HostCase(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.root = self.temporary.name
        self.fake = FakeSystem(self.root)
        self.host = self.fresh()

    def tearDown(self):
        for path in ru_host.FOREIGN_PATHS:
            self.assertFalse(os.path.lexists(self.fake.p(path)) and path not in getattr(self, "planted", ()),
                             f"the RU tool created {path}")
        for call in self.fake.calls:
            if call[0] in ("useradd", "install", "chmod", "chown"):
                for arg in call[1:]:
                    local = arg[len(self.root):] if arg.startswith(self.root) else arg
                    self.assertFalse(ru_host.touches_foreign(local), call)
            if call[0] == "useradd":
                self.assertIn(call[-1], ("omoba-ru", "omoba-portal-ru"))
        self.temporary.cleanup()

    def fresh(self):
        return ru_host.Host(self.root, run=self.fake, sleep=lambda _: None, resolve=self.fake.resolve,
                            fetch=self.fake.fetch, root_uid=os.getuid(), now=lambda: 1_790_000_000)

    def payload(self, **extra):
        return {"expected_ip": RU_IP, "dev_ip": None, "behind_nat": False, "units": dict(KIT["units"]),
                "examples": dict(KIT["examples"]), "caddyfile": KIT["caddyfile"], "names": dict(NAMES),
                "nftables": KIT["nftables"], "limits_unit": KIT["limits_unit"],
                "backup_kit_z": KIT["backup_kit_z"], "monitor_kit_z": KIT["monitor_kit_z"], **extra}

    def bootstrap(self, **extra):
        return self.fresh().bootstrap(self.payload(kind="bootstrap", vkid=VK_ID, **extra))

    def env(self, kind):
        return ru_host.parse_env(Path(self.fake.p(ru_host.ENV_PATHS[kind])).read_text())[0]

    def server_payload(self, version="0.45.0", revision="abc1234", server=SERVER, account_api=ACCOUNT_API):
        release = f"{version}-ru-{revision}"
        sha, api = hashlib.sha256(server).hexdigest(), hashlib.sha256(account_api).hexdigest()
        return self.payload(kind="server", release=release, grants=GRANTS, sha256=sha, account_api_sha256=api,
                            build={"market": "ru", "release": release, "sha256": sha, "account_api_sha256": api})

    def ship(self, payload=None, server=SERVER, account_api=ACCOUNT_API):
        payload = payload or self.server_payload(server=server, account_api=account_api)
        stage = self.fresh().stage(payload)
        for target in stage["upload_to"]:
            name = os.path.basename(target)[:-len(".part")]
            Path(self.fake.p(target)).write_bytes({"omoba-server": server, "omoba-account-api": account_api}[name])
        return self.fresh().activate_server(payload), payload

    def portal_payload(self, bundle: Path):
        digest = ru_host.sha256_file(str(bundle))
        revision = ru_host.PORTAL_BUNDLE.fullmatch(bundle.name).group(1)
        return self.payload(kind="portal", release=f"{revision[:7]}-{digest[:8]}", file=bundle.name, sha256=digest)

    def ship_portal(self, bundle: Path):
        payload = self.portal_payload(bundle)
        stage = self.fresh().stage(payload)
        for target in stage["upload_to"]:
            Path(self.fake.p(target)).write_bytes(bundle.read_bytes())
        return self.fresh().activate_portal(payload), payload

    def install_node(self):
        with tempfile.TemporaryDirectory() as directory:
            tarball = node_tarball(directory)
            node = {"file": tarball.name, "version": "22.11.0", "sha256": ru_host.sha256_file(str(tarball))}
            stage = self.fresh().stage(self.payload(kind="node", node=node))
            for target in stage["upload_to"]:
                Path(self.fake.p(target)).write_bytes(tarball.read_bytes())
            return node


class RuKitTest(unittest.TestCase):
    """The repository's units, env examples and Caddyfile are what the tool installs."""

    def test_the_repository_units_pass_every_rule(self):
        for kind, text in KIT["units"].items():
            self.assertEqual(ru_host.unit_problems(kind, text, (NAMES["zone"],)), [], kind)

    def test_lobby_and_account_api_wait_for_postgres_and_never_give_up(self):
        for kind in ("lobby", "account-api"):
            directives, _ = ru_host.parse_unit(KIT["units"][kind])
            for key in ("Unit.After", "Unit.Wants"):
                self.assertIn("postgresql.service", " ".join(directives[key]).split(), (kind, key))
            self.assertEqual(directives["Unit.StartLimitIntervalSec"], ["0"])
            self.assertEqual(directives["Service.Restart"], ["always"])
            self.assertNotIn("Unit.StartLimitBurst", directives)

    def test_the_portal_unit_restarts_always_with_caps_and_its_own_user(self):
        directives, environment = ru_host.parse_unit(KIT["units"]["portal"])
        self.assertEqual(directives["Service.Restart"], ["always"])
        self.assertEqual(directives["Service.User"], ["omoba-portal-ru"])
        self.assertNotEqual(directives["Service.User"], ru_host.parse_unit(KIT["units"]["lobby"])[0]["Service.User"])
        self.assertTrue(directives["Service.MemoryMax"] and directives["Service.MemoryHigh"])
        self.assertTrue(directives["Service.CPUQuota"] and directives["Service.TasksMax"])
        self.assertEqual(environment["HOSTNAME"], ["127.0.0.1"], "Next.js binds loopback only")
        self.assertEqual(directives["Service.ExecStart"],
                         ["/opt/omoba-ru/node/current/bin/node /opt/omoba-ru/portal/current/server.js"])

    def test_a_weakened_unit_is_refused(self):
        lobby = KIT["units"]["lobby"]
        cases = {
            "Restart": lobby.replace("Restart=always", "Restart=on-failure"),
            "StartLimitIntervalSec": lobby.replace("StartLimitIntervalSec=0", "StartLimitIntervalSec=120"),
            "postgresql.service": lobby.replace("After=network-online.target postgresql.service",
                                                "After=network-online.target"),
            "OMOBA_DATABASE_URL": lobby.replace("[Service]\n", "[Service]\nEnvironment=OMOBA_DATABASE_URL=x\n"),
            "production/dev path": lobby.replace("ReadWritePaths=/var/lib/omoba-ru",
                                                 "ReadWritePaths=/var/lib/omoba-ru /var/lib/omoba"),
            "another contour": lobby.replace("[Service]\n", "[Service]\nEnvironment=OMOBA_REGISTRY_URL="
                                                           "https://registry.ekza.io\n"),
            "overlap": lobby.replace("OMOBA_MATCH_FIRST_PORT=41000", "OMOBA_MATCH_FIRST_PORT=3999"),
            "OMOBA_CHAT": lobby.replace("Environment=OMOBA_CHAT=off", "Environment=OMOBA_CHAT=on"),
            # Workers must survive a lobby restart: the next lobby adopts them (LR-09).
            "KillMode": lobby.replace("KillMode=process", "KillMode=control-group"),
            "SendSIGHUP": lobby.replace("SendSIGHUP=no\n", ""),
        }
        for needle, text in cases.items():
            problems = ru_host.unit_problems("lobby", text)
            self.assertTrue(any(needle in problem for problem in problems), (needle, problems))
        portal = KIT["units"]["portal"].replace("MemoryMax=512M\n", "")
        self.assertTrue(any("MemoryMax" in p for p in ru_host.unit_problems("portal", portal)))

    def test_the_backup_units_and_example_pass_every_rule(self):
        backup = ru_host.decode_backup_kit(KIT["backup_kit_z"])
        self.assertEqual(set(backup["units"]), set(ru_host.BACKUP_UNITS))
        self.assertEqual(ru_host.backup_kit_problems(backup, (NAMES["zone"],)), [])
        self.assertEqual(ru_host.backup_example_problems(backup["env_example"]), [])
        self.assertEqual(backup["script"], (ROOT / "ops/vps/ru/ru_backup.py").read_text())
        for name, command in ru_host.BACKUP_COMMANDS.items():
            directives, _ = ru_host.parse_unit(backup["units"][name])
            self.assertEqual(directives["Service.ExecStart"],
                             [f"/usr/bin/python3 /opt/omoba-ru/backup/ru_backup.py {command}"])
        timer = ru_host.parse_unit(backup["units"]["omoba-backup-ru.timer"])[0]
        self.assertEqual(timer["Timer.OnCalendar"], ["*-*-* 00:30:00 UTC"])
        self.assertEqual(timer["Timer.Persistent"], ["true"])
        drill = ru_host.parse_unit(backup["units"]["omoba-restore-drill-ru.timer"])[0]
        self.assertEqual(drill["Timer.OnCalendar"], ["*-*-02 02:30:00 UTC"], "monthly")

    def test_a_weakened_backup_unit_or_example_is_refused(self):
        backup = ru_host.decode_backup_kit(KIT["backup_kit_z"])
        service, timer = backup["units"]["omoba-backup-ru.service"], backup["units"]["omoba-backup-ru.timer"]
        cases = {
            ("omoba-backup-ru.service", "ExecStart"): service.replace("--reason nightly", "--reason manual"),
            ("omoba-backup-ru.service", "ReadWritePaths"): service.replace("ReadWritePaths=/var/backups/omoba-ru",
                                                                            "ReadWritePaths=/var/backups"),
            ("omoba-backup-ru.service", "postgresql.service"): service.replace(
                "Wants=network-online.target postgresql.service", "Wants=network-online.target"),
            ("omoba-backup-ru.service", "production/dev path"): service.replace(
                "ReadWritePaths=/var/backups/omoba-ru", "ReadWritePaths=/var/backups/omoba-ru /var/lib/omoba"),
            ("omoba-backup-ru.service", "[Install]"): service + "\n[Install]\nWantedBy=multi-user.target\n",
            ("omoba-backup-ru.timer", "Persistent"): timer.replace("Persistent=true", "Persistent=false"),
            ("omoba-backup-ru.timer", "OnCalendar"): timer.replace("OnCalendar=*-*-* 00:30:00 UTC\n", ""),
        }
        for (name, needle), text in cases.items():
            problems = ru_host.backup_unit_problems(name, text)
            self.assertTrue(any(needle in problem for problem in problems), (needle, problems))
        example = backup["env_example"]
        for needle, text in {"unknown setting": example + "OMOBA_BACKUP_TARGT=s3://x/y\n",
                             "placeholder": example.replace("#OMOBA_TELEGRAM_BOT_TOKEN=CHANGE_ME",
                                                            "OMOBA_TELEGRAM_BOT_TOKEN=123:abc"),
                             "inside /opt/omoba-ru/backup-keys": example.replace(
                                 "/opt/omoba-ru/backup-keys/backup-public.asc", "/root/backup-public.asc")}.items():
            self.assertTrue(any(needle in problem for problem in ru_host.backup_example_problems(text)), needle)
        broken = dict(backup, units={**backup["units"], "omoba-backup-ru.timer": timer.replace("Persistent=true", "")})
        payload = HostCase.payload(self, backup_kit_z=ru_host.encode_backup_kit(broken))
        with self.assertRaises(ru_host.Refused) as refused:
            ru_host.Host(tempfile.gettempdir(), run=lambda *a, **k: None).payload_backup_kit(payload)
        self.assertIn("Persistent", refused.exception.message)

    def test_every_ru_unit_alerts_on_failure(self):
        """LR-17: the services, the backup jobs and the host check name the alert template;
        the template itself does not (an alert about the alert would loop)."""
        backup = ru_host.decode_backup_kit(KIT["backup_kit_z"])
        monitor = ru_host.decode_monitor_kit(KIT["monitor_kit_z"])
        named = {**{ru_host.UNIT_FILES[kind]: text for kind, text in KIT["units"].items()},
                 **{name: text for name, text in backup["units"].items() if name.endswith(".service")},
                 ru_host.MONITOR_SERVICE: monitor["units"][ru_host.MONITOR_SERVICE],
                 ru_host.LIMITS_UNIT_FILE: KIT["limits_unit"]}
        self.assertEqual(len(named), 8)
        for name, text in named.items():
            self.assertEqual(ru_host.parse_unit(text)[0]["Unit.OnFailure"], ["omoba-alert-ru@%n.service"], name)
        template = ru_host.parse_unit(monitor["units"][ru_host.ALERT_UNIT])[0]
        self.assertNotIn("Unit.OnFailure", template)
        self.assertEqual(template["Service.ExecStart"],
                         ["/usr/bin/python3 /opt/omoba-ru/monitor/ru_monitor.py unit-failed %i"])
        lobby = KIT["units"]["lobby"].replace("OnFailure=omoba-alert-ru@%n.service\n", "")
        self.assertTrue(any("OnFailure" in problem for problem in ru_host.unit_problems("lobby", lobby)))
        job = backup["units"]["omoba-backup-ru.service"].replace("OnFailure=omoba-alert-ru@%n.service\n", "")
        self.assertTrue(any("OnFailure" in problem for problem in ru_host.backup_unit_problems("omoba-backup-ru.service", job)))
        limits = KIT["limits_unit"].replace("OnFailure=omoba-alert-ru@%n.service\n", "")
        self.assertTrue(any("OnFailure" in problem for problem in ru_host.limits_unit_problems(limits)))
        # Every PostgreSQL cluster unit too, by a drop-in for postgresql@.service: Ubuntu's
        # postgresql.service is only a wrapper that stays active.
        self.assertEqual(ru_host.parse_unit(monitor["pg_alert"])[0], {"Unit.OnFailure": ["omoba-alert-ru@%n.service"]})
        self.assertEqual(ru_host.PG_ALERT_DROPIN, "/etc/systemd/system/postgresql@.service.d/50-omoba-ru-alert.conf")

    def test_the_monitor_kit_passes_every_rule(self):
        monitor = ru_host.decode_monitor_kit(KIT["monitor_kit_z"])
        self.assertEqual(set(monitor["units"]), set(ru_host.MONITOR_UNITS))
        self.assertEqual(ru_host.monitor_kit_problems(monitor, (NAMES["zone"],)), [])
        self.assertEqual(ru_host.alerts_example_problems(monitor["env_example"]), [])
        self.assertEqual(monitor["script"], (ROOT / "ops/vps/ru/ru_monitor.py").read_text())
        timer = ru_host.parse_unit(monitor["units"][ru_host.MONITOR_TIMER])[0]
        self.assertEqual(timer["Timer.OnCalendar"], ["*-*-* *:00/5:00"], "every 5 minutes")
        journald = ru_host.parse_unit(monitor["journald"])[0]
        self.assertEqual(journald["Journal.SystemMaxUse"], ["1G"])
        self.assertEqual(journald["Journal.MaxRetentionSec"], ["30day"])
        self.assertEqual(journald["Journal.Storage"], ["persistent"])

    def test_a_weakened_monitor_kit_is_refused(self):
        monitor = ru_host.decode_monitor_kit(KIT["monitor_kit_z"])
        template, check = monitor["units"][ru_host.ALERT_UNIT], monitor["units"][ru_host.MONITOR_SERVICE]
        cases = {
            (ru_host.ALERT_UNIT, "would loop"): template.replace("[Service]", "OnFailure=omoba-alert-ru@%n.service\n\n[Service]"),
            (ru_host.ALERT_UNIT, "ExecStart"): template.replace("unit-failed %i", "unit-failed x"),
            (ru_host.MONITOR_SERVICE, "OnFailure"): check.replace("OnFailure=omoba-alert-ru@%n.service\n", ""),
            (ru_host.MONITOR_SERVICE, "StateDirectory"): check.replace("StateDirectory=omoba-ru-monitor\n", ""),
            (ru_host.MONITOR_SERVICE, "ReadWritePaths"): check.replace("[Service]\n", "[Service]\nReadWritePaths=/opt\n"),
            (ru_host.MONITOR_SERVICE, "[Install]"): check + "\n[Install]\nWantedBy=multi-user.target\n",
            (ru_host.MONITOR_SERVICE, "production/dev path"): check.replace(
                "ExecStart=/usr/bin/python3", "ExecStartPre=/opt/omoba/x\nExecStart=/usr/bin/python3"),
            (ru_host.MONITOR_TIMER, "OnCalendar"): monitor["units"][ru_host.MONITOR_TIMER].replace(
                "OnCalendar=*-*-* *:00/5:00\n", ""),
        }
        for (name, needle), text in cases.items():
            problems = ru_host.monitor_unit_problems(name, text)
            self.assertTrue(any(needle in problem for problem in problems), (name, needle, problems))
        for needle, text in {"SystemMaxUse": monitor["journald"].replace("SystemMaxUse=1G\n", ""),
                             "MaxRetentionSec": monitor["journald"].replace("MaxRetentionSec=30day\n", ""),
                             "persistent": monitor["journald"].replace("Storage=persistent", "Storage=volatile")}.items():
            self.assertTrue(any(needle in problem for problem in ru_host.journald_problems(text)), needle)
        example = monitor["env_example"]
        for needle, text in {"unknown setting": example + "OMOBA_ALERT_DISK=5\n",
                             "placeholder": example.replace("#OMOBA_TELEGRAM_BOT_TOKEN=CHANGE_ME",
                                                            "OMOBA_TELEGRAM_BOT_TOKEN=123:abc")}.items():
            self.assertTrue(any(needle in problem for problem in ru_host.alerts_example_problems(text)), needle)
        import ru_monitor
        with mock.patch.object(ru_monitor, "TIMERS", {"omoba-backup-ru.timer": "x"}):
            self.assertIn("ru_monitor.py's host layout differs from ru_host.py's",
                          ru_host.alerts_example_problems(example))
        for text in ("", monitor["pg_alert"].replace("OnFailure=", "OnSuccess="),
                     monitor["pg_alert"] + "\n[Service]\nRestart=always\n"):
            self.assertEqual(ru_host.pg_alert_problems(text),
                             ["postgresql-alert-ru.conf: only [Unit] OnFailure=omoba-alert-ru@%n.service belongs in it"])
        with mock.patch.object(ru_monitor, "PG_ADDRESS", ("127.0.0.1", 5433)):
            self.assertIn("ru_monitor.py's host layout differs from ru_host.py's",
                          ru_host.alerts_example_problems(example))
        broken = dict(monitor, journald="[Journal]\n")
        payload = HostCase.payload(self, monitor_kit_z=ru_host.encode_backup_kit(broken))
        with self.assertRaises(ru_host.Refused) as refused:
            ru_host.Host(tempfile.gettempdir(), run=lambda *a, **k: None).payload_monitor_kit(payload)
        self.assertIn("Storage must be persistent", refused.exception.message)

    def test_the_payload_stays_far_below_the_argv_limit(self):
        # The whole `python3 - remote <mode> <payload>` must fit one argument (128 KiB on Linux).
        payload = HostCase.payload(self, kind="server", grants=GRANTS)
        self.assertLess(len(ru_host.encode_payload(payload)), 100_000)

    def test_the_arena_range_comes_from_the_lobby_unit(self):
        self.assertEqual(ru_host.arena_ports(KIT["units"]["lobby"]), (41000, 41015))
        rules = ru_host.firewall_rules(KIT["units"]["lobby"], {22})
        self.assertEqual([spec for _, spec, _ in rules], ["22/tcp", "443/tcp", "4000/udp", "41000:41015/udp"])
        wider = KIT["units"]["lobby"].replace("OMOBA_MATCH_CAPACITY=16", "OMOBA_MATCH_CAPACITY=6")
        self.assertEqual(ru_host.firewall_rules(wider, {2222})[-1][1], "41000:41005/udp")
        self.assertEqual(ru_host.firewall_rules(wider, {2222})[0][1], "2222/tcp")

    def test_the_per_source_limits_cover_the_lobby_and_the_arenas_and_nothing_else(self):
        self.assertEqual(ru_host.nftables_problems(KIT["nftables"], KIT["units"]["lobby"]), [])
        self.assertEqual(ru_host.limits_unit_problems(KIT["limits_unit"]), [])
        cases = {
            "OMOBA_ARENA_PORTS": KIT["nftables"].replace("41000-41015", "41000-41002"),
            "OMOBA_LOBBY_PORT": KIT["nftables"].replace("OMOBA_LOBBY_PORT = 4000", "OMOBA_LOBBY_PORT = 4001"),
            "flushes rules": KIT["nftables"].replace("delete table inet omoba_limits", "flush ruleset"),
            "only table inet omoba_limits": KIT["nftables"] + "\ntable inet filter {\n}\n",
            "udp dport $OMOBA_ARENA_PORTS": "\n".join(line for line in KIT["nftables"].splitlines()
                                                     if "@arena_v" not in line),
        }
        for needle, text in cases.items():
            problems = ru_host.nftables_problems(text, KIT["units"]["lobby"])
            self.assertTrue(any(needle in problem for problem in problems), (needle, problems))
        single = KIT["units"]["lobby"].replace("OMOBA_MATCH_CAPACITY=16", "OMOBA_MATCH_CAPACITY=1")
        self.assertEqual(ru_host.nftables_problems(KIT["nftables"].replace("41000-41015", "41000"), single), [])
        self.assertTrue(ru_host.limits_unit_problems(KIT["limits_unit"].replace("RemainAfterExit=yes", "")))

    def test_env_examples_are_complete_placeholders(self):
        for kind, text in KIT["examples"].items():
            self.assertEqual(ru_host.example_problems(kind, text), [], kind)
        lobby = ru_host.parse_env(KIT["examples"]["lobby"])[0]
        # The per-source limits sized for carrier-grade NAT (README "Admission limits") are
        # fixed values of the kit; every other setting is a placeholder bootstrap fills.
        self.assertEqual(set(lobby), {"OMOBA_DATABASE_URL", "OMOBA_MATCH_PUBLIC_HOST",
                                      "OMOBA_LIMIT_ENDPOINTS_PER_IP", "OMOBA_LIMIT_ARENAS_PER_IP",
                                      "OMOBA_LIMIT_PROBES_PER_IP", "OMOBA_LIMIT_PROBES_PER_NETWORK",
                                      "OMOBA_LIMIT_PROBES_GLOBAL", "OMOBA_LIMIT_PROBES_NEW_RESERVE",
                                      "OMOBA_LIMIT_NEW_PROFILES_PER_IP"})
        self.assertEqual(lobby["OMOBA_LIMIT_ENDPOINTS_PER_IP"], "256")
        self.assertEqual(lobby["OMOBA_LIMIT_ARENAS_PER_IP"], "8")
        self.assertLess(int(lobby["OMOBA_LIMIT_PROBES_NEW_RESERVE"]), int(lobby["OMOBA_LIMIT_PROBES_GLOBAL"]))
        # The env files must not override what the units set.
        for kind in ru_host.KINDS:
            unit_env = ru_host.parse_unit(KIT["units"][kind])[1]
            self.assertFalse(set(ru_host.parse_env(KIT["examples"][kind])[0]) & set(unit_env), kind)
        # The RU landing is the portal's own guest home (LR-22): no website URL to point elsewhere.
        self.assertNotIn("OMOBA_SITE_URL", ru_host.parse_env(KIT["examples"]["portal"])[0])
        with_site = KIT["examples"]["portal"] + "OMOBA_SITE_URL=https://omoba.io\n"
        self.assertTrue(any("OMOBA_SITE_URL must not be set" in problem
                            for problem in ru_host.example_problems("portal", with_site)))

    def test_kit_refuses_an_inconsistent_caddyfile(self):
        with tempfile.TemporaryDirectory() as directory:
            for path in (ROOT / "ops/vps/ru").iterdir():
                if path.is_file():
                    (Path(directory) / path.name).write_bytes(path.read_bytes())
            caddyfile = Path(directory) / "Caddyfile.ru"
            caddyfile.write_text(caddyfile.read_text().replace("127.0.0.1:3010", "127.0.0.1:3000"))
            with mock.patch.object(ru_host, "RU_DIR", Path(directory)), self.assertRaises(ru_host.Refused) as refused:
                ru_host.kit()
        self.assertIn("does not proxy to 127.0.0.1:3010", refused.exception.message)

    def test_the_names_are_the_ru_profile_of_markets_py(self):
        ru = markets.MARKETS["ru"]
        self.assertEqual(NAMES, {"lobby": ru.lobby.rpartition(":")[0], "account_api": urlsplit(ru.account_api).hostname,
                                 "portal": urlsplit(ru.portal).hostname, "zone": ru.zones[0]})
        self.assertEqual(ru.lobby.rpartition(":")[2], str(ru_host.LOBBY_PORT))
        # Written once: the tool itself holds none of them, so a rename edits markets.py only.
        source = Path(ru_host.__file__).read_text()
        for name in NAMES.values():
            self.assertNotIn(name, source)

    def test_a_renamed_profile_moves_every_check(self):
        # Any rename (the omoba.ru sweep, here a made-up zone that is never the real one)
        # changes what the kit, `names` and the DNS check expect, with no edit to the tool.
        moved = dataclasses.replace(markets.MARKETS["ru"], lobby="lobby.play.example:4000",
                                    account_api="https://account.play.example", portal="https://play.example",
                                    zones=("play.example",))
        with mock.patch.dict(markets.MARKETS, {"ru": moved}):
            names = ru_host.ru_names()
            self.assertEqual(names, {"lobby": "lobby.play.example", "account_api": "account.play.example",
                                     "portal": "play.example", "zone": "play.example"})
            # Caddyfile.ru and the env examples still serve the current names: the kit says so.
            with self.assertRaises(ru_host.Refused) as refused:
                ru_host.kit()
            for needle in ("Caddyfile.ru has no account.play.example site", "Caddyfile.ru has no play.example site",
                           "account-api.env.example: OMOBA_PORTAL_ORIGIN is", "portal.env.example: OMOBA_PORTAL_ORIGIN is"):
                self.assertIn(needle, refused.exception.message)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(ru_host.main(["names"]), 0)
            printed = json.loads(out.getvalue())
        self.assertEqual(printed["dns"]["A"], ["lobby.play.example", "account.play.example", "play.example"])
        self.assertEqual((printed["lobby"], printed["portal"]), ("lobby.play.example:4000", "https://play.example"))
        resolve = lambda name, family: {RU_IP} if family == socket.AF_INET else set()  # noqa: E731
        self.assertEqual(ru_host.dns_problems(resolve, RU_IP, names), ([], []))
        problems, _ = ru_host.dns_problems(lambda name, family: set(), RU_IP, names)
        self.assertEqual(problems, [f"{name} has no A record; point it at {RU_IP}"
                                    for name in ("lobby.play.example", "account.play.example", "play.example")])

    def test_a_profile_the_host_cannot_serve_is_refused(self):
        ru = markets.MARKETS["ru"]
        cases = {
            "must use port 4000": dataclasses.replace(ru, lobby=ru.lobby.rpartition(":")[0] + ":4100"),
            "must be the bare origin": dataclasses.replace(ru, portal=ru.portal + "/play"),
            "overlaps the production or dev names": dataclasses.replace(ru, zones=("omoba.io",)),
            "is outside the RU zone": dataclasses.replace(ru, account_api="https://account.example.ru"),
            "overlaps the cn market's": dataclasses.replace(ru, zones=markets.MARKETS["cn"].zones),
            "is not a lowercase DNS name": dataclasses.replace(ru, zones=()),
        }
        for needle, profile in cases.items():
            with mock.patch.dict(markets.MARKETS, {"ru": profile}), self.assertRaises(ru_host.Refused, msg=needle) as refused:
                ru_host.ru_names()
            self.assertIn(needle, refused.exception.message)


class ParsersTest(unittest.TestCase):
    UFW = """Status: active
Logging: on (low)
Default: deny (incoming), allow (outgoing), disabled (routed)
New profiles: skip

To                         Action      From
--                         ------      ----
22/tcp                     ALLOW IN    Anywhere                   # omoba-ru ssh (key-only)
443/tcp                    ALLOW IN    Anywhere                   # omoba-ru https (Caddy)
4000/udp                   ALLOW IN    Anywhere                   # omoba-ru lobby
41000:41015/udp            ALLOW IN    Anywhere                   # omoba-ru match workers
80/tcp                     ALLOW IN    Anywhere
22/tcp (v6)                ALLOW IN    Anywhere (v6)              # omoba-ru ssh (key-only)
80/tcp (v6)                ALLOW IN    Anywhere (v6)
"""

    def test_ufw_status_is_parsed_and_extra_ports_are_problems(self):
        status = ru_host.parse_ufw(self.UFW)
        self.assertTrue(status["active"])
        self.assertEqual(status["incoming"], "deny")
        self.assertEqual(status["rules"][3]["to"], "41000:41015/udp")
        self.assertEqual(status["rules"][3]["comment"], "omoba-ru match workers")
        self.assertTrue(status["rules"][5]["v6"])
        rules = ru_host.firewall_rules(KIT["units"]["lobby"], {22})
        problems = ru_host.firewall_problems(status, rules)
        self.assertEqual(problems, ["ufw opens 80/tcp, which the RU host does not use: ufw delete allow 80/tcp"])
        self.assertEqual(ru_host.firewall_problems(ru_host.parse_ufw("Status: inactive\n"), rules),
                         ["ufw is not active: the host accepts every inbound port"])
        allow_all = self.UFW.replace("deny (incoming)", "allow (incoming)").replace("4000/udp  ", "4001/udp  ")
        problems = ru_host.firewall_problems(ru_host.parse_ufw(allow_all), rules)
        self.assertIn("ufw default incoming policy is 'allow', not deny", problems)
        self.assertIn("ufw does not allow 4000/udp from anywhere", problems)

    def test_sshd_must_be_key_only(self):
        good = "port 22\npubkeyauthentication yes\npasswordauthentication no\nkbdinteractiveauthentication no\n" \
               "permitemptypasswords no\npermitrootlogin without-password\nauthenticationmethods publickey\n"
        self.assertEqual(ru_host.sshd_problems(good), [])
        self.assertEqual(ru_host.ssh_ports(good + "port 2222\n"), {22, 2222})
        problems = ru_host.sshd_problems(good.replace("passwordauthentication no", "passwordauthentication yes"))
        self.assertEqual(problems, ["sshd passwordauthentication is 'yes', must be no"])
        self.assertTrue(ru_host.SSHD_TEXT.splitlines()[0].startswith("#"))
        self.assertTrue(ru_host.SSHD_DROPIN.endswith("/00-omoba-ru.conf"), "sorts before 50-cloud-init.conf")

    def test_env_files_are_checked_against_their_examples(self):
        example = KIT["examples"]["account-api"]
        values = ru_host.parse_env(example)[0]
        good = ru_host.fill_env(example, ru_host.placeholder_fill(values, RU_IP, VK_ID))
        self.assertEqual(ru_host.env_problems("account-api", good, example, RU_IP), ([], []))
        self.assertIn("# openssl rand -hex 32", good, "comments are kept")
        wrong = good.replace(f"OMOBA_PORTAL_ORIGIN={RU_PORTAL}", "OMOBA_PORTAL_ORIGIN=https://evil.example")
        self.assertIn(f"OMOBA_PORTAL_ORIGIN must be '{RU_PORTAL}' as in account-api.env.example",
                      ru_host.env_problems("account-api", wrong, example)[0])
        no_vk = ru_host.fill_env(example, ru_host.placeholder_fill(values, RU_IP, None))
        self.assertEqual(ru_host.env_problems("account-api", no_vk, example)[0],
                         ["OMOBA_VKID_CLIENT_ID is still a placeholder (needs the owner's VK ID app, LR-19)"])
        bad_secret = re.sub(r"OMOBA_SOCIAL_SECRET=\w+", "OMOBA_SOCIAL_SECRET=short", good)
        self.assertIn("OMOBA_SOCIAL_SECRET must be 64 lowercase hex characters (openssl rand -hex 32)",
                      ru_host.env_problems("account-api", bad_secret, example)[0])
        remote_db = re.sub(r"@127\.0\.0\.1:", "@db.example.com:", good)
        self.assertTrue(any("not loopback" in p for p in ru_host.env_problems("account-api", remote_db, example)[0]))
        portal = ru_host.fill_env(KIT["examples"]["portal"], {"OMOBA_VKID_CLIENT_ID": VK_ID}) + "HOSTNAME=0.0.0.0\n"
        problems, warnings = ru_host.env_problems("portal", portal, KIT["examples"]["portal"], RU_IP, KIT["units"]["portal"])
        self.assertEqual(problems, ["HOSTNAME is set by omoba-portal-ru.service; an EnvironmentFile would override it"])
        self.assertEqual(warnings, ["HOSTNAME is not in portal.env.example"])
        lobby = ru_host.fill_env(KIT["examples"]["lobby"], ru_host.placeholder_fill(
            ru_host.parse_env(KIT["examples"]["lobby"])[0], "95.163.10.21", None))
        self.assertIn("OMOBA_MATCH_PUBLIC_HOST is 95.163.10.21, not RU_IP 95.163.10.20",
                      ru_host.env_problems("lobby", lobby, KIT["examples"]["lobby"], RU_IP)[0])
        # The documented admission knobs (README "Admission limits") are no surprise; others are.
        tuned = lobby + "OMOBA_LIMIT_ENDPOINTS_PER_IP=16\nOMOBA_PROFILE_RETENTION_DAYS=0\nOMOBA_LIMITS=1\n"
        self.assertEqual(ru_host.env_problems("lobby", tuned, KIT["examples"]["lobby"])[1],
                         ["OMOBA_LIMITS is not in lobby.env.example"])

    def test_the_yookassa_shop_is_optional_all_or_none_and_never_a_stand_in(self):
        example = KIT["examples"]["account-api"]
        # The example documents the shop commented out: bootstrap fills nothing for it.
        self.assertIn("# OMOBA_YOOKASSA_SHOP_ID=CHANGE_ME", example)
        self.assertFalse(set(ru_host.YOOKASSA_KEYS) & set(ru_host.parse_env(example)[0]))
        good = ru_host.fill_env(example, ru_host.placeholder_fill(ru_host.parse_env(example)[0], RU_IP, VK_ID))
        shop = good + ("OMOBA_YOOKASSA_SHOP_ID=123456\nOMOBA_YOOKASSA_SECRET_KEY=test_abcdefgh12345\n"
                       "OMOBA_YOOKASSA_VAT_CODE=1\nOMOBA_YOOKASSA_NEW_CHARGES=1\n")
        self.assertEqual(ru_host.env_problems("account-api", shop, example, RU_IP), ([], []))
        self.assertEqual(ru_host.env_problems("account-api", shop.replace("NEW_CHARGES=1", "NEW_CHARGES=0"),
                                              example, RU_IP), ([], []))
        cases = {
            "OMOBA_YOOKASSA_VAT_CODE=1\n": ("", "needs OMOBA_YOOKASSA_VAT_CODE too"),
            "VAT_CODE=1\n": ("VAT_CODE=13\n", "vat_code 1-12"),
            "SHOP_ID=123456": ("SHOP_ID=shop-1", "numeric shop id"),
            "SECRET_KEY=test_abcdefgh12345": ("SECRET_KEY=CHANGE_ME", "still a placeholder"),
            "NEW_CHARGES=1": ("NEW_CHARGES=yes", "must be 1 (open) or 0 (paused)"),
        }
        for old, (new, needle) in cases.items():
            problems = ru_host.env_problems("account-api", shop.replace(old, new), example, RU_IP)[0]
            self.assertTrue(any(needle in problem for problem in problems), (old, problems))
        stand_in = shop + "OMOBA_YOOKASSA_TEST_API_ORIGIN=http://127.0.0.1:18080\n"
        problems, warnings = ru_host.env_problems("account-api", stand_in, example, RU_IP)
        self.assertEqual(problems, ["OMOBA_YOOKASSA_TEST_API_ORIGIN is a test stand-in; a host never sets it"])
        self.assertEqual(warnings, ["OMOBA_YOOKASSA_TEST_API_ORIGIN is not in account-api.env.example"])
        # The switch alone is no shop.
        problems = ru_host.env_problems("account-api", good + "OMOBA_YOOKASSA_NEW_CHARGES=1\n", example, RU_IP)[0]
        self.assertTrue(any("all three or none" in problem for problem in problems), problems)

    def test_regional_sign_in_env_supports_a_staged_ru_upgrade(self):
        example = KIT["examples"]["account-api"]
        good = ru_host.fill_env(example, ru_host.placeholder_fill(ru_host.parse_env(example)[0], RU_IP, VK_ID))
        self.assertEqual(ru_host.env_problems("account-api", good, example, RU_IP), ([], []))
        regional = good + ("OMOBA_AUTH_GEOIP_DB=/opt/omoba-ru/GeoIP2-Country.mmdb\n"
                           "OMOBA_SMTP_HOST=smtp.example.test\nOMOBA_SMTP_USER=mailer\n"
                           "OMOBA_SMTP_PASSWORD=private-fixture\nOMOBA_SMTP_FROM=sender@example.test\n"
                           "OMOBA_SMTP_PORT=587\n")
        self.assertEqual(ru_host.env_problems("account-api", regional, example, RU_IP), ([], []))
        broken = regional.replace("OMOBA_SMTP_PASSWORD=private-fixture\n", "").replace("PORT=587", "PORT=70000")
        problems, warnings = ru_host.env_problems("account-api", broken, example, RU_IP)
        self.assertEqual(warnings, [])
        self.assertEqual(problems, ["Email sign-in needs OMOBA_SMTP_PASSWORD too (all four or none)",
                                    "OMOBA_SMTP_PORT must be a TCP port from 1 to 65535"])

    def test_postgres_must_be_16_with_icu_on_loopback(self):
        good = {"version": 160004, "icu": True, "listen": "localhost", "port": 5432, "database_owner": None}
        self.assertEqual(ru_host.postgres_problems(good), [])
        self.assertEqual(ru_host.postgres_problems({**good, "listen": "127.0.0.1,::1"}), [])
        problems = ru_host.postgres_problems({**good, "version": 140011, "icu": False, "listen": "*",
                                              "database_owner": "postgres"})
        self.assertEqual(len(problems), 4, problems)
        self.assertIn("older than 16", problems[0])
        self.assertIn('"und-x-icu"', problems[1])
        self.assertIn("loopback only", problems[2])

    def test_postgres_max_connections_must_cover_the_arena_capacity(self):
        # One connection per match worker (16 arenas) + 32 for the lobby's and the Account
        # API's pools, backups and the superuser reserve (README "Arena capacity").
        self.assertEqual(ru_host.connections_needed(KIT["units"]["lobby"]), 48)
        good = {"version": 160004, "icu": True, "listen": "localhost", "port": 5432, "database_owner": None,
                "max_connections": 100}
        self.assertEqual(ru_host.postgres_problems(good, 48), [])
        self.assertEqual(ru_host.postgres_problems(good), [], "not checked without a lobby unit")
        self.assertEqual(ru_host.postgres_problems({**good, "max_connections": None}, 48), [])
        problems = ru_host.postgres_problems({**good, "max_connections": 40}, 48)
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("max_connections is 40", problems[0])
        self.assertIn("at least 48", problems[0])
        wider = KIT["units"]["lobby"].replace("OMOBA_MATCH_CAPACITY=16", "OMOBA_MATCH_CAPACITY=64")
        self.assertEqual(ru_host.connections_needed(wider), 96)
        self.assertTrue(ru_host.postgres_problems(good, ru_host.connections_needed(wider)) == [])
        self.assertTrue(ru_host.postgres_problems({**good, "max_connections": 90}, ru_host.connections_needed(wider)))

    def test_dns_must_point_at_the_ru_host_without_aaaa_for_the_lobby(self):
        dns = {NAMES[key]: {socket.AF_INET: {RU_IP}, socket.AF_INET6: set()} for key in ru_host.HOST_KEYS}
        resolve = lambda name, family: dns[name][family]  # noqa: E731
        self.assertEqual(ru_host.dns_problems(resolve, RU_IP, NAMES), ([], []))
        dns[NAMES["lobby"]][socket.AF_INET6] = {"2a00::1"}
        dns[NAMES["portal"]][socket.AF_INET] = {"1.2.3.4"}
        problems, _ = ru_host.dns_problems(resolve, RU_IP, NAMES)
        self.assertEqual(len(problems), 2, problems)

    def test_names_of_other_contours_are_foreign(self):
        own = (NAMES["zone"],)
        for name in ("vds-eternal", "vds-dev", PROD_IP, "omoba.io", "app.omoba.io", "lobby.dev.omoba.io",
                     "registry.ekza.io", "root@vds-eternal", "APP.OMOBA.IO."):
            self.assertTrue(ru_host.is_foreign_name(name, own), name)
        for name in ("vds-ru", NAMES["lobby"], NAMES["account_api"], NAMES["portal"], RU_IP, "postgresql.service"):
            self.assertFalse(ru_host.is_foreign_name(name, own), name)

    def test_the_host_half_checks_the_names_it_is_given(self):
        self.assertEqual(ru_host.names_problems(NAMES), [])
        self.assertEqual(ru_host.names_problems(None), ["the payload lacks the RU names (scripts/markets.py)"])
        for zone in ("omoba.io", "dev.omoba.io", "x.dev.omoba.io", "app.omoba.io", "ekza.io", "dev.ekza.io",
                     "ru.omoba.io"):
            names = {key: f"{key.replace('_', '-')}.{zone}" for key in ru_host.HOST_KEYS}
            problems = ru_host.names_problems({**names, "zone": zone})
            self.assertTrue(problems and problems[0].startswith(f"the RU zone {zone} overlaps the production or dev"),
                            (zone, problems))
        self.assertIn("the RU portal name app.omoba.io is outside the RU zone " + NAMES["zone"],
                      ru_host.names_problems({**NAMES, "portal": "app.omoba.io"}))
        self.assertTrue(ru_host.names_problems({**NAMES, "portal": NAMES["account_api"]}))
        self.assertIn("the RU lobby name (not shown) is not a lowercase DNS name",
                      ru_host.names_problems({**NAMES, "lobby": "lobby x; rm -rf /"}))
        self.assertFalse(ru_host.touches_foreign("/opt/omoba-ru/current"))
        self.assertTrue(ru_host.touches_foreign("/opt/omoba/current"))
        self.assertTrue(ru_host.touches_foreign("/opt/omoba-ru/../omoba-dev/x"))

    def test_the_ru_address_must_be_public_and_not_another_vps(self):
        self.assertEqual(ru_host.validate_ru_ip(f" {RU_IP} "), RU_IP)
        for value in (PROD_IP, "127.0.0.1", "10.1.2.3", "192.168.1.5", "100.64.0.1", "0.0.0.0", NAMES["lobby"]):
            with self.assertRaises(ru_host.Refused, msg=value):
                ru_host.validate_ru_ip(value)
        with self.assertRaises(ru_host.Refused):
            ru_host.validate_ru_ip(DEV_IP, dev_ip=DEV_IP)


class BootstrapTest(HostCase):
    def test_preflight_on_a_fresh_host_changes_nothing_and_lists_the_work(self):
        before = tree(self.root)
        report = self.fresh().bootstrap_preflight(self.payload(kind="bootstrap", vkid=None))
        self.assertEqual(tree(self.root), before)
        self.assertTrue(report["ok"], report)
        self.assertIn("apt-get install postgresql caddy ufw", report["would"][0])
        self.assertTrue(any("omoba-portal-ru" in step for step in report["would"]))
        self.assertIn(f"install {ru_host.PG_ALERT_DROPIN} (the alert for a failed PostgreSQL cluster)", report["would"])
        self.assertTrue(any("placeholder" in warning for warning in report["warnings"]))
        self.assertTrue(any("Node.js" in warning for warning in report["warnings"]))
        changes = [call for call in self.fake.calls
                   if call[0] in ("apt-get", "useradd", "install", "chmod", "chown")
                   or (call[0] == "ufw" and call[1] != "status")
                   or (call[0] == "systemctl" and call[1] not in ("show", "is-active", "is-enabled"))]
        self.assertEqual(changes, [])

    def test_the_host_half_uses_the_names_of_the_payload(self):
        # It has no checkout: the names come only from the Mac half (scripts/markets.py).
        for names in (None, {**NAMES, "zone": "omoba.io"}):
            for check in (self.fresh().status, self.fresh().bootstrap_preflight):
                with self.assertRaises(ru_host.Refused, msg=(names, check)):
                    check(self.payload(kind="bootstrap", names=names))
        self.fake.dns.clear()
        report = self.fresh().bootstrap_preflight(self.payload(kind="bootstrap", vkid=VK_ID))
        self.assertIn(f"DNS: {NAMES['portal']} has no A record; point it at {RU_IP}", report["warnings"])
        self.assertEqual(self.fresh().status(self.payload())["facts"]["names"],
                         {key: NAMES[key] for key in ru_host.HOST_KEYS})

    def test_standard_os_release_symlink(self):
        os.unlink(self.fake.p("/etc/os-release"))
        self.fake.write("/usr/lib/os-release", 'ID=ubuntu\nVERSION_ID="26.04"\n')
        os.symlink("../usr/lib/os-release", self.fake.p("/etc/os-release"))
        self.assertEqual(self.fresh().os_release(), {"ID": "ubuntu", "VERSION_ID": "26.04"})
        self.assertEqual(self.fresh().platform_problems(), [])

    def test_arbitrary_os_release_symlink_is_refused(self):
        os.unlink(self.fake.p("/etc/os-release"))
        self.fake.write("/tmp/os-release", 'ID=ubuntu\nVERSION_ID="26.04"\n')
        os.symlink("../tmp/os-release", self.fake.p("/etc/os-release"))
        self.assertEqual(self.fresh().os_release(), {})
        self.assertTrue(any("Ubuntu 24.04 or newer" in problem
                            for problem in self.fresh().platform_problems()))

    def test_bootstrap_refuses_other_contours_and_platforms(self):
        cases = {
            "/opt/omoba": lambda: os.makedirs(self.fake.p("/opt/omoba")),
            "/opt/omoba-dev": lambda: os.makedirs(self.fake.p("/opt/omoba-dev")),
            "user omoba-dev": lambda: self.fake.users.update({"omoba-dev": {"uid": 900, "home": "/x", "shell": "/bin/sh"}}),
            "systemd unit omoba-lobby": lambda: self.fake.unit("omoba-lobby"),
            f"address {PROD_IP}": lambda: self.fake.ipv4.add(PROD_IP),
            "Ubuntu 24.04 or newer": lambda: self.fake.write("/etc/os-release", 'ID=ubuntu\nVERSION_ID="22.04"\n'),
            "found debian": lambda: self.fake.write("/etc/os-release", 'ID=debian\nVERSION_ID="12"\n'),
            "x86-64": lambda: setattr(self.fake, "arch", "aarch64"),
            "not on a local interface": lambda: self.fake.ipv4.discard(RU_IP),
            "names market ru at 95.163.10.99": lambda: self.fake.write(
                ru_host.MARKER, json.dumps({"market": "ru", "ip": "95.163.10.99"})),
        }
        for needle, plant in cases.items():
            with self.subTest(needle):
                self.tearDown()
                self.setUp()
                plant()
                self.planted = [path for path in ru_host.FOREIGN_PATHS if os.path.lexists(self.fake.p(path))]
                before = tree(self.root)
                with self.assertRaises(ru_host.Refused) as refused:
                    self.bootstrap()
                self.assertIn(needle, refused.exception.message)
                self.assertEqual(tree(self.root), before, "nothing was written")
                self.assertFalse([call for call in self.fake.calls if call[0] in ("apt-get", "useradd")])
        self.tearDown()
        self.setUp()
        self.fake.ipv4.discard(RU_IP)
        self.assertEqual(self.bootstrap(behind_nat=True)["status"], "BOOTSTRAPPED")

    def test_a_fresh_host_is_set_up_completely(self):
        result = self.bootstrap()
        self.assertEqual(result["status"], "BOOTSTRAPPED")
        fake = self.fake
        self.assertTrue({"postgresql", "caddy", "ufw"} <= fake.packages)
        self.assertEqual(json.loads(Path(fake.p(ru_host.MARKER)).read_text())["ip"], RU_IP)
        self.assertEqual(set(fake.users), {"omoba-ru", "omoba-portal-ru", "caddy"}, "caddy is the package's")
        self.assertEqual(fake.users["omoba-portal-ru"]["shell"], "/usr/sbin/nologin")
        for path, _, mode in ru_host.DIRS:
            self.assertEqual(oct(os.stat(fake.p(path)).st_mode & 0o777), oct(int(mode, 8)), path)
        # Env files: root-only, secrets generated here, the address and the VK ID app filled in.
        for kind, path in ru_host.ENV_PATHS.items():
            self.assertEqual(os.stat(fake.p(path)).st_mode & 0o777, 0o600, path)
            problems, _ = ru_host.env_problems(kind, Path(fake.p(path)).read_text(), KIT["examples"][kind], RU_IP,
                                               KIT["units"][kind])
            self.assertEqual(problems, [], kind)
        api = self.env("account-api")
        self.assertRegex(api["OMOBA_SOCIAL_SECRET"], HEX64)
        self.assertNotEqual(api["OMOBA_SOCIAL_SECRET"], api["OMOBA_PORTAL_SECRET"])
        self.assertEqual(self.env("portal")["OMOBA_VKID_CLIENT_ID"], VK_ID)
        self.assertEqual(self.env("lobby")["OMOBA_MATCH_PUBLIC_HOST"], RU_IP)
        # Database: roles log in with exactly the env files' passwords; the owner does not.
        self.assertEqual(fake.database_owner, "omoba_owner")
        self.assertEqual(fake.roles, {"omoba_owner": False, "omoba_game": True, "omoba_portal": True})
        self.assertEqual(fake.passwords["omoba_game"], urlsplit(self.env("lobby")["OMOBA_DATABASE_URL"]).password)
        self.assertEqual(fake.passwords["omoba_portal"], urlsplit(api["OMOBA_DATABASE_URL"]).password)
        # Caddy, SSH, firewall, units.
        self.assertEqual(Path(fake.p("/etc/caddy/Caddyfile")).read_text(), KIT["caddyfile"])
        self.assertIn("file_server", Path(fake.p("/etc/caddy/Caddyfile.orig")).read_text())
        # Downloads (LR-23): the served folder, and Caddy's log created before `caddy validate`.
        self.assertTrue(os.path.isdir(fake.p(ru_host.DOWNLOADS)))
        self.assertEqual(os.stat(fake.p(ru_host.DOWNLOAD_LOG)).st_mode & 0o777, 0o640)
        self.assertIn(["chown", "caddy:caddy", fake.p(ru_host.DOWNLOAD_LOG)], fake.calls)
        validate = next(i for i, call in enumerate(fake.calls) if call[:2] == ["caddy", "validate"])
        self.assertLess(fake.calls.index(["chown", "caddy:caddy", fake.p(ru_host.DOWNLOAD_LOG)]), validate)
        self.assertEqual(Path(fake.p(ru_host.SSHD_DROPIN)).read_text(), ru_host.SSHD_TEXT)
        self.assertTrue(fake.ufw["active"])
        self.assertEqual(fake.ufw["incoming"], "deny")
        self.assertEqual([rule[1] for rule in fake.ufw["rules"]], ["22/tcp", "443/tcp", "4000/udp", "41000:41015/udp"])
        for kind in ru_host.KINDS:
            self.assertEqual(Path(fake.p(ru_host.unit_path(kind))).read_text(), KIT["units"][kind])
        self.assertIn(["systemctl", "daemon-reload"], fake.calls)
        self.assertEqual(fake.enabled, {"postgresql", "caddy", "omoba-limits-ru", *TIMERS},
                         "no RU game unit is enabled before its release exists; the backup timers and "
                         "the per-source limits are")
        # Backups (LR-03): the tool, its units and timers, backup.env with placeholders only.
        backup = ru_host.decode_backup_kit(KIT["backup_kit_z"])
        script = fake.p(ru_host.BACKUP_SCRIPT)
        self.assertEqual(Path(script).read_text(), (ROOT / "ops/vps/ru/ru_backup.py").read_text())
        self.assertEqual(os.stat(script).st_mode & 0o777, 0o755)
        for name in ru_host.BACKUP_UNITS:
            self.assertEqual(Path(fake.p(f"/etc/systemd/system/{name}")).read_text(), backup["units"][name], name)
        self.assertTrue(all(fake.unit(timer)["active"] for timer in TIMERS))
        env = fake.p(ru_host.BACKUP_ENV)
        self.assertEqual(os.stat(env).st_mode & 0o777, 0o600)
        self.assertEqual(Path(env).read_text(), (ROOT / "ops/vps/ru/backup.env.example").read_text())
        self.assertIn("gnupg", fake.packages)
        # Monitoring (LR-17): the tool, the alert template and the host check, alerts.env with
        # placeholders only, the journal limits (journald restarted to read them).
        monitor = ru_host.decode_monitor_kit(KIT["monitor_kit_z"])
        script = fake.p(ru_host.MONITOR_SCRIPT)
        self.assertEqual(Path(script).read_text(), (ROOT / "ops/vps/ru/ru_monitor.py").read_text())
        self.assertEqual(os.stat(script).st_mode & 0o777, 0o755)
        for name in ru_host.MONITOR_UNITS:
            self.assertEqual(Path(fake.p(f"/etc/systemd/system/{name}")).read_text(), monitor["units"][name], name)
        alerts = fake.p(ru_host.ALERTS_ENV)
        self.assertEqual(os.stat(alerts).st_mode & 0o777, 0o600)
        self.assertEqual(Path(alerts).read_text(), (ROOT / "ops/vps/ru/alerts.env.example").read_text())
        self.assertEqual(Path(fake.p(ru_host.JOURNALD_DROPIN)).read_text(),
                         (ROOT / "ops/vps/ru/journald-omoba-ru.conf").read_text())
        self.assertEqual(Path(fake.p(ru_host.PG_ALERT_DROPIN)).read_text(),
                         (ROOT / "ops/vps/ru/postgresql-alert-ru.conf").read_text())
        self.assertIn(f"install {ru_host.PG_ALERT_DROPIN}", result["done"])
        self.assertIn(["systemctl", "restart", "systemd-journald"], fake.calls)
        self.assertTrue(fake.unit(ru_host.MONITOR_TIMER)["active"])
        # The alert template is in place before any unit that names it.
        done = result["done"]
        self.assertLess(done.index(f"install /etc/systemd/system/{ru_host.ALERT_UNIT}"),
                        done.index(f"install {ru_host.unit_path('lobby')}"))
        self.assertLess(done.index(f"install /etc/systemd/system/{ru_host.ALERT_UNIT}"),
                        done.index(f"install /etc/systemd/system/{ru_host.LIMITS_UNIT_FILE}"))
        # Per-source UDP limits (LR-16): the checked file, its unit, loaded.
        self.assertEqual(Path(fake.p(ru_host.NFT_RULES)).read_text(), KIT["nftables"])
        self.assertEqual(Path(fake.p("/etc/systemd/system/omoba-limits-ru.service")).read_text(), KIT["limits_unit"])
        self.assertTrue(fake.nft_loaded)
        self.assertIn("nftables", fake.packages)
        # What is left is shipping, the portal runtime and nothing about the host itself.
        remaining = "\n".join(result["remaining"])
        self.assertIn("no lobby/Account API release yet (ship)", remaining)
        self.assertIn("backups: OMOBA_BACKUP_TARGET is not set", remaining)
        self.assertIn("Node.js >= 20.9 is missing", remaining)
        self.assertNotIn("ufw", remaining)
        self.assertNotIn("sshd", remaining)
        self.assertNotIn("PostgreSQL", remaining)
        # No secret ever reached argv or the result.
        secrets = [api["OMOBA_SOCIAL_SECRET"], api["OMOBA_PORTAL_SECRET"], fake.passwords["omoba_game"]]
        blob = json.dumps(result) + json.dumps(fake.calls)
        for secret in secrets:
            self.assertNotIn(secret, blob)

    def test_bootstrap_adds_settings_the_example_gained(self):
        # A host whose lobby.env predates the per-source limits gets them appended, with the
        # kit's values; nothing already set changes (README "Admission limits").
        self.bootstrap()
        path = Path(self.fake.p(ru_host.ENV_PATHS["lobby"]))
        before = ru_host.parse_env(path.read_text())[0]
        old = "\n".join(line for line in path.read_text().splitlines() if "OMOBA_LIMIT_" not in line) + "\n"
        path.write_text(old)
        problems = ru_host.env_problems("lobby", old, KIT["examples"]["lobby"], RU_IP)[0]
        self.assertIn("OMOBA_LIMIT_ENDPOINTS_PER_IP is missing", problems)
        result = self.bootstrap()
        self.assertEqual(result["done"], ["add /opt/omoba-ru/lobby.env (OMOBA_LIMIT_ARENAS_PER_IP, "
                                          "OMOBA_LIMIT_ENDPOINTS_PER_IP, OMOBA_LIMIT_NEW_PROFILES_PER_IP, "
                                          "OMOBA_LIMIT_PROBES_GLOBAL, OMOBA_LIMIT_PROBES_NEW_RESERVE, "
                                          "OMOBA_LIMIT_PROBES_PER_IP, OMOBA_LIMIT_PROBES_PER_NETWORK)"])
        after = ru_host.parse_env(path.read_text())[0]
        self.assertEqual(after, before)
        self.assertIn("# Added by ru_host.py bootstrap", path.read_text())
        self.assertEqual(ru_host.env_problems("lobby", path.read_text(), KIT["examples"]["lobby"], RU_IP), ([], []))
        self.assertEqual(self.bootstrap()["done"], [])

    def test_bootstrap_is_idempotent_and_never_replaces_a_secret(self):
        self.fresh().bootstrap(self.payload(kind="bootstrap", vkid=None))
        api = self.env("account-api")
        self.assertIn("CHANGE_ME", api["OMOBA_VKID_CLIENT_ID"])
        second = self.bootstrap()   # now with the VK ID app id
        self.assertEqual(second["done"], ["fill /opt/omoba-ru/account-api.env (OMOBA_VKID_CLIENT_ID)",
                                          "fill /opt/omoba-ru/portal.env (OMOBA_VKID_CLIENT_ID)"])
        after = self.env("account-api")
        self.assertEqual(after["OMOBA_VKID_CLIENT_ID"], VK_ID)
        for key in ("OMOBA_SOCIAL_SECRET", "OMOBA_PORTAL_SECRET", "OMOBA_DATABASE_URL"):
            self.assertEqual(after[key], api[key], key)
        third = self.bootstrap()
        self.assertEqual(third["done"], [])
        # The owner's backup settings are never replaced; a changed kit file is reinstalled.
        Path(self.fake.p(ru_host.BACKUP_ENV)).write_text("OMOBA_BACKUP_TARGET=sftp://b@store.example/omoba\n")
        Path(self.fake.p("/etc/systemd/system/omoba-backup-ru.timer")).write_text("[Timer]\n")
        fourth = self.bootstrap()
        self.assertEqual(fourth["done"], ["install /etc/systemd/system/omoba-backup-ru.timer"])
        self.assertIn("sftp://b@store.example", Path(self.fake.p(ru_host.BACKUP_ENV)).read_text())

    def test_postgres_without_icu_or_on_a_public_address_stops_before_secrets(self):
        self.fake.pg.update(icu=False, listen="*")
        with self.assertRaises(ru_host.Refused) as refused:
            self.bootstrap()
        self.assertIn("und-x-icu", refused.exception.message)
        self.assertIn("loopback only", refused.exception.message)
        self.assertFalse(os.path.exists(self.fake.p(ru_host.ENV_PATHS["account-api"])))

    def test_key_only_ssh_needs_an_authorized_key_and_a_valid_config(self):
        os.unlink(self.fake.p("/root/.ssh/authorized_keys"))
        report = self.fresh().bootstrap_preflight(self.payload(kind="bootstrap"))
        self.assertFalse(report["ok"])
        with self.assertRaises(ru_host.Refused) as refused:
            self.bootstrap()
        self.assertIn("lock everyone out", refused.exception.message)
        self.assertFalse(os.path.exists(self.fake.p(ru_host.SSHD_DROPIN)))
        self.fake.write("/root/.ssh/authorized_keys", "ssh-ed25519 AAAA owner@mac\n")
        self.fake.fail_sshd_test = True
        with self.assertRaises(SystemExit) as failed:
            self.bootstrap()
        self.assertIn("sshd -t refused", str(failed.exception))
        self.assertFalse(os.path.exists(self.fake.p(ru_host.SSHD_DROPIN)), "the bad drop-in was removed")

    def test_caddy_validate_failure_keeps_the_old_caddyfile(self):
        self.fake.fail_caddy_validate = True
        with self.assertRaises(SystemExit):
            self.bootstrap()
        self.assertIn("file_server", Path(self.fake.p("/etc/caddy/Caddyfile")).read_text())
        self.assertFalse(os.path.exists(self.fake.p("/etc/caddy/Caddyfile.omoba-next")))

    def test_firewall_drops_its_own_stale_arena_rule(self):
        self.bootstrap()
        wider = KIT["units"]["lobby"].replace("OMOBA_MATCH_CAPACITY=16", "OMOBA_MATCH_CAPACITY=4")
        payload = self.payload(kind="bootstrap", vkid=VK_ID)
        payload["units"]["lobby"] = wider
        # The per-source limits must cover the same range: the kit edits both files.
        with self.assertRaises(ru_host.Refused) as refused:
            self.fresh().bootstrap(payload)
        self.assertIn("OMOBA_ARENA_PORTS is '41000-41015', not the lobby unit's 41000-41003",
                      refused.exception.message)
        payload["nftables"] = KIT["nftables"].replace("41000-41015", "41000-41003")
        result = self.fresh().bootstrap(payload)
        self.assertEqual([rule[1] for rule in self.fake.ufw["rules"]],
                         ["22/tcp", "443/tcp", "4000/udp", "41000:41003/udp"])
        self.assertIn(["ufw", "--force", "delete", "allow", "41000:41015/udp"], self.fake.calls)
        self.assertIn("systemctl restart omoba-limits-ru", result["done"])
        self.assertIn("41000-41003", Path(self.fake.p(ru_host.NFT_RULES)).read_text())

    def test_per_source_limits_are_checked_before_they_replace_the_old_file(self):
        self.bootstrap()
        self.fake.fail_nft_check = True
        payload = self.payload(kind="bootstrap", vkid=VK_ID)
        payload["nftables"] = KIT["nftables"].replace("burst 8000 packets", "burst 9000 packets")
        with self.assertRaises(SystemExit) as refused:
            self.fresh().bootstrap(payload)
        self.assertIn("nft -c refused", str(refused.exception))
        self.assertEqual(Path(self.fake.p(ru_host.NFT_RULES)).read_text(), KIT["nftables"])
        self.assertFalse(os.path.exists(self.fake.p(ru_host.NFT_RULES + ".next")))
        self.assertTrue(self.fake.nft_loaded, "the loaded limits stay")

    @unittest.skipUnless(HAS_DATA_FILTER, "needs Python with the tarfile data filter (3.12+)")
    def test_node_from_an_official_tarball(self):
        node = self.install_node()
        result = self.bootstrap(node=node)
        self.assertIn("install Node.js 22.11.0 into /opt/omoba-ru/node/v22.11.0", result["done"])
        self.assertEqual(os.readlink(self.fake.p(ru_host.NODE_CURRENT)), "v22.11.0")
        self.assertEqual(os.readlink(self.fake.p("/opt/omoba-ru/node/v22.11.0/bin/npm")),
                         "../lib/node_modules/npm/bin/npm-cli.js")
        self.assertEqual(result["facts"]["node"], "22.11.0")
        self.assertFalse(os.listdir(self.fake.p(ru_host.INCOMING)), "the upload was consumed")
        self.assertEqual(self.fresh().stage(self.payload(kind="node", node=node))["upload_to"], [], "already installed")

    def test_a_tampered_node_tarball_is_refused(self):
        node = self.install_node()
        with self.assertRaises(ru_host.Refused) as refused:
            self.bootstrap(node={**node, "sha256": "0" * 64})
        self.assertIn("does not match --node-sha256", refused.exception.message)
        self.assertFalse(os.path.exists(self.fake.p(f"{ru_host.INCOMING}/{node['file']}.part")))

    def test_ubuntus_nodejs_is_used_only_when_new_enough(self):
        self.bootstrap()
        self.assertNotIn("nodejs", self.fake.packages, "Ubuntu 24.04's 18.x is too old for Next.js 16")
        self.fake.node_candidate = "22.14.0+dfsg-1ubuntu1"
        result = self.bootstrap()
        self.assertIn("nodejs", self.fake.packages)
        self.assertEqual(os.readlink(self.fake.p(ru_host.NODE_CURRENT)), "system")
        self.assertEqual(os.readlink(self.fake.p("/opt/omoba-ru/node/system/bin/node")), "/usr/bin/node")
        self.assertIn("apt-get install nodejs", result["done"])


class ShipTest(HostCase):
    def setUp(self):
        super().setUp()
        self.bootstrap()
        self.fake.backups_configured = True   # the owner filled backup.env and the keys (LR-03)

    def test_first_ship_migrates_switches_and_enables(self):
        result, payload = self.ship()
        self.assertEqual(result["status"], "DEPLOYED")
        fake = self.fake
        self.assertEqual(os.readlink(fake.p(ru_host.CURRENT)), f"releases/{payload['release']}")
        self.assertEqual(len(fake.migrations), 1)
        self.assertEqual(fake.grants, 1)
        self.assertFalse(fake.roles["omoba_owner"], "the owner login is disabled again")
        self.assertEqual(fake.dumps, [], "nothing to back up before the first migration")
        self.assertTrue({"omoba-lobby-ru", "omoba-account-api-ru"} <= fake.enabled)
        self.assertTrue(fake.unit("omoba-lobby-ru")["active"] and fake.unit("omoba-account-api-ru")["active"])
        build = json.loads(Path(fake.p(f"/opt/omoba-ru/releases/{payload['release']}/BUILD.json")).read_text())
        self.assertEqual(build["market"], "ru")
        history = Path(fake.p(ru_host.HISTORY)).read_text().splitlines()
        self.assertEqual(json.loads(history[-1])["release"], payload["release"])
        self.assertEqual(self.fresh().activate_server(payload)["status"], "UNCHANGED")

    def test_an_update_backs_the_database_up_first(self):
        self.ship()
        newer = self.server_payload(version="0.45.1", revision="def5678", server=elf(b"omoba-server ru 2"))
        start = len(self.fake.calls)
        result, _ = self.ship(newer, server=elf(b"omoba-server ru 2"))
        calls = self.fake.calls[start:]
        backup_call = next(i for i, call in enumerate(calls) if "--reason" in call and "pre-migration" in call)
        migration_call = next(i for i, call in enumerate(calls) if call[-1] == "migrate")
        for unit in SERVER_SERVICES:
            self.assertLess(calls.index(["systemctl", "stop", unit]), backup_call)
        self.assertLess(backup_call, migration_call)
        self.assertEqual(result["previous"], "0.45.0-ru-abc1234")
        self.assertEqual(self.fake.backup_runs, [["0.45.1-ru-def5678"]], "encrypted, off-host, before migrating")
        self.assertEqual(len(self.fake.dumps), 1)
        self.assertIn("/var/backups/omoba-ru/omoba_ru-before-0.45.1-ru-def5678-", self.fake.dumps[0])
        backup = result["database"]["backup"]
        self.assertEqual(backup["name"], "omoba-ru-20260921T000000Z-pre-migration.tar.gpg")
        self.assertEqual(backup["rollback_dump"], self.fake.dumps[0])
        history = json.loads(Path(self.fake.p(ru_host.HISTORY)).read_text().splitlines()[-1])
        self.assertEqual(history["database"]["backup"]["name"], backup["name"])

    def test_no_migration_without_an_off_host_backup(self):
        self.ship()
        migrations = len(self.fake.migrations)
        newer = self.server_payload(version="0.45.1", revision="def5678", server=elf(b"omoba-server ru 2"))
        # Not configured: refused before anything stops or migrates.
        self.fake.backups_configured = False
        preflight = self.fresh().ship_preflight(newer)
        self.assertFalse(preflight["ok"])
        self.assertIn("backups are not configured", "\n".join(preflight["problems"]))
        with self.assertRaises(ru_host.Refused) as refused:
            self.ship(newer, server=elf(b"omoba-server ru 2"))
        self.assertIn("--local-backup-only", refused.exception.message)
        self.assertEqual(len(self.fake.migrations), migrations)
        self.assertEqual(os.readlink(self.fake.p(ru_host.CURRENT)), "releases/0.45.0-ru-abc1234")
        self.assertTrue(self.fake.unit("omoba-lobby-ru")["active"], "nothing was stopped")
        # A failing backup (storage down) stops the ship the same way.
        self.fake.backups_configured, self.fake.fail_backup = True, True
        with self.assertRaises(SystemExit) as failed:
            self.ship(newer, server=elf(b"omoba-server ru 2"))
        self.assertIn("the pre-migration backup failed, nothing was migrated", str(failed.exception))
        self.assertIn("Connection refused", str(failed.exception))
        self.assertIn("ROLLED_BACK", str(failed.exception))
        self.assertEqual(len(self.fake.migrations), migrations)
        self.assertEqual(os.readlink(self.fake.p(ru_host.CURRENT)), "releases/0.45.0-ru-abc1234")
        # Before launch, without storage: only the plain rollback dump, on request.
        self.fake.backups_configured, self.fake.fail_backup = False, False
        local = dict(newer, local_backup_only=True)
        self.assertTrue(self.fresh().ship_preflight(local)["ok"])
        result, _ = self.ship(local, server=elf(b"omoba-server ru 2"))
        self.assertEqual(result["status"], "DEPLOYED")
        self.assertEqual(self.fake.backup_runs[-1], ["0.45.1-ru-def5678", "--local-only"])
        self.assertEqual(result["database"]["backup"]["mode"], "local-only")

    def test_ship_needs_the_current_backup_tool(self):
        self.ship()
        Path(self.fake.p(ru_host.BACKUP_SCRIPT)).write_text("#!/usr/bin/env python3\n# old\n")
        newer = self.server_payload(version="0.45.1", revision="def5678")
        with self.assertRaises(ru_host.Refused) as refused:
            self.ship(newer)
        self.assertIn("run bootstrap again", refused.exception.message)
        self.bootstrap()
        self.assertEqual(self.ship(newer)[0]["status"], "DEPLOYED")

    def test_ship_waits_for_the_vk_id_app_and_for_running_matches(self):
        self.tearDown()
        self.setUp_without_vk()
        with self.assertRaises(ru_host.Refused) as refused:
            self.ship()
        self.assertIn("OMOBA_VKID_CLIENT_ID is still a placeholder", refused.exception.message)
        self.bootstrap()
        self.ship()
        self.fake.extra_workers = [8100]
        newer = self.server_payload(version="0.45.1", revision="def5678")
        with self.assertRaises(ru_host.Refused) as refused:
            self.ship(newer)
        self.assertIn("match workers are running", refused.exception.message)
        self.assertEqual(os.readlink(self.fake.p(ru_host.CURRENT)), "releases/0.45.0-ru-abc1234")

    def setUp_without_vk(self):
        HostCase.setUp(self)
        self.fresh().bootstrap(self.payload(kind="bootstrap", vkid=None))

    def test_a_worker_started_before_lobby_shutdown_prevents_backup_and_migration(self):
        self.ship()
        newer = self.server_payload(version="0.45.1", revision="def5678")
        workers = self.fake.extra_workers
        stop = self.fake.systemctl

        def finish_shutdown(args):
            if args == ["stop", "omoba-lobby-ru"] and not workers:
                workers.append(8100)
            return stop(args)

        with mock.patch.object(self.fake, "systemctl", side_effect=finish_shutdown):
            with self.assertRaisesRegex(SystemExit, "match workers are running"):
                self.ship(newer)
        self.assertEqual(len(self.fake.migrations), 1)
        self.assertEqual(self.fake.backup_runs, [])
        self.assertEqual(os.readlink(self.fake.p(ru_host.CURRENT)), "releases/0.45.0-ru-abc1234")
        self.assertTrue(self.fake.unit("omoba-lobby-ru")["active"])

    def test_a_failed_start_reports_when_the_previous_services_do_not_recover(self):
        self.ship()
        self.fake.fail_start.add("omoba-lobby-ru")
        newer = self.server_payload(version="0.45.1", revision="def5678", server=elf(b"omoba-server ru 2"))
        with self.assertRaises(SystemExit) as failed:
            self.ship(newer, server=elf(b"omoba-server ru 2"))
        self.assertIn("restored the release pointer to 0.45.0-ru-abc1234", str(failed.exception))
        self.assertIn("previous services did not become ready", str(failed.exception))
        self.assertIn(self.fake.dumps[-1], str(failed.exception))
        self.assertNotIn("ROLLED_BACK", str(failed.exception))
        self.assertEqual(os.readlink(self.fake.p(ru_host.CURRENT)), "releases/0.45.0-ru-abc1234")

    def test_readiness_checks_the_running_account_api_binary(self):
        self.ship()
        release = f"{ru_host.RELEASES}/0.45.0-ru-abc1234"
        self.assertTrue(self.fresh().server_answers(release))
        pid = self.fake.unit("omoba-account-api-ru")["MainPID"]
        executable = Path(self.fake.p(f"/proc/{pid}/exe"))
        executable.unlink()
        executable.symlink_to(self.fake.p(f"{ru_host.RELEASES}/old/omoba-account-api"))
        self.assertEqual(self.fake.fetch("http://127.0.0.1:40550/health/ready"), 200)
        self.assertFalse(self.fresh().server_answers(release))

    def test_a_failed_first_install_is_left_stopped_and_disabled(self):
        self.fake.fail_start.add("omoba-account-api-ru")
        with self.assertRaises(SystemExit) as failed:
            self.ship()
        self.assertIn("first install", str(failed.exception))
        self.assertFalse({"omoba-lobby-ru", "omoba-account-api-ru"} & self.fake.enabled)

    def test_releases_are_immutable_and_uploads_checked(self):
        self.ship()
        other = self.server_payload(server=elf(b"different"))
        with self.assertRaises(ru_host.Refused) as refused:
            self.fresh().stage(other)
        self.assertIn("releases are immutable", refused.exception.message)
        newer = self.server_payload(version="0.45.1", revision="def5678")
        stage = self.fresh().stage(newer)
        for target in stage["upload_to"]:
            Path(self.fake.p(target)).write_bytes(b"tampered")
        with self.assertRaises(ru_host.Refused) as refused:
            self.fresh().activate_server(newer)
        self.assertIn("does not match the local sha256", refused.exception.message)

    def test_rollback_points_at_a_staged_release_without_migrating(self):
        self.ship()
        self.ship(self.server_payload(version="0.45.1", revision="def5678", server=elf(b"v2")), server=elf(b"v2"))
        migrations = len(self.fake.migrations)
        result = self.fresh().rollback(self.payload(kind="server", release="0.45.0-ru-abc1234"))
        self.assertEqual(result["status"], "DEPLOYED")
        self.assertEqual(result["mode"], "rollback")
        self.assertEqual(len(self.fake.migrations), migrations)
        self.assertEqual(os.readlink(self.fake.p(ru_host.CURRENT)), "releases/0.45.0-ru-abc1234")

    def test_ship_needs_a_bootstrapped_host(self):
        os.unlink(self.fake.p(ru_host.MARKER))
        with self.assertRaises(ru_host.Refused) as refused:
            self.fresh().stage(self.server_payload())
        self.assertIn("bootstrap", refused.exception.message)


@unittest.skipUnless(HAS_DATA_FILTER, "needs Python with the tarfile data filter (3.12+)")
class PortalAndRebootTest(HostCase):
    def setUp(self):
        super().setUp()
        self.node = self.install_node()
        self.bootstrap(node=self.node)
        self.fake.backups_configured = True
        self.work = tempfile.TemporaryDirectory()

    def tearDown(self):
        self.work.cleanup()
        super().tearDown()

    def test_ship_portal_unpacks_links_the_cache_and_starts(self):
        result, payload = self.ship_portal(portal_bundle(self.work.name))
        self.assertEqual(result["status"], "DEPLOYED")
        directory = self.fake.p(f"/opt/omoba-ru/portal/releases/{payload['release']}")
        self.assertEqual(os.readlink(os.path.join(directory, ".next/cache")), "/var/cache/omoba-portal-ru")
        self.assertEqual(json.loads(Path(directory, "BUILD.json").read_text())["bundle_sha256"], payload["sha256"])
        self.assertTrue(os.path.isfile(os.path.join(directory, ".next/static/chunks/app.js")))
        self.assertEqual(os.stat(os.path.join(directory, "server.js")).st_mode & 0o777, 0o644,
                         "readable by omoba-portal-ru")
        self.assertIn("omoba-portal-ru", self.fake.enabled)
        self.assertEqual(self.fresh().activate_portal(payload)["status"], "UNCHANGED")

    def test_ingress_update_requires_sign_in_settings_and_the_reviewed_previous_config(self):
        desired = KIT["caddyfile"]
        previous = desired.replace("/v1/auth/region", "/v1/auth/legacy-region")
        self.fake.write(ru_host.CADDYFILE, previous)
        payload = self.payload(kind="ingress", caddyfile=desired)
        report = self.fresh().ingress_preflight(payload)
        self.assertIn("OMOBA_SMTP_HOST", " ".join(report["problems"]))
        current_hash = hashlib.sha256(previous.encode()).hexdigest()
        self.assertEqual(report["caddyfile_sha256"], current_hash)
        self.assertFalse(report["ok"])
        self.fake.write("/opt/omoba-ru/country.mmdb", "fixture")
        with open(self.fake.p(ru_host.ENV_PATHS["account-api"]), "a") as account_env:
            account_env.write("\nOMOBA_SMTP_HOST=smtp.example.test\nOMOBA_SMTP_USER=example\n"
                              "OMOBA_SMTP_PASSWORD=example\nOMOBA_SMTP_FROM=game@example.test\n"
                              "OMOBA_AUTH_GEOIP_DB=/opt/omoba-ru/country.mmdb\n")
        self.assertFalse(self.fresh().ingress_preflight(payload)["ok"])
        payload["previous_sha256"] = current_hash
        self.assertTrue(self.fresh().ingress_preflight(payload)["ok"])
        with self.assertRaisesRegex(SystemExit, "must both answer"):
            self.fresh().activate_ingress(payload)
        self.ship()
        self.ship_portal(portal_bundle(self.work.name))
        self.assertEqual(self.fresh().activate_ingress(payload)["status"], "DEPLOYED")
        self.assertEqual(self.fresh().activate_ingress(payload)["status"], "UNCHANGED")

    def test_a_bundle_for_another_market_or_with_env_files_is_refused(self):
        cases = {"not built with OMOBA_MARKET=ru": {"market": "global (ekza on, supporter on, vk_sign_in off)"},
                 "not a production-contour build": {"contour": "dev"},
                 ".env.local would ship build-time env": {"extra": {".env.local": "SECRET=1\n"}}}
        for index, (needle, kwargs) in enumerate(cases.items()):
            directory = os.path.join(self.work.name, str(index))
            os.makedirs(directory)
            bundle = portal_bundle(directory, revision=f"abc123{index}", **kwargs)
            problems, _ = ru_host.inspect_bundle(bundle)
            self.assertTrue(any(needle in p for p in problems), (needle, problems))
            with self.assertRaises(ru_host.Refused) as refused:
                self.ship_portal(bundle)
            self.assertIn(needle, refused.exception.message)
            self.assertFalse(os.path.lexists(self.fake.p(ru_host.PORTAL_CURRENT)))

    def test_a_bundle_escaping_its_folder_is_refused(self):
        bundle = Path(self.work.name) / "omoba-portal-ru-abc1234.tar.gz"
        with tarfile.open(bundle, "w:gz") as archive:
            info = tarfile.TarInfo("omoba-portal-ru-abc1234/../../etc/cron.d/x")
            info.size = 2
            archive.addfile(info, io.BytesIO(b"x\n"))
        self.assertIn("outside", ru_host.inspect_bundle(bundle)[0][0])
        with self.assertRaises(ru_host.Refused):
            self.ship_portal(bundle)
        self.assertFalse(os.path.exists(self.fake.p("/etc/cron.d/x")))

    def test_a_portal_that_does_not_answer_rolls_back(self):
        _, first = self.ship_portal(portal_bundle(self.work.name))
        os.makedirs(os.path.join(self.work.name, "next"))
        self.fake.fail_start.add("omoba-portal-ru")
        with self.assertRaises(SystemExit) as failed:
            self.ship_portal(portal_bundle(os.path.join(self.work.name, "next"), revision="def5678"))
        self.assertIn(f"ROLLED_BACK to {first['release']}", str(failed.exception))
        self.assertEqual(os.readlink(self.fake.p(ru_host.PORTAL_CURRENT)), f"releases/{first['release']}")

    def test_everything_is_up_after_a_reboot_with_no_manual_step(self):
        self.ship()
        self.ship_portal(portal_bundle(self.work.name))
        report = self.fresh().status(self.payload())
        self.assertEqual(report["problems"], [])
        self.assertTrue(report["ok"])
        self.assertEqual(report["facts"]["account_api_http"], 200)
        self.fake.boot()
        after = self.fresh().status(self.payload())
        self.assertTrue(after["ok"], after["problems"])
        self.assertEqual(self.fresh().boot_id(), {"boot_id": "boot-2"})
        # A unit that is not enabled would not come back: status says so before the reboot test.
        self.fake.enabled.discard("omoba-portal-ru")
        self.fake.boot()
        problems = self.fresh().status(self.payload())["problems"]
        self.assertIn("omoba-portal-ru is not enabled: it would not start after a reboot", problems)
        self.assertIn("omoba-portal-ru is not running", problems)

    def test_status_reports_the_backups(self):
        self.ship()
        self.ship_portal(portal_bundle(self.work.name))
        report = self.fresh().status(self.payload())
        self.assertTrue(report["ok"], report["problems"])
        self.assertEqual(report["facts"]["backups"], {"off_host_sets": 3})
        self.fake.backups_configured = False
        self.fake.enabled.discard("omoba-backup-ru.timer")
        Path(self.fake.p("/etc/systemd/system/omoba-restore-drill-ru.timer")).write_text("[Timer]\n")
        os.chmod(self.fake.p(ru_host.BACKUP_ENV), 0o644)
        problems = "\n".join(self.fresh().status(self.payload())["problems"])
        for needle in ("backups: OMOBA_BACKUP_TARGET is not set",
                       "omoba-backup-ru.timer is not enabled: it would not run after a reboot",
                       "omoba-restore-drill-ru.timer differs from ops/vps/ru/omoba-restore-drill-ru.timer",
                       "/opt/omoba-ru/backup.env must be root-owned with mode 0600"):
            self.assertIn(needle, problems)
        Path(self.fake.p(ru_host.BACKUP_SCRIPT)).write_text("#!/usr/bin/env python3\n")
        problems = self.fresh().status(self.payload())["problems"]
        self.assertIn("/opt/omoba-ru/backup/ru_backup.py is not ops/vps/ru/ru_backup.py (bootstrap installs it)",
                      problems)
        self.assertFalse(any(problem.startswith("backups: ") for problem in problems), "a changed tool is not run")

    def test_status_reports_the_monitoring(self):
        """LR-17: the kit, its timer, alerts.env, the journal limits and the host check's disk and
        worker findings (its unit findings are status's own)."""
        self.ship()
        self.ship_portal(portal_bundle(self.work.name))
        report = self.fresh().status(self.payload())
        self.assertTrue(report["ok"], report["problems"])
        self.assertEqual(report["facts"]["monitor"], {"disk": {"/": {"free_percent": 71.0}}, "workers": {"live": 0}})
        self.assertIn("monitor: no Telegram bot in /opt/omoba-ru/alerts.env: alerts reach the journal only",
                      report["warnings"])
        self.fake.monitor_problems = [("disk:/", "only 9% free on the filesystem of / (1.8 of 20.0 GiB; alert below 15%)"),
                                      ("unit:omoba-portal-ru.service", "omoba-portal-ru.service is not running"),
                                      ("postgres:connect", "PostgreSQL does not accept connections on port 5432")]
        self.fake.enabled.discard(ru_host.MONITOR_TIMER)
        os.chmod(self.fake.p(ru_host.ALERTS_ENV), 0o644)
        os.unlink(self.fake.p(ru_host.JOURNALD_DROPIN))
        os.unlink(self.fake.p(ru_host.PG_ALERT_DROPIN))
        problems = self.fresh().status(self.payload())["problems"]
        for needle in ("monitor: only 9% free on the filesystem of /",
                       "omoba-monitor-ru.timer is not enabled: the host check would not run after a reboot",
                       "/opt/omoba-ru/alerts.env must be root-owned with mode 0600",
                       "/etc/systemd/journald.conf.d/50-omoba-ru.conf is not ops/vps/ru/journald-omoba-ru.conf",
                       "/etc/systemd/system/postgresql@.service.d/50-omoba-ru-alert.conf is not "
                       "ops/vps/ru/postgresql-alert-ru.conf (bootstrap installs it): a crashed PostgreSQL alerts only "
                       "at the next host check"):
            self.assertTrue(any(problem.startswith(needle) for problem in problems), (needle, problems))
        self.assertFalse([problem for problem in problems if "monitor: omoba-portal-ru" in problem
                          or "monitor: PostgreSQL" in problem], "status checks units and PostgreSQL itself")
        # Bootstrap puts the limits, the drop-in and the timer back and leaves the owner's alerts.env alone.
        Path(self.fake.p(ru_host.ALERTS_ENV)).write_text("OMOBA_ALERT_DISK_MIN_FREE_PERCENT=20\n")
        done = self.bootstrap()["done"]
        self.assertIn(f"install {ru_host.JOURNALD_DROPIN}", done)
        self.assertIn(f"install {ru_host.PG_ALERT_DROPIN}", done)
        self.assertIn(f"systemctl enable {ru_host.MONITOR_TIMER}", done)
        self.assertEqual(Path(self.fake.p(ru_host.ALERTS_ENV)).read_text(), "OMOBA_ALERT_DISK_MIN_FREE_PERCENT=20\n")
        Path(self.fake.p(ru_host.MONITOR_SCRIPT)).write_text("#!/usr/bin/env python3\n")
        problems = self.fresh().status(self.payload())["problems"]
        self.assertIn("/opt/omoba-ru/monitor/ru_monitor.py is not ops/vps/ru/ru_monitor.py (bootstrap installs it)",
                      problems)
        self.assertFalse(any(problem.startswith("monitor: ") for problem in problems), "a changed tool is not run")

    def test_status_lists_published_downloads_and_a_log_caddy_cannot_write(self):
        """LR-23: release.py publish fills DOWNLOADS/<tag>/; Caddy must own its download log."""
        self.ship()
        self.ship_portal(portal_bundle(self.work.name))
        os.makedirs(self.fake.p(ru_host.DOWNLOADS + "/v0.45.0"))
        os.makedirs(self.fake.p(ru_host.DOWNLOADS + "/.downloads"))   # a stray rsync staging folder
        report = self.fresh().status(self.payload())
        self.assertTrue(report["ok"], report["problems"])
        self.assertEqual(report["facts"]["downloads"], ["v0.45.0"])
        with mock.patch.object(ru_host.Host, "uid", lambda host, user: 0 if user == "caddy" else os.getuid()):
            problems = self.fresh().status(self.payload())["problems"]
        self.assertIn(f"{ru_host.DOWNLOAD_LOG} is not owned by caddy: Caddy cannot log downloads", problems)
        os.unlink(self.fake.p(ru_host.DOWNLOAD_LOG))
        problems = self.fresh().status(self.payload())["problems"]
        self.assertIn(f"{ru_host.DOWNLOAD_LOG} is missing (bootstrap creates it for Caddy)", problems)
        # Bootstrap creates it again and leaves an existing log (with its counts) alone.
        self.assertIn(f"create {ru_host.DOWNLOAD_LOG} (caddy, 0640)", self.bootstrap()["done"])
        Path(self.fake.p(ru_host.DOWNLOAD_LOG)).write_text('{"status": 200}\n')
        self.assertNotIn(f"create {ru_host.DOWNLOAD_LOG} (caddy, 0640)", self.bootstrap()["done"])
        self.assertEqual(Path(self.fake.p(ru_host.DOWNLOAD_LOG)).read_text(), '{"status": 200}\n')

    def test_status_reports_drift(self):
        self.ship()
        self.ship_portal(portal_bundle(self.work.name))
        self.fake.ufw["rules"].append(("allow", "5432/tcp", ""))
        self.fake.tcp.add(("0.0.0.0", 5432))
        os.unlink(self.fake.p(ru_host.SSHD_DROPIN))
        self.fake.dns[NAMES["lobby"]][socket.AF_INET] = set()
        os.chmod(self.fake.p(ru_host.ENV_PATHS["portal"]), 0o644)
        self.fake.nft_loaded = False
        problems = "\n".join(self.fresh().status(self.payload())["problems"])
        for needle in ("ufw opens 5432/tcp", "PostgreSQL listens on ['0.0.0.0:5432']", "sshd passwordauthentication",
                       f"{NAMES['lobby']} has no A record", "portal.env has mode 0o644",
                       "nftables table inet omoba_limits is not loaded"):
            self.assertIn(needle, problems)


class RemoteEntryTest(unittest.TestCase):
    def test_the_host_half_runs_as_root_only(self):
        with mock.patch("os.geteuid", return_value=1000):
            with self.assertRaises(ru_host.Refused):
                ru_host.remote_main(["status", ru_host.encode_payload({})])
        with self.assertRaises(ru_host.Refused):
            ru_host.remote_main(["deploy-everything"])
        with self.assertRaises(ru_host.Refused):
            ru_host.decode_payload("not base64!")


def args(**values):
    defaults = {"host": None, "ip": None, "behind_nat": False, "country_confirmed": False, "check": False,
                "apply": False}
    return SimpleNamespace(**{**defaults, **values})


class MacTargetTest(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.dict(os.environ, {}, clear=False)
        patcher.start()
        self.addCleanup(patcher.stop)
        for key in ("RU_HOST", "RU_IP", "DEV_IP"):
            os.environ.pop(key, None)

    def resolve(self, alias="vds-ru", ip=RU_IP, hostname=RU_IP, user="root", countries=("RU",), **extra):
        return ru_host.resolve_target(args(host=alias, ip=ip, **extra), need_ip=True, country=True,
                                      config_reader=lambda _: {"hostname": hostname, "user": user},
                                      whois=lambda _: set(countries))

    def test_the_ru_vps_is_accepted(self):
        target = self.resolve()
        self.assertEqual((target["alias"], target["expected_ip"]), ("vds-ru", RU_IP))

    def test_other_hosts_are_refused_before_any_ssh(self):
        cases = {"production or dev VPS": dict(alias="vds-eternal"),
                 "is the production VPS": dict(ip=PROD_IP, hostname=PROD_IP),
                 "connects to": dict(hostname="95.163.10.21"),
                 "logs in as": dict(user="ubuntu"),
                 "the RU host must be in Russia": dict(countries=("NL",)),
                 "gives no country": dict(countries=())}
        for needle, kwargs in cases.items():
            with self.assertRaises(ru_host.Refused, msg=needle) as refused:
                self.resolve(**kwargs)
            self.assertIn(needle, refused.exception.message)
        os.environ["DEV_IP"] = DEV_IP
        with self.assertRaises(ru_host.Refused) as refused:
            self.resolve(ip=DEV_IP, hostname=DEV_IP)
        self.assertIn("dev VPS", refused.exception.message)

    def test_the_owner_can_confirm_the_country_when_whois_is_silent(self):
        self.assertEqual(self.resolve(countries=(), country_confirmed=True)["expected_ip"], RU_IP)

    def test_reboot_check_waits_for_a_new_boot_and_a_clean_status(self):
        boots = iter(["boot-1", "boot-1", "boot-2"])
        statuses = iter([{"ok": True, "problems": []}, {"ok": False, "problems": ["omoba-portal-ru is not running"]},
                         {"ok": True, "problems": []}])
        reboots = []

        def remote(alias, mode, payload=None, check=True):
            text = json.dumps({"boot_id": next(boots)} if mode == "boot-id" else next(statuses))
            return text if check else (0, text)
        clock = iter(range(0, 10_000, 10))
        with mock.patch.object(ru_host, "ssh_remote", side_effect=remote), \
                mock.patch.object(ru_host, "ssh_config", return_value={"hostname": RU_IP, "user": "root"}), \
                mock.patch.object(ru_host.subprocess, "run", side_effect=lambda cmd, **kw: reboots.append(cmd)):
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = ru_host.command_reboot_check(args(host="vds-ru", ip=RU_IP, apply=True, boot_timeout=600,
                                                         ready_timeout=300),
                                                    sleep=lambda _: None, clock=lambda: next(clock))
        self.assertEqual(code, 0)
        self.assertEqual(reboots, [["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "vds-ru",
                                    "systemctl", "reboot"]])
        result = json.loads(out.getvalue())
        self.assertTrue(result["ok"] and result["rebooted"])

    def test_reboot_check_refuses_an_unhealthy_host(self):
        with mock.patch.object(ru_host, "ssh_remote", return_value=json.dumps(
                {"ok": False, "problems": ["no portal release yet (ship-portal)"]})), \
                mock.patch.object(ru_host, "ssh_config", return_value={"hostname": RU_IP, "user": "root"}), \
                mock.patch.object(ru_host.subprocess, "run") as run:
            with self.assertRaises(ru_host.Refused):
                ru_host.command_reboot_check(args(host="vds-ru", ip=RU_IP, apply=True, boot_timeout=1,
                                                  ready_timeout=1))
            run.assert_not_called()

    def test_downloads_are_counted_on_the_ru_host_only(self):
        """LR-23: the counter runs on the host as piped stdin; only totals come back."""
        calls = []

        def run(command, **kwargs):
            calls.append((command, kwargs))
            return subprocess.CompletedProcess(command, 0, b'{"total_downloads": 3}\n', b"")
        ru = markets.MARKETS["ru"]
        with mock.patch.object(ru_host, "ssh_config", return_value={"hostname": RU_IP, "user": "root"}):
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(ru_host.command_downloads(args(host="vds-ru", ip=RU_IP, since="2026-11-01",
                                                                until=None), run=run), 0)
            self.assertEqual(json.loads(out.getvalue()), {"total_downloads": 3})
            command, kwargs = calls[0]
            self.assertEqual(command[:9], ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "vds-ru",
                                           "python3", "-", "count"])
            self.assertEqual(command[9:], ["--log", ru_host.DOWNLOAD_LOG, "--prefix", ru.downloads_path,
                                           f"--label={ru.label}", "--since", "2026-11-01"])
            self.assertEqual(kwargs["input"], (ROOT / "ops/vps/ru/ru_downloads.py").read_bytes())
            # Refused before any ssh: a bad day, the production VPS, a host that is not $RU_IP.
            calls.clear()
            for bad in (dict(since="1 day ago"), dict(until="2026-11-01; reboot")):
                with self.assertRaises(ru_host.Refused):
                    ru_host.command_downloads(args(host="vds-ru", ip=RU_IP, **{"since": None, "until": None, **bad}),
                                              run=run)
            with self.assertRaises(ru_host.Refused):
                ru_host.command_downloads(args(host="vds-eternal", ip=RU_IP, since=None, until=None), run=run)
        with mock.patch.object(ru_host, "ssh_config", return_value={"hostname": PROD_IP, "user": "root"}), \
                self.assertRaises(ru_host.Refused):
            ru_host.command_downloads(args(host="vds-ru", ip=RU_IP, since=None, until=None), run=run)
        self.assertEqual(calls, [])

    def test_a_dry_run_contacts_nothing(self):
        with mock.patch.object(ru_host, "ssh_remote") as remote, mock.patch.object(ru_host, "ssh_config",
                                                                                   return_value=None):
            out = io.StringIO()
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(ru_host.main(["bootstrap", "--host", "vds-ru", "--ip", RU_IP]), 0)
            remote.assert_not_called()
        self.assertTrue(json.loads(out.getvalue())["dry_run"])


class MacPackageTest(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.addCleanup(self.work.cleanup)

    def package(self, name="omoba-0.45.0-ru-server-linux-x64.tar.gz", top="omoba-0.45.0-ru-server", server=SERVER,
                members=("omoba-server", "omoba-account-api")):
        path = Path(self.work.name) / name
        with tarfile.open(path, "w:gz") as archive:
            for member, data in (("omoba-server", server), ("omoba-account-api", ACCOUNT_API), ("omoba", b"client")):
                if member != "omoba" and member not in members:
                    continue
                info = tarfile.TarInfo(f"{top}/{member}")
                info.size, info.mode = len(data), 0o755
                archive.addfile(info, io.BytesIO(data))
        return path

    def test_only_the_ru_server_bundle_ships(self):
        version, binaries = ru_host.read_package(self.package())
        self.assertEqual(version, "0.45.0")
        self.assertEqual(binaries["omoba-server"], SERVER)
        self.assertEqual(binaries["omoba-account-api"], ACCOUNT_API)
        self.assertEqual(ru_host.read_package(self.package("omoba-0.46.0-rc.1-ru-server-linux-x64.tar.gz",
                                                           "omoba-0.46.0-rc.1-ru-server"))[0], "0.46.0-rc.1")
        # Player packages (LR-22: the RU one has no omoba-account-api) and other markets are refused.
        for name, top in (("omoba-0.45.0-ru-linux-x64.tar.gz", "omoba-0.45.0-ru"),
                          ("omoba-0.45.0-linux-x64.tar.gz", "omoba-0.45.0"),
                          ("omoba-0.45.0-dev-linux-x64.tar.gz", "omoba-0.45.0-dev"),
                          ("omoba-0.45.0-ru-dev-linux-x64.tar.gz", "omoba-0.45.0-ru-dev"),
                          ("omoba-0.45.0-server-linux-x64.tar.gz", "omoba-0.45.0-server")):
            with self.assertRaises(ru_host.Refused, msg=name):
                ru_host.read_package(self.package(name, top))
        # The bundle's folder is part of its name; a bundle without the Account API is refused.
        with self.assertRaises(ru_host.Refused):
            ru_host.read_package(self.package(top="omoba-0.45.0-ru"))
        with self.assertRaises(ru_host.Refused):
            ru_host.read_package(self.package(members=("omoba-server",)))
        with self.assertRaises(ru_host.Refused):
            ru_host.read_package(self.package(server=elf(machine=b"\xb7\x00")))

    def test_the_bundle_name_is_the_one_release_py_builds(self):
        import release
        name = release.server_bundle_name("0.45.0", "ru")
        self.assertEqual(name, "omoba-0.45.0-ru-server-linux-x64.tar.gz")
        self.assertEqual(ru_host.RU_PACKAGE.fullmatch(name).group(1), "0.45.0")
        self.assertEqual(release.server_bundle_root("0.45.0", "ru"), "omoba-0.45.0-ru-server")
        self.assertIsNone(ru_host.RU_PACKAGE.fullmatch(release.artifact_name("0.45.0", "linux", "prod", "ru")))

    def test_ship_apply_uploads_only_what_the_host_asks_for(self):
        package = self.package()
        answers = {"preflight": json.dumps({"ok": True}),
                   "stage": json.dumps({"upload_to": ["/opt/omoba-ru/releases/0.45.0-ru-abc1234/omoba-server.part"]}),
                   "activate": json.dumps({"status": "DEPLOYED"})}
        sent = []

        def remote(alias, mode, payload=None, check=True):
            sent.append((mode, payload))
            return answers[mode]
        uploads = []
        with mock.patch.object(ru_host, "ssh_remote", side_effect=remote), \
                mock.patch.object(ru_host, "ssh_config", return_value={"hostname": RU_IP, "user": "root"}), \
                mock.patch.object(ru_host.subprocess, "run", side_effect=lambda cmd, **kw: uploads.append(
                    (cmd, Path(cmd[-2]).read_bytes()))), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            code = ru_host.main(["ship", "--package", str(package), "--revision", "abc1234", "--host", "vds-ru",
                                 "--ip", RU_IP, "--apply"])
        self.assertEqual(code, 0)
        self.assertEqual([mode for mode, _ in sent], ["preflight", "stage", "activate"])
        self.assertEqual(sent[-1][1]["release"], "0.45.0-ru-abc1234")
        self.assertEqual(sent[-1][1]["grants"], GRANTS)
        self.assertIs(sent[-1][1]["local_backup_only"], False)
        self.assertEqual(sent[-1][1]["backup_kit_z"], KIT["backup_kit_z"])
        self.assertEqual(len(uploads), 1)
        self.assertEqual(uploads[0][0][-1], "vds-ru:/opt/omoba-ru/releases/0.45.0-ru-abc1234/omoba-server.part")
        self.assertEqual(uploads[0][1], SERVER)
        answers["stage"] = json.dumps({"upload_to": ["/etc/cron.d/evil.part"]})
        sent.clear()
        with mock.patch.object(ru_host, "ssh_remote", side_effect=remote), \
                mock.patch.object(ru_host, "ssh_config", return_value={"hostname": RU_IP, "user": "root"}), \
                contextlib.redirect_stdout(io.StringIO()), self.assertRaises(ru_host.Refused):
            ru_host.main(["ship", "--package", str(package), "--revision", "abc1234", "--host", "vds-ru",
                          "--ip", RU_IP, "--apply"])

    def test_portal_bundle_packs_a_built_ru_checkout(self):
        web = Path(self.work.name) / "omoba-web"
        standalone = web / ".next/standalone"
        standalone.mkdir(parents=True)
        portal_tree(standalone)
        (standalone / ".env").write_text("SECRET=1\n")   # Next copies .env files; the bundle must not
        (standalone / ".next/cache").mkdir()
        (web / ".next/static/chunks").mkdir(parents=True)
        (web / ".next/static/chunks/app.js").write_text("x\n")
        (web / "public").mkdir()
        (web / "public/robots.txt").write_text("User-agent: *\n")
        (web / ".gitignore").write_text(".next/\n")
        for command in (["git", "init", "-q"], ["git", "add", "."],
                        ["git", "-c", "user.email=t@example.com", "-c", "user.name=t", "commit", "-qm", "x"]):
            subprocess.run(command, cwd=web, check=True)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            ru_host.main(["portal-bundle", "--web", str(web), "--out", self.work.name])
        result = json.loads(out.getvalue())
        bundle = Path(result["bundle"])
        self.assertRegex(bundle.name, ru_host.PORTAL_BUNDLE)
        self.assertEqual(ru_host.inspect_bundle(bundle), ([], []))
        with tarfile.open(bundle) as archive:
            names = archive.getnames()
            self.assertEqual({(m.uid, m.uname, m.mode) for m in archive.getmembers() if m.isfile()},
                             {(0, "root", 0o644)}, "readable by the portal user whatever the Mac's umask")
        top = bundle.name[:-len(".tar.gz")]
        self.assertIn(f"{top}/public/robots.txt", names)
        self.assertIn(f"{top}/.next/static/chunks/app.js", names)
        self.assertNotIn(f"{top}/.env", names)
        self.assertNotIn(f"{top}/.next/cache", names)


class MacEscrowTest(unittest.TestCase):
    """`ru_host.py escrow`: encrypted on the host to the holder's public key, saved here (LR-03)."""

    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.addCleanup(self.work.cleanup)
        self.public = Path(self.work.name) / "holder.asc"
        self.public.write_text("-----BEGIN PGP PUBLIC KEY BLOCK-----\nxx\n-----END PGP PUBLIC KEY BLOCK-----\n")

    def escrow(self, out, recipient=None, stdout=b"-----BEGIN PGP MESSAGE-----\nyy\n", code=0, alias="vds-ru"):
        calls = []

        def run(command, **kwargs):
            calls.append((command, kwargs.get("input")))
            return subprocess.CompletedProcess(command, code, stdout, b"")
        with mock.patch.object(ru_host, "ssh_config", return_value={"hostname": RU_IP, "user": "root"}), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            result = ru_host.command_escrow(args(host=alias, ip=RU_IP, recipient_file=str(recipient or self.public),
                                                 out=str(out)), run=run)
        return result, calls

    def test_the_ciphertext_is_saved_owner_only_and_the_key_goes_by_stdin(self):
        out = Path(self.work.name) / "omoba-ru-secrets.asc"
        code, calls = self.escrow(out)
        self.assertEqual(code, 0)
        command, sent = calls[0]
        self.assertEqual(command[:6], ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "vds-ru"])
        self.assertEqual(command[6:], ["/usr/bin/python3", "/opt/omoba-ru/backup/ru_backup.py", "escrow",
                                       "--recipient-file", "-"])
        self.assertEqual(sent, self.public.read_bytes())
        self.assertEqual(out.read_bytes(), b"-----BEGIN PGP MESSAGE-----\nyy\n")
        self.assertEqual(os.stat(out).st_mode & 0o777, 0o600)
        with self.assertRaises(ru_host.Refused):
            self.escrow(out)   # never overwritten

    def test_refusals(self):
        out = Path(self.work.name) / "x.asc"
        secret = Path(self.work.name) / "secret.asc"
        secret.write_text("-----BEGIN PGP PRIVATE KEY BLOCK-----\n")
        with self.assertRaises(ru_host.Refused):
            self.escrow(out, recipient=secret)
        with self.assertRaises(ru_host.Refused):
            self.escrow(out, alias="vds-eternal")
        with self.assertRaises(SystemExit):
            self.escrow(out, stdout=b"plaintext!", code=0)
        self.assertFalse(out.exists())


if __name__ == "__main__":
    unittest.main()
