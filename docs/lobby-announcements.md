# Lobby announcements

A regional operator can publish short news to native players on Home. Each
client needs one build with this feature. Older clients ignore the feed and
keep their bundled copy. This is in-game news, with no background notifications
when the app is closed. No database, account token, service restart, game
packet change or client release is needed to publish or withdraw an item.

## Install the read-only feed

The account host serves exactly `GET /v1/announcements.json` over HTTPS.
Use the matching news block in `ops/vps/Caddyfile.account-global` or
`ops/vps/ru/Caddyfile.ru`. The public file is
`/var/lib/omoba/news/announcements.json` on Global and
`/var/lib/omoba-ru/news/announcements.json` on RU. Keep the directory
operator-owned and grant the web server read and traversal access only.
Use a separate file for each region and environment. Never proxy arbitrary
paths to the operator directory. On Nginx the equivalent Global location is

```nginx
location = /v1/announcements.json {
    limit_except GET { deny all; }
    alias /var/lib/omoba/news/announcements.json;
    default_type application/json;
    add_header Cache-Control "no-store" always;
    add_header X-Content-Type-Options nosniff always;
}
```

Use the RU path on RU. Initialize the feed once with the command below.
Validate the existing host configuration before reloading it. Check that GET
returns an empty feed for the expected region, POST is rejected and a sibling
file cannot be read. Roll back by restoring the previous ingress configuration.
An absent endpoint is safe for play.

## Operate the feed

Run the Python 3.9+ script on the selected host via an authorized SSH session.
The examples use a shell variable for an existing trusted Global SSH alias.
Replace the alias and use `--region ru` on the Russian host. The script does
not need to stay installed. These commands work from the repository root.

```sh
ssh "$GLOBAL_HOST" python3 - --region global init < scripts/announcements.py
ssh "$GLOBAL_HOST" python3 - --region global list < scripts/announcements.py
```

For publication, copy the script to the host and run the following commands
**on the host** in its folder. Adjust the dates before publishing.

```sh
python3 announcements.py --region global --dry-run publish \
  --start 2027-01-09T17:00:00Z --end 2027-01-09T19:00:00Z \
  --en 'Community games tonight. Join Casual PvP at 18:00 UTC.'
python3 announcements.py --region global publish \
  --start 2027-01-09T17:00:00Z --end 2027-01-09T19:00:00Z \
  --en 'Community games tonight. Join Casual PvP at 18:00 UTC.'
python3 announcements.py --region global list
python3 announcements.py --region global remove 123456789
```

Use the actual ID from the publication result for removal. Omit `--start`
to publish immediately. `--end` is required. A new item goes first. To correct
one, remove its ID and publish a new item. To rehearse locally, add
`--directory /path/to/test-feed` before the subcommand for every invocation.
The tool serializes concurrent writes and replaces the file atomically.

## Delivery

- Use any combination of `--en`, `--ru` and `--zh-hans`. A client uses its
  chosen language, then English, then the first available language in code
  order. Prefer short copy that fits in three lines. Longer text can scroll.
  Keep messages public. No personal details, credentials or private codes.
- The schema is `{"schema":1,"region":"global","items":[]}`. Each item has
  a unique positive integer `id`, Unix seconds `starts_at` (inclusive) and
  `ends_at` (exclusive), and a `text` map keyed by locale. Limit each translation
  to 180 characters of plain text. No actions, executable code, rich text or
  clickable links. Maximum 16 items and 16 KiB in total.
- After region selection and legal acceptance, Home checks the regional
  endpoint asynchronously at most once a minute. Clients evaluate schedules
  against their device clock. A successful empty response withdraws all news.
  An unavailable or malformed feed cannot block play. Old content disappears
  after two minutes without a successful refresh, or sooner on expiry.
- Admission, updates, resume, invites and account protection take precedence.
  Dismissal reveals the next active item. The last 128 dismissed IDs stay in
  local storage for this region and connection profile. No receipts are sent.
