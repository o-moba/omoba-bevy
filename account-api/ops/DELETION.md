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

## Standard procedure for unplayed accounts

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
\unset include_history
\unset apply_deletion
\i account-api/ops/complete_deletion.sql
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

## Optional maintenance for completed matches

The history path is disabled by default. It needs separate approval for the
specific account, reviewed timing, backups, a maintenance outage and a tested
restore in the same region. Match receipts are immutable in ordinary service.
Do not use this path on a live system with connected writers, running matches,
pending settlement, background projections or replayable spools. Reconcile
older payloads and archive copies first. Verify there are no active ready
checks, moderation or billing holds, or unresolved retention obligations.

The operator sets the psql variable `include_history` to `on` only for an
explicitly reviewed played account. It does not enable the commit flag.
Rehearse on an isolated restore before operating on real records. Use a fresh
connection per operation, from the repository root, with both SQL files
present. Never run the history fragment by itself.

- The transaction takes exclusive locks on match, participant and projection
  tables without waiting. A busy lock, a changed guard, a mismatched participant,
  an incomplete verification or an active match aborts the transaction.
- Inside these locks a temporary trigger policy accepts exactly one deterministic
  substitution for the queued account. It rejects deletion of the match and
  edits to unrelated fields, including all rating changes. The original trigger
  is restored before commit. No additional runtime grants are needed.
- The allocation, checkpoint, settlement intent and final result lose the
  account link, nickname and personal avatar references for this seat. The
  non-identifying game statistics, character, team and outcome remain. The
  relational seat and revoked keys still reference a pseudonymous profile for
  integrity and revocation. Document retention of those links separately.
- The projection job repopulates the source marker from the updated result.
  Verify it catches up. Check that a remaining participant can read the match,
  sees Deleted player and keeps the same rating. Old recovery inputs containing
  an original nickname must never be replayed over the redacted receipts.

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

Archived ranked seasons, moderation cases, active sessions in a match, approved
submissions, connected creator services, billing records and missing active
devices require separate processing. Preserve other players' results and
ratings. Resolve erasure of historical names, raw receipts and associated
content under the applicable retention rules. This procedure cannot establish
that these cases have been fulfilled. Never mark completion early.

## Regression test

Run `python3 -B account-api/tests/account_deletion.py` with a local Docker
daemon and the existing postgres:16-alpine image. The test never takes a
database URL. It creates four temporary containers in succession with no
network, no published ports and no host mounts. It uses synthetic profiles,
the real SQL migrations and the exact receipt query from the API.
It also exercises an edited ten-seat result from the repository, the default
history hold, a malformed maintenance request, a missing step, rollback,
both guard policies and an unaffected account. Run the client and projector
against an isolated copy of the candidate before production rollout.
