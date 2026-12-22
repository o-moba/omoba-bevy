# Match results, profiles and friends

Career persistence began in `0.19.0-rc.6` and now supports the public allocator in
`0.22.0-rc.1`. PostgreSQL is the shared career database. Full simulation replays
remain deferred. See [public lobby operations and validation](public-mvp.md) for
multi-process deployment; the standalone setup below remains available.

## What players get

The post-game dashboard shows the winner, every match-time nickname, class and
avatar/skin, kills/deaths/assists, actual damage to heroes/structures/creeps,
damage received, last hits, final level, progression and rating changes. A
receipt remains accessible after scene teardown; play-again is an explicit action.
The profile shows permanent progression, rating, wins/losses and paginated history.
PC and phone use different dashboard layouts and input handling.

Friends have incoming/outgoing requests, accept/reject/cancel/remove actions,
friend profile inspection and online/in-game status. Share the full account ID
from the Friends panel; nicknames are Unicode and need not be unique. Lists are
bounded to 64 relationships per account. Presence expires after 30 seconds when
refreshes stop. Lists refresh on opening or Refresh; no push chat is implied.

Since `0.19.0-rc.7`, [match/team chat, reactions and bot practice](bot-practice-and-social.md)
are also available. Standalone practice receipts stay local and give no permanent
career credit. Casual PvP and vs Bots games allocated by the public lobby save
history and 50/25 win/loss XP, while leaving competitive rating unchanged; only
Ranked changes rating (see [Queues](#queues-ranked-casual-pvp-and-vs-bots)).
Party invitations, coordinated group matchmaking and voice are future work. Friends do not
bypass roster capacity, account reservations or matchmaking rules.

## Running a career-enabled beta

Use PostgreSQL 18 as the tested reference engine. Create a dedicated database and
supply `OMOBA_DATABASE_URL` to the trusted game server process. Do not put the
connection string in Git, client builds, screenshots or public distribution.
Since 0.20.0-rc.1, apply the versioned migration explicitly with the migration-owner
role before starting runtime services. Runtime connections perform no DDL and reject
unexpected schema versions. See [migration and transaction details](../career-store/migrations/postgres/README.md).

```sh
# Initialize once as the migration owner (or use the Account API migrate command).
OMOBA_DATABASE_URL="$MIGRATION_DATABASE_URL" cargo run -p server --bin migrate-career --locked
# Then use the restricted game-runtime role.
export OMOBA_DATABASE_URL="$GAME_RUNTIME_DATABASE_URL"
# Give each arena a persistent, separate outbox directory.
export OMOBA_CAREER_OUTBOX=/var/lib/omoba/arena-1/career-outbox
export OMOBA_MATCH_MODE=release
cargo run -p server --bin server --locked
```

`OMOBA_CAREER_OUTBOX` defaults to `.omoba/career-outbox` in the working directory.
Mount it on persistent storage. Finished receipts are written and synced here
before settlement and retried after a process restart. Do not clear it to resolve
a database error: pending match results may still need it.

Without `OMOBA_DATABASE_URL`, the old guest/development path is explicitly
unranked and does not claim database persistence. If a configured PostgreSQL is
unavailable, career authentication/start waits or reports an error; it does not
silently turn a rated roster into a guest game. The service does not provision a
production database, configure backups or deploy infrastructure itself.

## Actual runtime boundary

```mermaid
flowchart LR
  C[PC / phone client] -->|signed account requests| G[Trusted game server]
  C <-->|UDP gameplay| G
  G -->|bounded in-process channel| W[Career worker]
  W -->|bounded SQLx pool| P[(PostgreSQL)]
  W --> O[Durable local outbox]
```

Each trusted game process uses a modular career worker. The public lobby allocates
independent game processes that share PostgreSQL; the optional website Account API
is a separate service. Signature validation and simulation run at the game boundary;
all SQL and filesystem receipt writes run outside the simulation tick. The worker
uses a bounded pool and queue; lease renewal runs independently of long database
batches. Allocated match workers have one database connection each; lobby and
standalone game career pools allow up to four. Budget other services separately. Share the PostgreSQL database across trusted servers to share profiles,
history and friendships. Never grant arbitrary community servers access to the
official career database.

The existing [Account API](../account-api/README.md) serves portal history,
friendships and device management behind HTTPS. Game results still use the trusted
server's direct PostgreSQL adapter. Regional routing and a distributed queue owner
are outside this single-host public allocator.

## Identity and account authorization

The client creates a random Ed25519 device key once and saves it privately in the
platform application preferences directory. `OMOBA_CLIENT_CONFIG_DIR` overrides
that directory for isolated QA. The public key maps to a separate random account
ID in PostgreSQL; nickname, entity ID, reconnect token and UDP port are not the
account identity. Existing-key login preserves the saved nickname.

The server issues a short-lived challenge bound to its epoch, public key,
nickname and session. The client verifies that it requested this exact challenge.
Subsequent account operations sign the action, epoch, nonce and monotonic sequence.
Replayed or altered account requests cannot change a friendship or profile.
Historical names and loadouts are frozen in the match receipt. Private keys are
never included in packets, logs or the public friend code.

Device-key storage identifies an installation. The existing Account API supports
browser-authorized device enrollment/recovery; the native client does not export
its private key. Recovery requires a previously established authorized account
path. Corrupt local keys are preserved and reported rather than silently replacing
an account. Ekza avatar-library credentials remain separate from the game profile.
Account signatures provide authenticity; the existing UDP transport is not an
encrypted account API. TLS configuration for remote PostgreSQL remains an operator
responsibility.

## Match authority and durability

Accepted server damage receipts feed lifetime round totals, independently of
short-lived visual events. Typed actor identities prevent NPC IDs from being
credited as player kills. Disconnect retains the participant and its accumulated
totals; reconnect is bound to the authenticated profile and session.

A globally random result ID identifies the allocation. PostgreSQL enforces one
active allocation per account across processes. Release starts only after its
frozen allocation is durable. The first terminal winner freezes the result, and
later same-tick impacts cannot change it. Finalization stages immutable intent,
locks profiles in deterministic order, updates progress and ratings atomically,
then marks the receipt saved. Retries cannot double-credit; a conflicting receipt
is rejected. Saved acknowledgement includes refreshed profiles before requeue.

A 90-second owner lease and 10-second renewal distinguish a live match from a lost
server. Recovery only acts on expired owners. It finishes staged terminal intent,
or records an interrupted checkpoint with no ranked reward. Local terminal outbox
replay precedes the expired-allocation sweep. Public workers sweep only their
original server epoch; the public lobby does not perform a global sweep that could
interrupt another worker before its local outbox replays. An outage before a terminal receipt
reaches durable storage can still leave an interrupted match rather than a win;
a periodic checkpoint is not a replay or a zero-loss record of every simulation tick.

## Queues: Ranked, Casual PvP and vs Bots

The public lobby offers three queues (LR-08). Home and the party lobby show all
three; the searching, draft and loading screens name the queue with a
Rated/Unrated badge.

| Queue | Who plays | Bots | Rating | Progression XP |
| --- | --- | --- | --- | --- |
| **Ranked** | ten humans of one rated cohort | never | rated when the match is eligible | 150 win / 100 loss |
| **Casual PvP** | every human in the queue, whatever their rating or newcomer cohort | fill the empty seats once anyone has waited 30 s | never | 50 win / 25 loss (`public-casual-v1`, reason `casual_queue`) |
| **vs Bots** | one player or one party, at once | every other seat | never | 50 win / 25 loss (`public-casual-v1`, reason `allocated_bots`) |

`rated == (queue == Ranked) && eligibility`: ten humans in Casual PvP are unrated,
and the head count alone never makes a match rated. A rated cohort is one
newcomer bracket with at most 300 points between its lowest and highest rating.
The lobby's Ranked search, the career queue and the store's rated-start check use
the same policy family (`career-store/src/matchmaking.rs`: `fits_cohort`,
`same_cohort`, and their `_with` forms that take a `CohortAllowance`), so the
lobby never forms a Ranked roster the store rejects. A Ranked party whose
members are not one base cohort (for example a 1000 newcomer with a 1400 veteran)
is never seated in Ranked, whatever window its wait opens; its members are told
to play Casual PvP together.

### Ranked window at low population (LR-35)

Since 2026-11-05 the Ranked window widens with the wait of the oldest unit that
anchors a roster (`CohortAllowance::after_wait`): the base spread of 300 holds
for the first 2 minutes, then grows by 100 every minute (400 at 2 min, 500 at
3 min, 600 from 4 min on, never more); after 5 minutes newcomers and veterans
may share a roster. The searching screen's compatible count follows the
player's own window. The manifest records the window a Ranked roster was formed
with (`Manifest.cohort`, validated within the caps), and the store's rated-start
re-check accepts any roster within the maximum window (600 points, brackets
merged), so a roster whose ratings drifted beyond anything the lobby could have
formed is still refused. Parties stay one base cohort inside a widened roster.

### Before the match starts (LR-32 minimum)

A found match can still fall apart before it starts: a member cancels on the
searching screen or leaves the draft, a member never reaches the worker, the
worker fails. The lobby then returns every other human of that allocation to the
queue with their original place and queue age (`Lobby::requeue_parked`) and the
client searches again on its own with a notice; nobody is dropped to Home. The
member who cancelled is not re-queued; one who cancelled a found **Ranked**
match is refused for 60 s (`dodge_cooldown`, in memory). A member the worker
never saw (its last receipt lists `joined_sessions`) is not re-queued either:
their client, if alive, searches again. A worker nobody reached aborts 60 s after
boot instead of holding its arena for the 180 s join deadline, and the lobby kills
a worker that wrote no receipt within 20 s of spawning. A worker that died or was
killed before it ever reported is a broken worker, not a lost player: its humans
are told the allocation was cancelled rather than re-queued into the same failure.

A party member who cancels leaves the party's search; the others see
`party_member_left` for a moment and keep searching without them (the head count
drops until that member queues again, or for 10 minutes). A member who was
already searching another queue when the party launched is seated alone.

### Arena priority

When arenas are short, ready rosters take the next free arena by seated humans
first (a 5v5 before a bot-filled Casual roster before a solo vs Bots game), then
by age; with arenas free, vs Bots is still immediate. The lobby holds up to
`OMOBA_LOBBY_MAX_WAITING` queue entries (default 1024, at most 4096; `queue_full`
beyond, the client retries) and remembers at most 4096 recent requesters
(`lobby_busy` beyond, instead of silence).

### Low-population Ranked policy

Owner defaults O-1 to O-3 (`docs/plans/launch-readiness.md` §7), each one setting:

- **Ranked is available at launch** as humans-only 5v5: rated, never bot-filled,
  with the existing newcomer and rating cohorts. Bots are never rated.
- **The searching screen shows how many players search the queue**, every cohort
  included (`Waiting.searching`), next to the compatible count.
- **After 5 minutes** (`RANKED_CASUAL_OFFER`, `server/src/match_service.rs`) a
  Ranked search offers **Also search Casual PvP**. Taking it keeps the place in
  Ranked: a full Ranked roster still takes the player first. Otherwise the player
  joins Casual PvP, whose 30 s bot fill counts from the moment the offer was
  taken. A party searches Casual only once every member took the offer.
- **Casual PvP** (O-2) groups every human in the queue before bots fill the empty
  seats after 30 s (`CASUAL_BOT_FILL`). vs Bots stays a separate choice.
- **Ranked entry** (owner update2026-11-06, supersedes O-3): complete ten public
  matches, including approved Casual PvP/vs Bots. Linking VK is optional.
  `completed_public_matches` counts completed approved public receipts exactly
  once, excluding remakes, interruptions, custom/offline practice and the
  player's proved leave/AFK. A normal completed surrender counts. Core schema9
  backfills trusted receipts. The server checks fresh search progress and every
  new allocation under locks; existing allocated seats remain resumable. Home
  and queue refusals show the same progress. Full acceptance is tracked asC6.
- The widening Ranked window (LR-35) shipped on 2026-11-05 as described above;
  humans replacing bots in Casual (LR-36) is later work.

## Rating and matchmaking

The standalone career queue holds at most 128 waiting/reserved players per
arena; the public lobby's queue is bounded by `OMOBA_LOBBY_MAX_WAITING`. The
first 20 rated matches form a separate newcomer cohort; compatible rosters have
at most 300 MMR spread until the Ranked window widens with the wait (above). Equal teams are selected with balanced rating,
and the default full release roster is 5v5. An empty/insufficient population waits
honestly; it is not filled with mismatched veterans. On the public lobby these
cohorts apply to Ranked only; Casual PvP groups every cohort.

Rating starts at 1000 and stays within 0–5000. Team-average Elo uses K = 48
for each player's first 20 rated completions and K = 32 thereafter. The store
chooses K from the locked pre-settlement rated-match count: the 20th match still
uses 48, the 21st uses 32. Widened rosters may mix placement and established
players; each has their own K, so such a match need not be zero-sum. Each award
is rounded half away from zero and clamped independently at the rating bounds.
Stats, XP and combat performance do not enter the formula.
An eligible rated completion gives 150 permanent XP for a win and 100 for a loss;
profile level is 1 + XP / 1000. These are initial beta values, not a calibrated
competitive ranking model. Damage farming never directly increases MMR.

Only authenticated full release rosters on the approved actual default map/ruleset
are eligible; on the public lobby only a Ranked allocation runs release rules.
Development, QA, custom tuning, guests, abandoned and interrupted
rounds are explicitly unranked. Approved public `public-casual-v1` games (Casual
PvP and vs Bots) award 50 XP for a win and 25 for a loss, with unchanged rating
and rated-match count.
Only authenticated humans receive that progression; bots never own career profiles.
Development, custom-map, standalone practice and interrupted/abandoned games grant
no public progression XP. The server itself ends a running match as interrupted when
no human has been active for the 180 s reclaim window plus 30 s, or when an explicit
operator limit (`OMOBA_MATCH_MAX_DURATION_SECS`, unset by default) expires.
Other saved unrated results can retain history and
participation counters without ranked rewards. The system does not claim bot
detection or smurf prevention.

## Verification and scale limits

Real PostgreSQL tests cover concurrent registration/settlement, immutable receipts,
rollback, reopen, ownership fencing, interrupted recovery, active-account uniqueness,
history privacy and friendship direction/idempotence. Signed UDP integration drives
actual queue admission, allocation acknowledgement, combat victory and saved history.
Native renderer QA captures desktop and phone layouts with an explicitly labeled
synthetic fixture; it does not substitute for physical iOS/Android testing.

Each game worker still hosts one arena; the public coordinator owns the queue and
allocates multiple isolated workers with a configured capacity. Local 100-client
checks and the expensive one-human/nine-bot mode require measured evidence; the
configuration limit alone proves no capacity. Thousands of concurrent players,
global queue ownership, regional latency routing,
production failover/restore, rate calibration and physical-device acceptance need
separate load and release validation. PostgreSQL provides the transaction foundation;
its presence alone is not evidence of that operational capacity.

Useful primary references: [SQLx pools](https://docs.rs/sqlx/0.8.6/sqlx/struct.Pool.html),
[PostgreSQL locking](https://www.postgresql.org/docs/current/explicit-locking.html),
[backup/PITR](https://www.postgresql.org/docs/current/continuous-archiving.html),
[Ed25519 verification](https://docs.rs/ed25519-dalek/2.2.0/ed25519_dalek/struct.VerifyingKey.html).
