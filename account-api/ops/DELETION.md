# Regional account deletion

## Intake and triage

The active device confirms an in-game request in Profile → Protect progress.
The API verifies its signature and creates one regional queue entry. Reopening
the same screen checks status. Queuing a request does not complete erasure.
An authorized operator needs to check the queue daily and meet the 30-day
deadline. Keep all case material in the originating region.

For a support request, verify account control through an authenticated device
or a previously verified channel. A nickname alone proves nothing. Do not ask
for a password, private key, login code or recovery code. Never manufacture a
signed request for a player. Track verified support cases separately if the
player cannot use the in-game flow. Reply through the verified channel when
processing finishes, including any retention exceptions.

Use an approved regional connection and keep identifiers out of shell history,
command arguments, screenshots and public issue trackers. Review privately:

```sql
SELECT region FROM public.career_account_region WHERE singleton;
SELECT requested_at, requested_at + interval '30 days' AS due_at, profile_id
FROM portal.deletion_requests ORDER BY requested_at;
```

## Limited procedure for unplayed accounts

Use only after the receipt-capable API and game have been verified. Check for
external copies, pending sign-ins, customer support records, uploaded assets
and outstanding incidents. Confirm an appropriate backup and retention plan.
Drain writers, including the game and portal, to avoid reintroducing data from
in-flight sessions. Use an authorized maintenance role, never the application
role. Do not grant the service extra database privileges.

In a fresh private psql session started with -X, supply region, profile_id and
the exact requested_at including offset and fractional seconds via psql
variables. Using the prompts below keeps values out of the command arguments.
Run from the repository root.

```text
\prompt 'Expected region (ru or global) ' region
\prompt 'Queued profile ID ' profile_id
\prompt 'Exact request timestamp with timezone ' requested_at
\unset apply_deletion
\i account-api/ops/complete_unplayed_deletion.sql
```

The default rehearsal rolls back all account changes. PostgreSQL sequences may
advance. Any error requires a rollback and a new review. The operation checks
the regional marker, both schemas, profile, exact request time and dependencies.
A refusal leaves the request queued. Escalate immediately where needed. Do not
clear a report, bypass a payment hold, alter immutable receipts or delete a match
directory to make this procedure succeed.

After independent case verification and authorization for permanent erasure,
use the same three reviewed values in a dedicated connection. Only an explicit
psql variable `apply_deletion=on` commits. Never put it in a startup file.
Close the connection after the single case. No runtime job invokes this file.

## What to verify afterwards

- Confirm the original handle, sessions, settings, recovery codes, links,
  private builds, eligible face submissions and friendships are gone.
- Verify the queue entry has been replaced with a completion event. The
  service retains a pseudonymous profile ID and revoked public keys to prevent
  re-registration with a revoked credential. The public handle becomes an
  unused Deleted handle. Expiring security counters and replay nonces remain
  subject to their own retention timers. Review separate records and backups.
- A device active at erasure may sign a fresh Status request for 30 days.
  The server returns only confirmation with zero devices, zero codes and no
  provider names. A previous revocation, an expired receipt or a different
  key cannot read this confirmation. No login, recovery or new code is issued.
  The operator must arrange separate confirmation if device delivery is
  unavailable. The screen requires reopening and does not send a notification.
- Test on consenting disposable profiles. Never ask a player for their device
  key. Confirm an unaffected account can still sign in and play.

## Cases outside this procedure

Played accounts, moderation cases, active sessions in a match, approved
submissions, connected creator services, billing records and missing active
devices require separate processing. Preserve other players' results and
ratings. Resolve erasure of historical names, raw receipts and associated
content under the applicable retention rules. This procedure cannot establish
that these cases have been fulfilled. Never mark completion early.

## Regression test

Run `python3 -B account-api/tests/unplayed_deletion.py` with a local Docker
daemon and the existing postgres:16-alpine image. The test never takes a
database URL. It creates two temporary containers in succession with no
network, no published ports and no host mounts. It uses synthetic profiles,
the real SQL migrations and the exact receipt query from the API.
