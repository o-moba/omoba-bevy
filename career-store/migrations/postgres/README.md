# PostgreSQL career adapter

`career_store.rs` uses these PostgreSQL migrations with SQLx dynamic queries. It
does not use the older SQLite prototype. `connect` applies career schema versions
1–14 transactionally under a migration advisory lock, upgrades supported earlier
versions, and rejects unknown versions. Since 0.20.0-rc.1, use `migrate-career` (or Account API `migrate`)
explicitly as the migration owner. The game worker uses `connect_runtime` and
requires no DDL permissions; startup rejects missing/unknown versions. See
[portal roles and grants](../../../account-api/README.md). Use a dedicated
database/schema; no extension is needed. Version 2 requires PostgreSQL built with
ICU and the `"und-x-icu"` collation for Unicode case-insensitive player handles.
CareerStore runtime SQLx pools are bounded to one connection when
`OMOBA_SERVER_ROLE=match`, and four connections for lobby/standalone game roles.
They configure statement and lock timeouts plus `synchronous_commit = on`.
The optional Account API pool and administrative connections need their own budget. Infrastructure backups,
replication, credentials, TLS policy and disaster recovery remain deployment work.

Schema 14 records the migration binary's account market. Use the binary for the
existing database's market when upgrading. Runtime roles can read the marker
and a process using a different market cannot open the store.

## Current ready-receipt maintenance (schema13)

Apply013_ready_retention.sql and the paired runtime grants before the new binary.
Runtime requires all13 versions; a schema12 binary is not a compatible rollback.
The migration adds partial deadline/closed-time indexes and a narrow owner-pinned
`career_prune_closed_ready(1..128)` function. PUBLIC/portal cannot execute it; the
game may execute the fixed policy but receives no DELETE grant on consent tables.
It removes only cancelled/expired/consumed receipts older than7 days, with neither
ready claims nor an unfinished SQL match. Members cascade; queue-dodge event
identity/history, profile totals and immutable allocations/results remain intact.

`maintain_ready` first reconciles at most128 expired active checks using the normal
sorted profile/check locks. A healthy missed-answer deadline charges only absent
answers, exactly once. Failed ownership/unpublished/handoff faults cancel without
a dodge. Busy profile locks defer after50ms; per-statement maintenance work is
limited to500ms. Fresh closure starts a new7-day retention window.

Lobby/standalone runtime schedules32 checks per minute in one async background
task after a300-second reconnect warmup, with a5-second overall deadline and
skipped missed intervals. Match-worker processes do not schedule it. Existing
immutable SQL admission remains the authority for Resume even after consent
cleanup; absent consent cannot admit an unknown public allocation. Do not reuse
random check identities for a later roster. Terminal ready-update retries after
cleanup return closed, never approval. This policy does not delete local recovery
spools or discipline deduplication receipts. Monitor pre-persistence and SQL-ready
availability separately. No RU migration or grant application is implied by these
repository changes; current-schema recovery and the reviewed rollout stay gates.

`matchmaking_available` is a read-only authenticated preflight of the current
schema, writable primary and runtime privileges on the ready/discipline/admission
tables and prune function. It returns an anonymous boolean, not database error
details. Actual game-role/portal-role, read-only connection and lost-version cases
are tested. This does not replace transaction ACKs, validate every business rule,
or certify performance under load. The career worker samples it asynchronously
and publishes operational health alongside pre-persistence backlog counts; see
the RU kit's monitoring contract. No schema or permission addition beyond13.

## Accounts, profiles and friends

The trusted worker must verify device signatures before calling `authenticate`
or account operations. PostgreSQL maps each public key to a separately generated,
immutable 64-character random profile ID. Repeated/concurrent authentication keeps
the existing nickname; only explicit authorized `rename` changes it. This mapping
supports the device-key table introduced by schema version 3. Browser-authorized
device enrollment/recovery is provided by the separate Account API; the persistence
adapter does not itself approve new devices or export private device keys.

Friends use one canonical unordered pair of profile IDs. A reverse pending
request never accepts itself; only the recipient may accept or reject. Requests,
acceptances and removals are idempotent for the same relationship state. The
worker must reject replays of old signed action sequences so an old removal
cannot act on a later recreated friendship. Self requests are forbidden, profiles
must exist, and each account has at most 64 friends plus pending requests.
Mutation transactions lock both profiles in sorted ID order. Authenticated exact `nickname#1234` lookup returns only the immutable ID and
current name, allowing invitations even when partial discovery is disabled.
Friend operations use that resolved ID. See [player handles](../../../docs/player-handles.md). Full profile lookup permits self, accepted friends,
and incoming/outgoing friend-request contacts, matching the profile data already
included in those lists. Removing, rejecting or canceling the relationship revokes
that access. Match detail still requires actual participant membership.

Presence lives in PostgreSQL and expires after 30 seconds without refresh.
`touch_presences` requires that each supplied result ID matches that profile's
live allocation owned by this worker. Friends are Playing only while a presence refresh and live active
assignment both exist; an expired presence is Offline. A restart does not fabricate
Online status from stored friendships. The worker uses `touch_presences` for
up to 512 refreshes in one atomic SQL statement. Duplicate account refreshes are
coalesced; a missing profile or foreign allocation rejects the whole batch.

## Admission limits and retention (schema 4, LR-16)

`authenticate_from(public_key, nickname, source, limits)` is the game's sign-in: a
known key signs in as with `authenticate`; an unknown key gets a profile only while
`source` (the server passes one IP: an IPv4 address or an IPv6 /64) created fewer than
`limits.per_source` profiles in the last 24 hours and everyone fewer than
`limits.total`. The check and its counter row (`career_profile_admissions`) are written
in the sign-in transaction under `pg_advisory_xact_lock(721946004)`, so concurrent new
keys never both take the last place. A refusal returns `NEW_PROFILE_LIMIT_ERROR` or
`NEW_PROFILES_PAUSED_ERROR` and creates nothing. Rows hold
`sha256(salt || source)` with the random salt of `career_admission_salt`, never the
address. `authenticate` (Account API, tests, fixtures) has no limit.

`prune_unplayed_profiles(min_age_days, max_profiles)` deletes admission rows older
than 48 hours and calls `career_prune_unplayed_profiles`. That SECURITY DEFINER
function (owner rights, `search_path` pinned to the migration's schemas plus
`pg_temp`, no PUBLIC execute) deletes at most `max_profiles` (1–500) profiles whose
only key is unrevoked and older than `min_age_days` (≥ 7), with no match, XP, friend
or live presence, under the key's sign-in lock. A profile that any other row still
references (portal sessions, settings, sign-in links, Supporter grants) fails its
foreign key and is kept. The key row goes with the profile, so the device signs in to
a fresh profile. The game role may execute it but still cannot delete a key itself.

## Moderation (schema 5, LR-15)

`career_sanctions` holds one row per sanction: `profile_id`, `kind` (`chat_mute`,
`matchmaking_ban`, `ranked_ban`, `account_ban`, `name_reset`), `reason`, `created_at`,
`created_by`, `expires_at` (NULL: until lifted) and, once lifted early, `lifted_at`,
`lifted_by` and `lift_reason`. A sanction is active while it is neither lifted nor
expired. `CareerStore::add_sanction` and `lift_sanction` write one
`career_moderation_events` row in the same transaction (actor, action, profile,
sanction, JSON detail with kind, reason, end and, for a name reset, the old and the
new name). That audit table has no foreign key (the record outlives the profile); its
trigger refuses every UPDATE and deleting a row younger than a year. A `name_reset`
renames the profile to `Player#NNNN` with a free tag in the same transaction, and
`rename` refuses with `NAME_LOCKED_ERROR` while it is active. `career_chat_switch` is
one row, the database-wide chat switch (`set_chat`, audited as `chat_switched`).

Game servers read with `access(public_key, profile_id)` (key active, current name and
active sanctions in one query, at every 10-second access refresh),
`active_sanctions` (sign-in) and `chat_enabled` (polled every 5 s). A sanction's
foreign key keeps its profile from `career_prune_unplayed_profiles`. Operators use the
`omoba-account-api sanction|rename|player|chat` commands (`RUNBOOK.md` › Moderation),
which also run with the portal role.

## Allocation and result lifecycle

`CareerBackend::new_result_id` allocates a globally random identifier. Numeric server epoch and
round ID remain full-range decimal `u64` metadata; they are intentionally not
globally unique, since independent hosts can have identical clock/round values.
Retries must reuse the same result ID and immutable allocation identity.

Call `start` and wait for durable acknowledgment before Running. It freezes
profile/player/team/name/loadout identity, ruleset, map and start time, and reserves
each authenticated profile uniquely until settlement. Legacy non-public unrated
allocations allow append-only late participants through `checkpoint` or `stage`;
existing identities cannot change or disappear. Rated and `public-casual-v1`
allocations both have an exact frozen roster.
Unique seat numbers from 0 to 31 bound each roster without a concurrent COUNT race.

`checkpoint` saves current statistics without rewards. Older-duration retries
cannot overwrite newer checkpoints. `stage` durably freezes terminal intent in a
separate transaction; `settle` calls it before crediting profiles. In settlement,
the match row is locked, then affected profile rows are locked in sorted profile-ID
order. Every profile update and the immutable finalized result commit together.
Identical retries return the existing receipt; conflicting identities, outcomes
or statistics fail. Deadlock/serialization failures retry the entire transaction
up to three times; other errors retain pending work for the worker to retry.
`saved` is exposed only after successful commit or reading an already committed
receipt. Foreign keys, immutable-result triggers and participant guards provide
additional defenses; they do not replace worker authorization.

The worker owns human/release/configuration eligibility. The adapter additionally
requires the `verdant-default-v1` ruleset, equal authenticated teams and no unrated
reason for rated play. Before a new rated allocation commits, its locked current
profiles must share newcomer status and have a full-roster rating spread at most
300. A stale queue selection is rejected without reserving seats; the worker must
refresh profiles before a new attempt. This final check does not recompute team
assignment from changed ratings. Elo uses the common K=32 policy with per-player 0–5000 clamps.
Rated completed matches grant 150 XP for a win or 100 for a loss. Approved public
casual completions grant 50/25 win/loss XP without any Elo/rated-match change.
The adapter requires `public-casual-v1`, reason `allocated_bots`, default map metadata,
ten balanced seats, at least one human and one bot, authenticated human profiles,
and no profile identities on bots. Runtime additionally verifies actual map and
gameplay modifiers before selecting this policy. Other unrated modes grant no XP.
Every persisted authenticated participation increments matches played;
completed outcomes count a win/loss even when unrated. Interrupted/abandoned
outcomes grant no rating, win/loss or XP. Guests have no profile credit. Match-time
names and loadouts remain unchanged after later profile renames.

## Ownership, recovery and pagination

Each connected worker has a unique process owner token. Call `heartbeat` every
10 seconds to renew its 90-second leases. Heartbeats never revive expired leases
or renew another owner. `adopt_expired` explicitly takes only expired unfinished
allocations and increments generation; a still-live different owner is rejected.
Old owners then fail checkpoint and settlement ownership checks.

On worker restart, replay its durable local outbox before sweeping expired games.
If an old lease is still live, wait for expiry before adopting its unfinished
allocation. `ensure_allocation` reconciles either preserved original Start metadata
or a compatible checkpoint roster (append-only only for legacy non-public unrated
games), creates a missing allocation, or
adopts an expired one under lock. It never compares checkpoint statistics or
rewrites a settled result; subsequent `stage` still checks immutable terminal
intent. Preserve original Start metadata when coalescing the local spool so a
terminal receipt can recover even if the initial allocation write failed.
`recover_expired` processes at most 32 expired allocations per call,
rechecking ownership under row lock. Public workers call the epoch-filtered
`recover_expired_for_epoch` using their original worker epoch, including after a
recovery-only process restart. The public lobby never runs the global sweep;
standalone servers retain the legacy global recovery method. Persisted terminal intents are settled as
recorded; live checkpoints become Interrupted with database-derived end time and
no ranked rewards. It never interrupts a live remote owner. If a sweep settles an
allocation Interrupted before an unstaged local victory is replayed, that immutable
result cannot be rewritten. The worker's durable spool/order is therefore part of
the recovery contract. Statistics checkpoints do not resume full gameplay.

History uses participant membership and descending immutable BIGINT sequence with
an exclusive `before` cursor, fetching 11 rows to return pages of 10. Sequence
allocation is not completion/commit order. Refresh the first page to discover new
results or an older allocation finalized after pagination passed its sequence;
this is not a frozen multi-page snapshot.

Real integration tests are in `career_store_tests.rs`, ignored by default. Set
`OMOBA_TEST_DATABASE_URL` to a dedicated PostgreSQL test database and run
`cargo test -p omoba-career-store -- --ignored`, or `make test-postgres` to
prepare the database (migrations, runtime roles) and run every PostgreSQL-backed
test in career-store, account-api and server, as the `postgres` CI job does.
Each career-store test creates its own schema
and removes that schema after success. No SQLite or mock adapter substitutes for
these checks; database availability, actual run results and deployment durability
must be reported separately.

## Rating ladder (schema 6, LR-47)

`006_rating_ladder.sql` adds the partial index `career_profiles_ladder`
(`rating DESC, rated_matches DESC, profile_id` where `rated_matches >= 20`) that
the Account API's `GET /v1/leaderboard` reads. No table or grant changes: the
portal role already has `SELECT` on `career_profiles`.

## Ranked seasons (schema10)

The initial window is90 days, with unchanged rating, lifetime career and public
eligibility and zero seasonal placements. Profile window snapshots are FK-checked;
registration is stamped by a narrow owner trigger pinned to its owning schema
before `pg_temp`, with PUBLIC execution revoked. Runtime roles need metadata
reads and the game needs INSERT/SELECT on immutable allocation mappings. Only the
operator can close, archive/reset or consume the season sequence. Apply the
reviewed schema10 grants together with the paired runtime; the repository role patch
was owner-approved; production application remains a separate action.

`ranked-season show` is read-only. The explicit close command requires expected
identity, `--apply`, a separate authorized operator connection, an expired window
and no unsettled original Ranked intent. Drain all hosts/reservations first and
refresh lobby caches afterward. The database operation archives/badges/resets and
opens a new window atomically; retry returns its original receipt. See the
[season plan](../../../docs/plans/ranked-seasons-2026-11-06.md). Source/runtime
requires schema10; old workers must drain before migration, and an old schema9
binary is not a compatible rollback afterward. No production change is implied
by the local test fixtures.


## Queue discipline foundation (schema11)

011_queue_discipline.sql adds immutable-by-API event receipts and separate
per-profile queue penalties. They do not alter played-match abandon penalties,
rating, XP, public counts, season state or history. The trusted server API records
a stable32-hex event/profile/original observation exactly once under the same
profile-row locks used by match admission. Duplicate deliveries cannot increment
or extend a penalty; conflicting identities/times fail. Preserve60/300/900/3600s
escalation and reset after24h without a new dodge. Old deliveries do not restart
expired cooldowns; small future clock drift is bounded/clamped to database time.

New runtime source requires schema11. Existing schema10 binaries are not a
compatible rollback after that migration. Apply only through the separately
approved operator rollout after the complete feature is integrated. The local
proof runs actual source and69 store tests on the task-owned PG18.6 fixture.

Runtime role grants and lobby access/event/outbox/start wiring are not added in
this foundation. The cross-host loophole therefore remains open. Shared ready
ownership/deadline fences, legacy local-floor reconciliation, signed two-lobby
fault scenarios, standard full CI/PG16 and schema11 backup/recovery remain
release requirements. [Proof and limits](../../../docs/evidence/queue-discipline-store-2026-11-07/README.md).

Legacy matchmaking penalty rollout: schema12's existing queue-penalty tables also
accept trusted aggregate lower bounds; no new schema or grant is needed. New
lobbies retain their persisted `dodge-penalties.json` sources and wait for known
event delivery plus exact aggregate SQL ACKs before new admission. Import every
old host's authoritative snapshot before opening global queue traffic. Do not
translate old counters into invented event IDs or add overlapping counters;
maximum floors preserve the known minimum while typed event IDs remain exact.
See [the verified runtime/import scope](../../../docs/evidence/legacy-penalty-floors-2026-11-07/README.md).
