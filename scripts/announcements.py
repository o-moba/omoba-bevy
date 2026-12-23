#!/usr/bin/env python3
"""Manage a regional OMOBA news feed over an existing operator SSH session."""
import argparse
from datetime import datetime
import fcntl
import json
import os
from pathlib import Path
import tempfile
import time
import unicodedata


def timestamp(value):
    try:
        instant = datetime.fromisoformat(value.replace("Z", "+00:00"))
        if instant.tzinfo is None or instant.timestamp() < 0:
            raise ValueError
        return int(instant.timestamp())
    except ValueError as exc:
        raise argparse.ArgumentTypeError("Use an ISO 8601 date with timezone") from exc


def message(value):
    text = value.strip()
    if (not text or len(text) > 180 or any(
            unicodedata.category(c) in ("Cc", "Cf", "Zl", "Zp", "Cs") for c in text)):
        raise ValueError("Use 1-180 plain text characters on a single line")
    return text


def update(feed, args, now):
    if feed.get("schema") != 1 or feed.get("region") != args.region:
        raise ValueError("Unexpected schema or region")
    items = feed["items"]
    if args.action == "list":
        return
    if args.action == "init":
        raise ValueError("This feed already exists")
    if args.action == "remove":
        remaining = [row for row in items if row["id"] != args.id]
        if len(remaining) == len(items):
            raise ValueError("Unknown announcement id")
        feed["items"] = remaining
        return
    text = {locale: message(value) for locale, value in (
        ("ru", args.ru), ("en", args.en), ("zh-Hans", args.zh_hans)) if value is not None}
    start = now if args.start is None else args.start
    if not text or args.end <= max(start, now):
        raise ValueError("Supply a translation and a future end after the start")
    current = [row for row in items if row["ends_at"] > now]
    if len(current) >= 16:
        raise ValueError("Remove an item before publishing another")
    news_id = max(time.time_ns() // 1_000_000, max((row["id"] for row in items), default=0) + 1)
    feed["items"] = [dict(id=news_id, starts_at=start, ends_at=args.end, text=text), *current]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--region", required=True, choices=["ru", "global"])
    parser.add_argument("--directory", type=Path, help="Use an isolated directory for rehearsal")
    parser.add_argument("--dry-run", action="store_true", help="Preview the full JSON without saving")
    actions = parser.add_subparsers(dest="action", required=True)
    actions.add_parser("init", help="Create an empty feed once")
    actions.add_parser("list")
    remove = actions.add_parser("remove", help="Withdraw one message")
    remove.add_argument("id", type=int)
    publish = actions.add_parser("publish", help="Insert a new message before existing items")
    publish.add_argument("--ru")
    publish.add_argument("--en")
    publish.add_argument("--zh-hans")
    publish.add_argument("--start", type=timestamp, help="Default is now")
    publish.add_argument("--end", type=timestamp, required=True)
    args = parser.parse_args(argv)
    directory = args.directory or Path("/var/lib", "omoba-ru" if args.region == "ru" else "omoba", "news")
    path = directory / "announcements.json"
    if args.action == "init" and not args.dry_run:
        directory.mkdir(mode=0o755, parents=True, exist_ok=True)
    # Serialize edits on the directory itself so readers never see a partial file.
    lock = os.open(directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if path.is_symlink():
            raise ValueError("Refusing to publish through a symlink")
        if args.action == "init" and not path.exists():
            feed = dict(schema=1, region=args.region, items=[])
        else:
            if not path.is_file() or path.stat().st_size > 16384:
                raise ValueError("Expected an initialized feed of up to 16 KiB")
            feed = json.loads(path.read_bytes())
            update(feed, args, int(time.time()))
        data = (json.dumps(feed, ensure_ascii=False, separators=(",", ":")) + "\n").encode()
        if len(data) > 16384:
            raise ValueError("Feed exceeds 16 KiB")
        if args.action != "list" and not args.dry_run:
            with tempfile.NamedTemporaryFile(dir=directory, delete=False) as out:
                temp = Path(out.name)
                try:
                    out.write(data)
                    out.flush()
                    os.fchmod(out.fileno(), 0o644)
                    os.fsync(out.fileno())
                    os.replace(temp, path)
                finally:
                    temp.unlink(missing_ok=True)
        print(data.decode(), end="")
    finally:
        os.close(lock)


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, ValueError, TypeError) as error:
        raise SystemExit(str(error)) from error
