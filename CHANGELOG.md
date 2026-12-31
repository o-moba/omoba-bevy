# Changelog

All notable changes are recorded here. The canonical version is
`[workspace.package].version` in `Cargo.toml`.

## [Unreleased]

- Start a local bot match from the Ekza Space portal wearing your Space
  avatar. Changing class still changes your abilities. All other players
  keep their class models. Standalone practice is unchanged.

- Warrior's basic attack, Guard Bash, Heroic Strike and Rampage now resolve
  at melee contact in Classic and Shard Causeway. The equipped blade leaves
  a short trail through the swing, impacts follow confirmed hits, and Battle
  Rally shows and sounds the HP actually restored.

- Rotate the 3D Shard Causeway minimap with the gameplay camera. The
  bridge, markers, and routes turn together inside the square frame.

- Tune the 3D Shard Causeway camera from the pause menu. Choose the
  Classic or Bridge preset, then adjust pitch, rotation, field of view,
  and distance. Camera settings carry over to later matches.

- Lower the Shard Causeway 3D camera angle and tighten its perspective to
  bring the stone arches into view at the crossing.

- Cross a deep, crystal-lit chasm in Shard Causeway 3×3. The new bridge
  spans three stone arches with amber lanterns, carved railings, and a
  gold-inlaid timber deck.

- Orient the 3D match camera from each team's own nexus. The upper side gets
  the same framing with a 180-degree turn, putting Dragon lane above mid.

- Draft heroes one seat at a time in Ranked. Teams alternate with a 20-second
  timer per pick, and a confirmed hero is taken for the whole match. After the
  last pick, the allied 3D lineup gives players 15 seconds to customize their
  own hero before loading.

- Choose heroes in 3D Offline Practice using named portraits and role filters.
  Inspect the selected hero in a larger live preview with skin controls
  directly underneath.

- Play local Shard Causeway 3×3 from Home with all 17 heroes, five bots, and a
  single bridge lane. Bot fill accounts for the player's role so both teams
  have a support. Warrior strikes in melee, Ranger draws and fires arrows,
  and Cleric shows healing and shields on the allies who receive them.
  Destroy the enemy tower to expose its nexus. Rematches stay on the bridge.

- Add desktop icons for Recall (B), Dash (G) and Haste (D). Dash follows the
  direction of movement or the hero's facing while standing still.

- Fix an Android startup crash on Mali GPUs. Save the device key in private
  storage and open the regional VK ID authorization page in the system browser.

- Ship an original Set 01 default avatar for each of the 17 hero classes.
  Hero selection scrolls classes and avatars independently. Eligible Ekza
  skins appear in hero selection and draft after sign-in from the account UI.

- Save weapon skins per hero class. Normal matches use the class loadout when
  an older client requests empty hands. Combat Test still supports empty hands.

- Start the transition from running to standing as soon as 3D heroes stop
  moving. An active move order no longer keeps a blocked hero running in place.

- Fill bot teams with different hero classes across the arena. In Ranked,
  confirming a class reserves it for the entire match draft.

- Require exact model approval for each hero when equipping a handheld. Filter
  the Collection and draft by the selected hero and enforce the same rules on
  the server, including reconnects. Pin packaged weapons by SHA-256 and keep
  the three approved Wildspark sets available in both firing modes.

- Support the RU dev lobby and match worker on dedicated ports of the Russian game host. Android RU dev packages use their own regional service endpoints.

- Recognize Ubuntu's standard `/etc/os-release` → `/usr/lib/os-release` symlink
  during RU host preflight while continuing to refuse arbitrary configuration
  symlinks. Two focused tests and all 76 RU host tooling tests pass; this changes
  deployment detection only, not gameplay, server configuration or release gates.

- Upgrade the workspace and pinned Ekza Bevy SDK to exactly Bevy 0.20.1
  (`=0.20.1` in every manifest) with Rust 1.97.1. Migrate mesh AABB accessors, keep the existing Linux cpal
  recovery patch, and preserve the client/server network protocol and gameplay
  contracts. Desktop, Android, browser and server checks run through the normal
  CI gates. Fix taps escaping one-axis scroll clips and restore accessible
  button labels. Use Bevy picking for practice buttons in the browser and
  reduce redundant HUD, transform, particle and minimap fog updates.

- Externalize bulky Ranked evidence without deleting the local proof: a private
  draft asset in `o-moba/omoba-bevy-archive` preserves all 1,321 evidence files
  from `dad1e4f6` (59,321,682 bytes; SHA-256
  `5f163c6d8bb3acc97f13cbe028116a1881950017cba790896137b70d86c5cea8`).
  Remove 1,059 payloads from the Git index while retaining 265 concise reports,
  verifiers, manifests and small summaries. Add a hash-checked restore helper and
  an index policy with 4 passing tests; all 18 retained verifiers pass in normal
  and `python3 -S` modes (36/36), and tracked evidence additions fall by about
  91%. With project Python 3.13, the 697-test scripts suite still has one local
  UI-handoff manifest mismatch and 8 skips; no baseline was run, so this is not
  recorded as a pre-existing failure or a green full suite. The migration is
  staged locally and does not change RU NO SHIP or any external release gate.

- Confirm final continuation candidate `a7cd574b` on its own workflows: CI
  43016841080 passes all seven jobs and Release 43016841500 passes macOS, Windows,
  Linux and Android. Keep independent human review, isolated RU capacity/uplink,
  WAN/fault/recovery, physical devices and exact-package acceptance open; RU remains
  NO SHIP and no merge, deployment or rollout is authorized by these checks.

- Keep Lobby roster identities distinguishable beside the kick action: the public
  `#NNNN` tag is separate from the elided long nickname and cannot shrink away.
  The RU Mobile 852×393 capture visually accepts visible `#1000`…`#1002`; QA state
  retains exact tags through `#1004`, with the lower two outside the scroll
  viewport. Pin native source/binary to `f8f68c3d` from Release 43010114221 and
  archive 19 matching sources, 20 valid label geometries and a standard-library
  verifier that passes normally and with `python3 -S`.

- Close the clean-seed leaderboard review finding with accepted run 43012620207:
  a fresh PostgreSQL 18-alpine service runs the current `seed-local-portal`
  executable and strengthened browser test without manual SQL. The retained pack
  independently proves 257 unit PASS / 0 FAIL / 3 expected skips, typecheck,
  production RU build, ordered ratings 1031/985 and visible `Калибровка 1/20`, plus
  own rank, opt-out and 390 px overflow. Rejected earlier workflow attempts and
  their causes remain documented. This synthetic loopback result does not close
  physical-device, WAN, RU-host, recovery or shipment gates.

- Accept exact-source RU Mobile UI-2/UI-3 offscreen captures at 852×393.
  Compatibility passes on `19c2616d`; its rejected widest-name Draft/Lobby
  captures remain archived. On `5f314981`, stable nameplate width and fitted,
  clipped roster labels keep all five Draft/Lobby prefixes and ellipses inside
  their panels. The capture gate now rejects ellipsis-only labels and geometry
  overflow. CI 42802254350 passes 7/7 and Release 42802254459 passes 4/4.
  A standalone verifier recomputes three accepted captures, 41 label geometries
  and two rejected captures in normal and `python -S` modes. This is synthetic
  offscreen evidence, not physical C3/Vulkan/keep-awake/resume/haptics proof;
  the later docs SHA still needs its own complete runs.

- Make the standard-map Ranked victory rehearsal focus unprotected structures
  through the existing loopback-only signed AI policy instead of waiting for a
  potentially indefinite lane stalemate. No custom map, server-rule or rated
  settlement change is introduced; the report distinguishes this AI policy from
  a map override. CI run 42765496399 exposed the need for it: all ten clients
  stayed connected until the authoritative 2700 s duration cap, while the prior
  identical-code rehearsal won in 413.307 s. Twenty Python harness tests pass.
  On `778da741`, CI 42777841623 passes 7/7 and Release 42777841887 passes 4/4:
  the live standard-map rehearsal completes with Green winning in 118.213 s, one
  saved rated result for ten active profiles and no map override. This closes the
  observed CI failure; it does not close the separate RU-host and release gates.

- Archive a hash-pinned ARM64 Docker capacity rehearsal on a 4 CPU / 4 GiB cgroup.
  All four 30 s workload controls pass; Casual 600/60 sustains the unchanged input
  gate for 300 s, 700/70 is snapshot-degraded and 800/80 fails at 13.9668–17.1602
  sends/s with 707 signed sequence gaps and zero restarts in retained worker logs.
  Two 500/50 long scenarios end in natural victories, not continuous-Running PASSes.
  A standard-library verifier recomputes 458 payloads, 30 cgroup summaries and ten
  selected runs from 43 archived sources in normal and `python -S` modes. Keep #13
  and RU x86_64-host/uplink/WAN/SLA acceptance open; production limits are unchanged.

- Strengthen the leaderboard browser regression: require multiple distinct ratings,
  exact API/DOM ordering and mandatory visible seasonal placement. Add a third
  synthetic fixture and remove the projection-counter race. Fresh loopback passes
  with ratings 1351/900 and `Калибровка 1/20`; 257 unit tests / 3 skips and typecheck
  pass. Make every applicable S1–S12 row, including S9 reboot, release-blocking.

- Refresh the RU release TODO against game `550d2827` and portal `ff8f501`.
  Record the green game workflows, verified historical archives, remaining
  leaderboard test coverage and S9 checklist ambiguity. Specify the evidence
  required for isolated host capacity, WAN, recovery, devices and release.

- Repair the current portal fixtures: synthetic browser profiles now satisfy the
  existing ten-public-completion Ranked admission fixture before real settlement,
  and the leaderboard browser test checks current-season placement counts/copy.
  On game `5cd10d83` and portal `ff8f501`, RU production Next plus real loopback
  Account API/PostgreSQL passes7 signed-directory checks and5 leaderboard/privacy
  groups;257 unit tests and typecheck also pass. Archive exact source/binary hashes
  and limits. Physical-device,WAN,RU-host,trust provisioning and release gates stay open.

- Record the current RU release decision as NO SHIP with a dated S1–S12/P1–P9
  readiness matrix. Separate successful PR packaging and loopback evidence from
  versioned RU packages,host/publication/device acceptance,human review,isolated
  sustained capacity/uplink,WAN/trust,independent recovery and C2/C4 decisions.
  Update the current handoff without changing production or the62/5/1 finding count.

- Verify exact Release `73651bc6` binaries on the shared Linux dev VPS for
  three instrumented30s workloads:10vsBots/10arenas,10Ranked/1arena and
  30mixed/12arenas all PASS with19.9941–19.9991 sends/s,exact rosters and0
  signed sequence gaps/restarts. Release42657406745 succeeds on all four
  platforms and supplies the matching bots/Ranked fixture. Archive a19-source,
  133-payload-file recomputing packet and final cleanup. Mixed summed process
  RSS peaks at549.64MiB (not PSS/cgroup usage), so the historical500MiB RU
  setting remains unvalidated; isolated RU-host/uplink/sustained gates stay open.

- Generalize the native loopback capacity runner beyond Casual: add explicit
  Casual, Ranked, vs Bots and equal-shard mixed workloads; account for one arena
  per Casual/Ranked shard but ten per ten-client vs Bots shard; validate exact
  rosters, manifests, worker ports and signed-human metric endpoints. Ranked and
  mixed require disclosed synthetic prior Casual receipts in disposable
  `omoba_test`, never an organic-eligibility or settlement claim. Package the
  matching Release qualification helper with `linux-capacity-bots`. All 19
  capacity,72 Release and14 rehearsal tests pass. Small live15s loopback smoke
  runs pass for10vsBots/10arenas,10Ranked/1arena and30mixed/12arenas with exact
  rosters,healthy workers and0 sequence gaps/restarts. Archive19-source selected
  evidence with a standalone recomputing verifier. Sustained actual/identical
  RU-host and uplink acceptance have not run; #13 remains open.

- Pin the archived 1000-client server-load verifier to a complete 15-file
  historical source snapshot, including `public_bots_rehearsal.py`; remove every
  current-checkout import and source-hash fallback. Normal recomputation and a
  sandbox with every current source replaced and both Python helpers raising on
  import pass for the complete 10/30 s and 1000/120 s evidence.

- Extend the native capacity runner to15–300s with13/13 Python tests PASS and
  archive two300-second60-client/six-arena Linux runs. Uninstrumented PASS sustains
  19.5349–19.6209 sends/s; instrumented FAIL is retained at19.4589–19.5355/s.
  Reconstruct356001 gameplay transforms and0 sequence gaps/restarts from the
  rejected run's worker logs. One A/B does not identify metrics as the cause:
  server CPU is72.27% versus72.46% without them. Verify20 selected files,exact
  sources/artifacts,population,input/wire/resources and metric absence. Keep
  actual/identical RU host,vs Bots/mixed,uplink,WAN and SLA acceptance open;
  production configuration is unchanged.

- Measure native Linux capacity in independent signed20Hz Casual shards on the
  shared2-vCPU dev VPS.40/4arenas and60/6arenas pass120s;60 clients send
  19.733–19.802/s with0 sequence gaps,72.77% server CPU and297.70MiB peak RSS.
  Retain80/8arenas FAIL at15.963–16.599/s with7 gaps. Identify the older
  single-process Node receive gate as a generator artifact through A/B and native
  controls. Archive43 selected files with exact source/binary binding and a
  recomputing verifier. Mark the old16MiB/arena RU formula unvalidated; do not
  change the16-arena unit,nftables or production settings. Long soak,real/
  identical RU host,vs Bots/mixed,uplink,WAN and SLA acceptance remain open.

- Add opt-in per-worker signed-dispatch, gameplay Transform, complete snapshot
  send and world-broadcast histograms. The capacity runner now rejects missing/
  malformed metrics and sequence gaps/restarts. Instrumented loopback1000/120s
  PASS:19.834–20.000 sends/s per peer,2712856 gameplay transforms,0 gaps/restarts,
  34.868ms mean latest-transform age at snapshot and73.596ms mean broadcast gap.
  Archive observation-time metric lines with a recomputing verifier; retain the
  exact per-command-ACK/WAN/RU/SLA limits.562 server and12 Python tests PASS.

- Move Release macOS packages from the retired `macos-14` GitHub runner to
  `macos-15`; the old label cancelled jobs before checkout. Keep Apple-silicon
  packaging unchanged and require a fresh PR package build. Pin the portal's
  ranked Next+Chrome harnesses to the RU market: typecheck,257 unit PASS/3
  expected skips,RU/global builds and13 browser checks pass on portal `37e705c`.

- Buffer each complete native BOT_SAMPLE line before stdout, preserving exact
  JSON/escaping and partial-write/error behavior. Reproduced streamed telemetry
  stalls (64.48ms mean) no longer prevent the measured20Hz input profile:1000
  signed AI peers/100 Casual arenas sustain120s, each19.711–20.001 transforms/s
  within the unchanged gate. Add prepare/sign/encode/send and telemetry timing;
  retain original rejected diagnostics and open latency/WAN/RU/release gates.


- Preserve actual nonblocking20Hz full-population rejections and add bounded
  producer wall/send-gap histograms with soak-only baseline differences. Separate
  receive, session and navigation timing; record rare loop stalls without
  attributing them to packet loss or claiming RU/SLA acceptance. Reject occupied
  local ports clearly before SQL/process startup.38 harness/4 UDP/25 Python and
  4 strict Clippy checks pass; all owned fixtures/processes are cleaned up.


- Add measured signed movement input to loopback native capacity probes, with
  cached Running snapshots, truthful send counters and a strict per-peer20Hz
  gate. Preserve a rejected1000-client120s attempt (18.16–19.30Hz), then prepare
  bounded nonblocking polling with library/real-UDP/Python/CLI/Clippy checks.
  The new live repetition has not run. Save a complete next-agent checkpoint,
  all six open PRs and existing decisions/remaining UI/physical/WAN/RU gates.


- Verify current signed1000-peer/100-arena Casual population for120s using an
  explicit coherent opt1 headless graph and restricted PG18.6/schema13/11 roles:
  zero observed auth resets, healthy final workers and complete owned cleanup.
  Preserve actual12.73Hz received cadence/CPU/egress and keep20Hz input, latency,
  real RU and release gates open. Clarify that shared bootstrap sequence gaps
  are not packet-loss measurements. No production source/configuration changes.

- Fix native AI probe receive deadlines: an idle20ms poll no longer blocks for
  the fixed200ms socket timeout. Fence public Career replies by current epoch
  and sequence, matching the native game client; retain genuine auth-loss
  recovery and anonymous stale/reset counters. Two subsequent1000-client runs
  remain rejected before soak; preserve pre-teardown worker/exit observations
  and keep capacity open. No production gameplay/auth/schema/timer changes.

- Add per-peer producer-tick diagnostics to signed native load probes, retain
  soak baselines and pre-cleanup owned-process exit codes. Current10/100-client
  controls pass; a new1000-client attempt fails before all-Running acceptance,
  so capacity remains open. Preserve exact compressed reports and rejection;
  no production gameplay, authority, dependency or RU configuration changes.
  Fix test cleanup so a denied group signal cannot skip other owned children;
  preserve an explicit incomplete-cleanup error after bounded cleanup attempts.

- Prove real terminal-file replay through a physically restored PG16 database:
  SIGTERM with SQL offline leaves an fsynced receipt absent from source SQL;
  automatic recovery preserves its complete payload with only saved becoming
  true. A second public worker redelivers identical bytes with one played credit,
  no Elo/XP and ordinary recovery deadlines before new assignment. All22 isolated
  stages PASS; no production binary, dependency or RU setting changes.

- Verify the same raised-limit/current-worker physical restore path on PG16.15:
 22 stages PASS, same authenticated Resume/adoption and221.63s crash recovery
 with one Interrupted credit and no Elo/XP. Wait for actual writable promotion
 after connection readiness. Preserve a complete next-agent handoff and open-PR
 inventory; terminal-spool, independent-storage/RU and remaining release gates
 stay open.

- Verify the current public worker against a physically restored schema13 on
  PG18.6: same authenticated human/worker/epoch Resume, lobby adoption, then real
  SIGKILL/recovery with one Interrupted history entry and no Elo/XP. Twenty-two
  isolated stages PASS. Raised source limits exposed a C4 candidate defect; its
  revised review-only patch preserves five numeric recovery dimensions instead
  of hardcoding20 connections. Current composed unit suite:176 pass/1 optional
  skip. PG16 raised-limit/native, terminal-spool replay and real-RU gates remain.

- Verify current career13/portal11 physical/WAL recovery with actual runtime
  grants on PostgreSQL16.15 and18.6:20 isolated checks each PASS. Named/latest
  restoration preserves exact ready ownership, queue discipline and rating/history;
  runtime privilege restrictions survive. The C4 helper remains a review-only
  candidate. Actual worker replay, independent off-host/RU recovery and approved
  integration/rollout remain required.

- Bound critical Ready/Flush completion buffering to256 and retain exact work/
  generation/results while the live receiver is full. Pause job intake with timed
  async yielding; lease, SQL, probe and health work continue. Health report v2
  exposes the backlog and known closed recipients. Reproduced lease starvation
  fails before and passes after the fix; all575 actual server cases (16 real-PG),
  strict native checks and116 monitor/host-tool cases PASS. Current signed15s/
  ten-human Running and real worker SIGTERM/durable-shutdown proofs PASS. Current
  complete CI and the remaining physical/load/RU gates stay required.

- Publish anonymous live career-worker health before any durable receipt:
  authenticated schema/primary/runtime-permission preflight, staged queue/floor
  work and failed result writes. Monitor missing/stale/corrupt reports and
  persistent blockers, binding live worker epochs and preserving startup grace.
  Separate startup connection and result-delivery retry clocks so restored SQL
  becomes available without restart. All101 real-PG store/570 complete server
  cases and116 monitor/host-tool cases PASS. Strengthen ready-check proof through
  ten-human Running and fresh actual lobby/worker health. New full CI remains open.

- Add schema13 bounded ready-receipt maintenance. Reconcile expired ownership
  with the existing exact dodge policy, and prune only closed receipts older
  than7 days without claims/unfinished matches. Preserve Resume, history and
  discipline deduplication. Use indexed lookups, short lock/statement limits and
  one timed async lobby task after reconnect warmup. All100 real-PG store and564
  complete server cases PASS; runtime ACL/temp-shadow/upgrade/concurrency proofs
  PASS; the actual default300s lobby scheduler prunes its isolated fixture after
  304.71s. Paired migration/grants, current full CI and RU recovery remain gates.

- Preserve the age of pending match results across identical durable retries;
  anchor terminal alerts to their original end time. Monitor typed queue-dodge
  journals with bounded reads, capacity/corruption checks and anonymous counts.
  Explicitly release journal ownership despite duplicated/inherited descriptors,
  fixing the reproduced CI reopen failure. All564 actual server cases (13 real-PG)
  and108 monitor/host-tool cases PASS; strict native checks PASS. Fresh full CI,
  safe receipt retention and the remaining RU gates are still required.

- Require committed ready consent on every public new admission, including a
  spool whose SQL allocation is missing. Validate Ranked queue/full roster/current
  eligibility, preserve existing Resume and keep recovered receipt evidence until
  matching SQL authority is restored. All92 real-PG store/559 actual server cases
  and strict native checks PASS; fresh full CI and RU release gates remain open.

- Import persisted legacy matchmaking penalty floors before new lobby admission.
  Merge exact source counter/deadline bounds without inventing historical events,
  reviving expired time or weakening shared penalties after restart. All87 real-PG
  store/555 actual server cases and strict native checks PASS. Add signed two-lobby
  legacy/restart regression to the existing PostgreSQL harness. Full current CI
  and the coordinated RU snapshot-import rollout remain required.

- Activate SQL-acknowledged ready consent in the actual lobby: bounded batched
  answers, committed unanimity, exact15s timeout and shared cross-lobby discipline.
  Release a failed draft reservation only after the dodge commits, preserving the
  replacement party/FIFO journey. All551 server/82 real-PG store cases and local
  signed two-lobby, party-replacement and maintenance/restart journeys PASS.
  Add the cross-lobby journey to the existing full PostgreSQL harness. Fresh full
  CI, current client/physical, multi-host faults and RU release gates remain open.
- Repair the parent client test E0716 using static queue translation keys
  (ba4bba35); fresh CI must confirm client execution.

- Add schema12 durable ready ownership/seat claims with immutable membership,
  exact15s publication, bound responses, transactional missed-answer discipline
  and fault cancellation. All81 PG store/64 native backend cases and strict
  native Clippy PASS. Lobby consent jobs/ACK activation and real two-host proof
  remain open. Fix the parent CI party-leave failure's typed refusal/request-ID
  loss; full unchanged journey rerun and engine/client verification are pending.

- Enforce shared queue-dodge cooldowns on fresh searches and new durable starts
  under profile locks. Preserve ordinary access/existing allocation recovery;
  permanently retire refused starts and late terminal retries. Reuse localized
  dodge notices. All72 PG store/63 native backend cases and strict native Clippy
  PASS after fixing the restricted-role fixture grants. Fresh engine/client CI,
  shared ready ownership/legacy floors and actual two-host/RU gates remain open.

- Wire stable queue-dodge events through a separate durable journal to shared SQL,
  retaining producer state until exact commit ACK. Corrupt penalty state closes
  new search; storage failure preserves ready players and FIFO. All60 native
  backend tests (7 actual PG), strict native Clippy and source-grant ACL proof
  PASS. Engine integration/current full CI, global access/start/ready fences,
  legacy floors and two-host/RU acceptance remain required.

- Add schema11 shared queue-dodge storage with idempotent receipts, profile
  locking and observation-anchored existing cooldown escalation. Six new real
  PG18.6 cases/all69 store tests, strict test-target clippy and formatting PASS.
  Runtime delivery/access/ready/start integration and two-host proof remain open;
  local lobbies are not yet protected by this new store. Owned fixture is now11;
  schema11 real recovery and standard full CI remain required before release.

- Verify1f39528a native public-input audit in dev-client CI: all4 new cases PASS,
  total1625 pass,0 failures,1 ignored. Full run remains separate/pending.

- Add a desktop operator public-directory input audit using the exact native
  trust parser before account/network/UI initialization. Bound stdin to16KiB,
  require explicit contour, sanitize errors and distinguish input validity from
  actual compiled trust. Reject malformed audit arguments without starting the
  game. Four regressions added; formatting PASS, execution/full CI pending.
  Explicit package configuration and actual live multi-host/RU proof stay open.

- Preserve the C2 host-drain/update/rollback review patch, composed on unapplied
  C4.28 new fault/CLI cases PASS;184 combined tests,1 expected skip. Correct stale
  restart acknowledgement and operation history; report late marker-removal
  uncertainty with nonzero exit. Backup/migration/start/health/timeout failures
  keep admission paused. Integration approval and actual RU acceptance remain.

- Verify corrected715a8117 full CI: all7 jobs and18 public-journey stages PASS;
  dev-client1621/0/1, including all11 directory cases and full CJK coverage.
  Inspect exact artifact checksum, unanimous15s ready/FIFO and all10 AI-played
  Ranked rating/public/season receipts. Physical/RU acceptance remains open.

- Preserve a tested15-file C4 host-kit review patch without applying production
  package/tooling changes: signed logical plus encrypted physical/WAL backup,
  escrow, retention, minute health/alerts and isolated restore drill. Actual
  PG16/18 combined rehearsals each18 PASS;156 unit tests,1 expected skip.
  Include an SFTP unknown-link-count parser fix found by the actual upload.
  Owner approval and independent-storage/RU recovery remain required.

- Verify encrypted pgBackRest/SFTP recovery in two isolated local containers:
  actual career10/portal11 tables, exact named-point/latest rating/history,
  missing/corrupt post-base WAL rejection, structured wrong-host-pin refusal and
  archive-outage detection. Seven checks PASS; owned containers/network removed.
  Preserve exact runnable proof and rejected earlier attempts. This does not
  install pgBackRest or change production backup tooling; C4 integration and
  actual independent-storage/RU acceptance remain open.

- Execute all11 native-directory regression cases in CI: PASS. The broader
  dev-client run reports1620 PASS,1 FAIL,1 ignored because the shipped CJK font
  lacks two new policy-message glyphs. Rebuild that subset from the same upstream
  face, preserve old coverage and add兼/维 (+844bytes); update the asset manifest.
  Exact production Rust cmap/dictionary and package-budget checks PASS locally.
  Current full corrected-source CI and rendered pixels remain required.

- Bind configured native directory routing to the legal/region startup gate,
  background refresh and exact-IP UDP. Preserve original lobby/worker ownership
  across Resume, returns, reconnects and temporary authority failures; bound saved
  hint reads and defer worker joins until authority is current. Apply maintenance,
  full, update and compatibility policy before new queue interception, preserving
  existing FIFO/cancel/recovery. Add localized Home/loading notices and Retry;
  offline practice remains available. Nine networking and two UI/update cases
  added; both strict client clippy variants, formatting and packaging PASS.
  Test execution/current full CI are pending. Public trust remains
  unprovisioned; no deployed routing or RU readiness is claimed.

- Verify a7116c00 dev-client CI:1610 PASS,0 FAIL,1 ignored, including all5
  compiled-trust and4 current-authority Resume regressions; both strict clippy
  variants, Android, Python, bot and headless jobs PASS. The general gate fails
  rustfmt on the renamed environment-setting test; apply the exact formatter
  correction. A fresh complete corrected-source gate is required. Directory
  startup/runtime integration remains work in progress, not release acceptance.

- Align the compiled directory trust setting with the existing scrubbed
  OMOBA_DEFAULT_ namespace. Preserve the release guard: ambient public trust
  cannot leak into a package, and packaging needs an explicit reviewed input.
  All29 DevContour packaging checks PASS locally; workflows/tooling unchanged.

- Prepare build-scoped public directory trust/fallback configuration and an
  operator-only compiled-binary audit. Refuse malformed/missing-region input,
  weak public keys and runtime environment replacement; keep scoped cache paths.
  Add current-authority lookup for saved Resume: exact owning lobby/worker IPs,
  no new selection/DNS or use of expired secondary authority. Nine new regressions
  added; formatting/source review PASS, execution pending CI. Actual startup/
  queue/Resume wiring and live keys remain required.

- Accept sourcef144c8f7 full7-job/18-stage CI42273662478 after independently
  checking the complete artifact/hash, ready15s, repaired party departure,
  Casual handoff continuation and all10 natural Ranked profile awards. Default
  map,466.798s played, ±24 Elo, actual XP/public/season credit; synthetic eligibility
  prerequisites disclosed. Later directory candidates need their current gates.

- Prove physical-base/WAL point-in-time and latest-archive recovery on isolated
  PostgreSQL18 with actual career10/portal11 tables: post-base rating/history
  fixtures recover exactly, missing WAL refuses target recovery. Five checks
  PASS; all owned clusters/data cleaned. Preserve runnable exact proof and logs.
  Encrypted off-host PITR tooling/installation remains open; no RU change.

- Prepare the native D1 admission coordinator: bounded background anonymous fetch,
  exact signed IP routing, durable cache/history, pinned fallback, maintenance/
  update/full/compatibility decisions, party affinity and retained Resume address.
  An observed newer policy fences older cache after a failed write in the running
  process. Nine new targeted cases actually PASS in full dev-client CI1601/0/1,
  with strict clippy/Android compilation PASS. Startup/queue/UI binding and live
  trust/routing activation remain required; complete current gate is pending.

- Verify the Home required-catalog guard in the full dev-client CI:1592 cases
  PASS,0 FAIL,1 ignored, including stale primary/Ranked/vs-Bots activations while
  offline practice remains available. Exact new UI pixels are still pending.

- Close finding28 after focused actual RU portal rendering: interrupted Ranked
  without an award stays neutral with a dash, detail retains singular Ranked tag,
  and personal rating is never invented. Three browser checks and257 portal units
  PASS; inspected exact images/source/build identifiers preserved. Original68
  ledger now62 done,5 partial,1 open; RU/physical/current full gates remain.

- Prepare shared actual-glyph fitting for Home/Lobby/Draft labels and a separate
  phone Home admission/update notice slot so Offline practice stays above the
  navigation. Guard every new Home queue action against a required catalog update,
  including stale activations. Formatting PASS; Rust/visual acceptance pending
  because root disk is below the20GiB build threshold.

- Fence live public-probe UDP traffic by the current peer address/port before
  decoding. An OS-reused endpoint could receive old lobby views and corrupt the
  new worker context. Real3-socket regression, failing negative control,5 policy
  tests and full ten-player party departure/replacement process PASS, including
  20 forced old-lobby replays. Fresh full CI remains required.

- Confirm the existing Ranked unique-draft CI entrypoint also passes its new
  Casual handoff continuation in the same real local lobby/DB: all7 assertions
  PASS. Disclosed Ranked prerequisites remain synthetic; fresh full CI pending.

- Fit Home nicknames using actual production glyph/ink bounds while preserving
  the readable font and full profile value. Maximum-width W case now fits197px
  inside210px with intact ellipsis; ordinary name remains unchanged. Preserve
  exact native evidence and correct an earlier false-negative ellipsis reading.
  Save glyph diagnostics and optional synthetic nickname in the repository skill;
  widest Draft/Lobby names and compatibility-failure hint layout remain pending.

- Preserve a Casual/vs-Bots arena when one player cancels during lobby handoff:
  durable exact-seat release intent, owning-worker ACK, bot replacement and
  admission fencing through start/freeze races. Keep immutable manifests and
  Ranked FIFO/dodge behavior.4 new regressions,502 normal server tests, strict
  clippy and actual10-human PostgreSQL journey PASS; fresh full branch CI pending.

- Accept corrected full7-job CI42243761726 at6a61a7ac for existing fair-play/C5
  software readiness. It includes PostgreSQL journeys, full client/core, Android
  and gameplay harness; it is separate from deployment and subsequent gates.

- Verify actual local lobby-restart warnings on native Home/group and solo
  Searching: wait for real new-epoch party/toast state, preserve inspected images,
  close row45. Repeat public party admission on the new build; Draft text now fits
  its slots (UI-2). Home rating fits, but one nickname end still clips (UI-1 partial).
  Current full branch CI and RU/physical release requirements remain open.

- Expose actual party/profile/toast observations and bounded Home labels to the
  opt-in Creator Loop recorder. Exclude hidden/zero-size controls from its button
  inventory. Save the event-driven restart recipe and broader UI source hashes
  in the repository skill; no synthetic view is used to certify a real journey.

- Bound mobile Home nicknames to one line and reserve enough identity-chip height
  for the rating. Fit Draft identity/class/role/status lines to their own slots
  using the actual readable phone font minimum. RU strict clippy PASS; native
  long-name image acceptance remains pending, so UI-1/UI-2 stay open.

- Verify real native public Home→search→15s ready-check→single Draft for solo
  and a two-client party created by actual UI invitation. All10 human seats join
  one worker, and the party stays on one team. Row65 functional acceptance and
  exact evidence are preserved; two newly observed long-nickname layout defects
  stay open, along with full CI and RU/physical release gates.

- Explicitly release the signed-directory cache OS lock before closing its file.
  A parallel fork can otherwise retain the shared lock and cause false CacheBusy
  on the next read. Real inherited-descriptor regression passes30 repetitions;
  removing the fix fails deterministically. All10 integrated directory cases,
  RU strict clippy and full Linux dev-client suite1591/0/1 PASS. Complete branch
  PostgreSQL/core gates remain required.

- Allow the Fair Play harness to render the actual Home shell. The missing menu
  came from world-only automation classification, not failed offscreen rendering.
  Existing classification regression, strict RU clippy and native build PASS;
  inspected RU852×393 Home/restarted-party warning is preserved. Real solo/party
  admission remains a separate gate. Current CI client cache-lock failure is
  recorded for investigation; the full branch gate is not green.

- Preserve six inspected native offscreen fair-play images and exact source/
  binary/PNG hashes: remake entry/availability, both44px vote prompts, real first-
  match guide dismissal and coherent remake/surrender results. New Home fixture
  is rejected for missing content. C5 visuals pass; corrected full branch CI and
  other release requirements remain pending.

- Save the verified locked-Mac native capture recipe and a standard-library
  single-scene runner in the repository's OMOBA UI skill. It uses isolated RU
  fixture settings/closed loopback endpoints and keeps failures/provenance;
  validates offscreen/native readback before manual image acceptance. Skill
  validation and actual surrender/guide-dismiss/menu/vote captures pass.

- Add explicit desktop QA rendering to an image without an OS window. Retain
  production main-camera/UI routing and virtual window metrics; preserve preview
  image targets and existing capture gates. RU strict clippy/build,2 camera/opt-in
  regressions and5 screen-map checks PASS. Actual locked-Mac RU852×393 remake,
  surrender, vote and guide-dismiss frames are inspected; failed Home fixture
  remains rejected. Normal launch and mobile/physical acceptance stay separate.

- Classify native directory DNS fixtures as raw protocol literals under the
  existing localization-scanner convention. Fixes the1ab44e5a CI key-shaped
  literal failure without changing host values, translations or the guard.
  The unchanged compiled source-scan test now passes against current files.

- Correct the remake presentation fixture to avoid supplying a contradictory
  Victory snapshot with a winner-less Remade receipt. Keep production outcome
  fencing intact; extend its conflict test to Remade. All18 post-match cases and
  strict client test-target clippy PASS. Preserve rejected result/black-window
  attempts; a separate no-window texture-render diagnostic works, but actual
  game integration/build/pixel acceptance remains pending.

- Add independent native directory signature/authority checks and a durable
  exact-byte cache. Expired history still fences rollback and changed payloads
  reusing a sequence; corrupt state and backwards clocks fail closed. A stable
  OS lock and synced atomic replacement protect concurrent processes. All9
  native/9 endpoint cases,18 post-match cases and strict client test-target
  clippy PASS; no live pins/routing were activated or dependencies added.

- Add native anonymous game-directory transport using the account region's
  fixed HTTPS portal, no ambient service override/session/cookies, no redirects,
  bounded JSON response streaming and total/connect deadlines. All4 real local
  HTTP cases and strict RU passport all-target clippy PASS. Independent native
  pin/cache/selection integration is still required before player activation.

- Add opt-in anonymous signed-directory HTTP delivery in Account API and the
  regional portal. Verify bounded regular signed files against the configured
  public pin/build scope; forward exact bytes without browser account material,
  and support atomic replacement without restarts.4 API and7 real API/PostgreSQL/
  production Next checks PASS; portal257 tests PASS/3 expected skips, typecheck
  and RU production build PASS. Native fetch/cache/routing and live publication
  remain pending; no service or key was provisioned.
- Verify the actual decorator/20-modal-cycle regression in e85875ba CI:1579
  client tests PASS,1 ignored. Preserve sanitized evidence; fixed-state native
  screenshots remain pending and the redundant local compile was stopped.

- Native e85875ba RU build and strict client/test-target clippy PASS; fixed-state
  pixel acceptance and the real decorator regression are still pending. Preserve
  the independently checked directory2a45600c full7-job/18-stage CI summary:
 546050ms Ranked with exact all-ten settlement,15s consent and recovery gates.

- Flush vote/menu replacement after current pause navigation and before UI-kit
  decoration, so opening a modal cannot leave queued decoration targeting removed
  vote buttons. Add a real decorator/modal-cycle regression with same-frame skins
  and a preserved vote request. Strict RU client/test-target clippy PASS; targeted
  test execution and native recapture are in progress, not final crash acceptance.
- Strengthen focused captures with an actual visible screen root and clear modal/
  help state; re-enter the screen and create the result fixture's local player.
  This prevents accepting a backdrop/covered menu or waiting for an absent player.

- Verify/preserve native C7 Taken feedback, Search restart notice and returning-
  user remake/surrender menu/prompts; exact PNGs and hashes in the fair-play
  evidence pack. C7 software criterion is complete. Reject the guide-obscured
  menu, incomplete Home and missing-player result attempt. Default-guide prompt
  initialization twice exposed an entity-despawn crash; render-order regression/
  fix, stricter modal/root gates and corrected result fixture are in verification.

- Add one-state opt-in native QA for Taken feedback, party/search restart
  notifications, remake/surrender voting and result presentation. It removes
  transport before supplying labelled synthetic views; required localized text,
  fitting controls, vote touch targets and color readback gate the capture.
  Strict RU client/test-target clippy and all5 screen-map checks PASS. Native
  build and actual pixel acceptance are in progress; no finding is closed yet.

- Independently verify93a769ab complete CI:all7 jobs/18 public-PG stages PASS.
  Actual463497ms Ranked victory has exact all-ten rating/XP/history/season
  updates and zeroAFK/disconnection;15s consent, party recovery, actual10th
  eligibility/noVK, crash, unique picks, remake and surrender pass. Preserve
  sanitized artifact identity/proof in docs/evidence/ranked-2026-11-06.
  New directory checkpoint2a45600c has its own CI running; RU rollout remains open.

- Add the bounded version1 signed game-directory contract, exact IP targets,
  scope/expiry/sequence and compatible weighted admission policy, plus an
  offline Ed25519 signer/verifier.197 shared/2 operator and9 independent
  Node/process checks PASS; strict checks PASS. No new dependency or runtime
  activation. Client/cache/fallback/publication and multi-host proof remain open.

- Complete findings35/39 software acceptance: native interseason Home/personal
  demotion and RU/EN profile badges are verified; portal RU notices and EN
  seasonal/privacy/legacy checks PASS. Preserve15 accepted unmodified PNGs and
  source/SHA256 metadata in docs/evidence/ranked-2026-11-06 for review. Rejected
  captures remain rejected; hardware, other findings and RU rollout stay open.

- Keep process-rehearsal clients off lobby/future-worker UDP ports, with bounded
  rebinding and no sends before an accepted bind. Diagnose local ports/retries.
  Full CIa877 had22 AddrInUse workers before reaching its party-disconnect test;
  preserve that failed artifact. Two real UDP regressions and the exact signed
  party-disconnect rehearsal PASS; full18-stage CI remains required.
- Current c826 native CI executes all1578 client tests PASS, including the new
  interseason Home guards. RU build is ready; two native pixels still await an
  unlocked Mac. Portal ccee8fa rank-change banners pass250 tests plus focused
  browser/build/type checks. Release and hardware gates remain open.

- Show a localized interseason Ranked state on Home from optional server-clock
  availability, disable Ranked and refuse stale activations while leaving Casual
  available. Hint-only changes refresh the screen; legacy omission is supported.
  193 shared/498 server cases and strict RU native test-target clippy PASS;
  new Home execution and actual pixels remain pending committed verification.
- Capture seasonal result notices only while the expected text is visible and
  the toast has settled. Missing notices fail rather than passing a40-frame wait
  that can outlive the notification on a slow GPU. No toast duration change.

- Refresh already connected players' profile/rating/placements/badge after an
  operator season rollover through the existing bounded access read. Read the
  snapshot atomically with key status, adopt only a newer season, and reject
  older own-profile action/settlement replies. Preserve same-season settled
  awards, monotonic public eligibility, session correlation and revocation. All63 real-PostgreSQL store cases,
  497 server unit cases, the affected concurrent PostgreSQL access case and
  strict store/server all-target clippy PASS; full current-source CI is pending.
- Screen-registry repair passes CI Python tooling. Local complete tooling passes
  658 cases (9 skips), iOS62 and Android7 with isolated handoff/loopback settings.
  Demotion pixels prove personal defeat/-32/zeroXP, but the transient notice
  still needs a state-gated capture; the missing notice is not counted as PASS.

- Register the shared seasonal QA fixture in the frontend/career screen map,
  preserving source-coverage validation. Current native CI passes all1578 client
  tests (one ignored), Android and strict checks; the Python registry repair is
  verified separately. The locked-screen demotion image remains rejected.

- Add opt-in seasonal data to the existing native QA paths and restrict seasonal
  career capture to the three changed profile/friend views. Six RU852x393 native
  pixel checks PASS: calibrated and reset Home, own/visited/friend badges and
  promotion. Demotion is being recaptured with a coherent personal-leave penalty.
  The driver uses no live server for Result QA, as that fixture requires. Repair
  the stale Home expectation: a calibrated1199 profile shows Silver. Strict RU
  native test-target clippy PASS; current final native CI remains required.
- Independently verify schema10 core236d1c13 full CI42168782869:all7 jobs and18
  public stages PASS. Actual Rankedf7a85df6eadb8fd9c071bf1a6bdbea1f (454307ms),
  exact all-ten Elo/XP/history/current-season counters and zeroAFK/disconnection.
  Real tenth-public/noVK and early crash PASS. A fresh local full PostgreSQL run
  passes669 cases, and current public v3 passes all18 stages after setup repair.

- Prepare ready-check probe qualification fixtures before issuing Search, including
  the replacement player. Bound setup separately while preserving the real15s
  consent window and all no-worker/FIFO/late-accept assertions. Real signed local
  ready-check scenario and queue policy/boundary checks PASS; full public rerun
  remains required. This changes test setup only, not production queue deadlines.

- Add native seasonal tier/placement badges on own, visited and friend profiles;
  Home shows the calibrated tier or current-season calibration. Profile windows
  and earned historical badges stay distinct from lifetime totals. Scoped,
  deduplicated post-match notices cover calibration, promotion and demotion,
  including personal penalty demotions after an interrupted match. Honest-match
  guards prevent celebrating an abandonment. RU/EN/ZH copy and eight additional
  CJK display glyphs included. Strict native test-target clippy, formatting and
  asset/cmap checks PASS; test execution and native pixels remain pending.

- Repair the schema10 CI font-coverage failure by adding Chinese休/季/闲 to
  the display subset, preserving all old codepoints (+1680 bytes). Update the
  installed asset budget; cmap/dictionary and asset consistency checks PASS.
  Native test execution is pending the next CI.

- Serve current-season progress and the latest ten archived seasons under existing
  profile/statistics privacy rules, including self reads through the restricted
  portal role. Rank the ladder by current-season calibration/counts while keeping
  lifetime totals separate; ladder listing does not disclose historical badges.
  All11 Account API PostgreSQL cases and strict store/API all-target clippy PASS.
  The first full schema10 PostgreSQL run stopped on a device-test startup503;
  unchanged focused migration and all8 device cases subsequently PASS. Its cause
  remains unconfirmed; a complete current-source/public-game rerun is required.

- Apply owner-approved schema10 runtime permission patch: metadata/portal archive
  reads and immutable game allocation inserts, with operator season sequence
  access revoked from runtimes. Closing/archiving/reset writes remain operator
  only. Restricted-role/temp-shadow and post-reset gameplay checks PASS; fresh
  full installation and public journeys remain required. No production action.

- Implement local schema10 seasonal progress, durable allocation identity and an
  explicit atomic/idempotent archive/badge/reset operator. Preserve lifetime/XP/
  public eligibility, fence old recovery and expired consent, and use seasonal
  placement K/cohorts. Protected registration coordinates with close without
  runtime reset privileges.193 shared,63 store/matching,64 lobby,33 harness and
  12 Python checks PASS; strict affected/native test-target clippy and actual
  isolated operator CLI proof PASS. Deployment-role approval, API/native/portal
  presentation and current full public/visual/CI gates remain required.
- Independently recheck ddc59e1d CI42153618597:all7 jobs/18 stages PASS. Verified
  artifact13475806511, exact all-ten Ranked awards/history, zeroAFK/disconnection,
  real tenth-public/noVK and early-crash recovery. This predates schema10.

- Prepare a distinct current-season profile/badge contract and migration010
  draft with immutable season history and registration/rollover coordination.
  193 shared tests, five-crate strict clippy and a rolled-back local PostgreSQL
  migration/invariant probe PASS. Runtime remains schema9; season close,
  settlement/admission integration, role grants and presentation remain pending.

- Independently verify repeated1000-client gameplay on frozen78070b27:100 arenas,
  ten signed native AI peers each, zero server bots and60s all-playing PASS.
  Current hashes, manifests, unique identities, snapshots and cleanup verified;
  temporary owned test PG restored100. Received wire p95=39347B/player/s;
  complete snapshots median8.64Hz. Latency/cadence, sustained WAN and RU host
  acceptance remain open; this is a bounded local proof.

- Retain declared touch/mouse/mixed/unknown controls in immutable match receipts,
  preserving checkpoint evidence across recovery and settlement retry. Native
  signed movement reports selected controls; the queue stays shared. Add a
  bounded anonymous wins/sample-size query and read-only reporting example.
  192 shared,17 fair-play,55 real PG/store/matching and33 harness cases PASS;
  native test-target check, strict native clippy and six affected-crate all-target
  clippy PASS. Season/UI/full CI remain
  required. Preserve the1000-client v5 failure (24 silent stale paths) and add
  bounded same-key Home-path recovery to the disposable test actor.

- Correct playing-capacity warmup telemetry: report authentication independently
  of world snapshots and require fresh matching-nonce acknowledgements. Preserve
  the v4 timeout caused by stale world-dependent observations.32 harness unit,
  1 CLI process,16 Python cases and strict harness clippy PASS; actual ten-client
  pilot passes15s all-playing. Fresh1000-client repeat remains pending.

- Start playing-capacity measurement after every ordinary sign-in is fresh,
  error-free and stable for5s; release queue intent through a loopback-only
  actor marker. Record login/release/play timings separately. This prevents
  delayed sign-ups from consuming a1000-human benchmark's finite seats through
  ordinary Casual bot fill.31 harness/1 CLI boundary/6 Python checks, strict
  clippy and actual ten-client pilot PASS;1000 repeat remains pending.
- Protocol16 compression checkpoint ebf3a1fa passes all7 CI jobs/18 public stages
  in42139546925. Independent artifact recheck verifies Ranked base victory,
  exact all-ten awards/history, zeroAFK/disconnection and real tenth/noVK gate.

- Recover the public rehearsal client after a rejected challenge or explicit
  loss of account authority; request a fresh challenge/path with the same key,
  preserve retry pacing and reject foreign epochs. Recognize the server's
  alternate revoked-device wording in native scoped recovery. Server signature,
  expiry and refusal enforcement stays intact.191 shared,14 matching,30 harness
  and5 capacity-tool checks plus strict affected-crate clippy pass; native test
  targets typecheck. Repeated1000-player acceptance and full CI remain required.

- Verify protocol16 full Ranked base victory with exact all-ten awards/history
  and zeroAFK/disconnection (469460ms gameplay). The60s1000-playing trial lowers
  measured p95 wire traffic to42014B/player/s but received snapshots remain9.54Hz;
  a repeat exposes stale synthetic-client auth recovery and fails acceptance.
  Temporary owned test DB connections are restored to100; both failures remain
  recorded. Recovery/performance/committed CI and RU verification remain open.
- Start shared approved season/input primitives: tier boundaries,20 placements,
  90-day duration, integer reset rounding toward1000 and mixed-control tracking.
  191 shared tests pass; persistence, rollover and UI are not implemented yet.

- Add owner-approved lossless world-snapshot compression under protocol16. Keep
  the1200-byte UDP budget, exact JSON bytes, plain control packets and snapshot
  cadence; bound decompression to65507 bytes and reject incomplete/trailing/
  corrupted streams. Update native/harness shared codec and Python/Node observers.
  No package identities added or removed.187 shared,654 isolated Python tooling,
  exact40-frame cross-language corpus and malformed-stream checks PASS; actual
  gameplay/load and committed full CI remain pending.656 real PG/API/server,
  28 harness unit and5 actual UDP checks and strict affected-crate clippy also
  PASS; signed15s ready/requeue lifecycle passes on protocol16.
- Fix the locked Ranked caption overflowing the half-width phone button found
  in current native RU852×393 capture; use shorter progress text and compact
  two-line queue labels. Both corrected current native RU852×393 Home captures PASS (0/10 disabled,
  10/10 enabled/rating); C6 software acceptance is complete.

- Record owner-approved product rules:20 Ranked placement games, six rating
  tiers,90-day seasons with archived results/badges and a half-distance reset
  toward1000; one Ranked queue for touch/mouse with participant input statistics.
  Implementation remains pending; no live ratings or season state changed.
  Also approve the pinned lossless snapshot compression dependency; production
  transport and actual-game/load verification follow as a separate checkpoint.

- Add runtime maintenance drain with bounded operator-marker polling, exact
  operation acknowledgement and localized search refusal. Pause all ready
  checks without dodge penalties, preserve party/FIFO, keep live workers and
  Resume, then require fresh consent.656 real PG/API/server tests,6 new drain
  tests, native retry/localization and actual signed pause/restart/adoption
  rehearsal PASS. Host ship/wait/cancel integration and full CI remain required.
- Keep native rehearsal actors sending deliberate ordinary held movement/aim
  on fresh alive decisions. A prior full-CI Ranked victory correctly failed
  after an actor went AFK; production penalties and exact Elo checks remain.
  Retain result diagnostics before verification and explicitly reject AFK/
  abandonment/disconnection in the ordinary victory proof. Make the Unicode
  account-search fixture unique across repeated/load tests.9 oracle tests and
  current656 PG/API/server checks PASS. Fresh standard-map Ranked victory
  verifies all ten exact awards/history with zero AFK/disconnection in435.92s
  including setup; committed full CI remains pending.

- Add guarded native playing-load measurement with exact UDP counters, separate
  generator/server resources and captured worker receipts. Actual1000 signed
  clients occupy100 Casual arenas with zero server bots for20s after all are
  Running; source/binary/roster identities independently rechecked. On M4 Pro,
  servers use5.26 cores/1536.55MiB and the generator2.25 cores/582.27MiB. Received
  snapshots median11.72Hz (below nominal20Hz); egress/latency, longer soak and
  RU capacity remain open. Counter fixture,28 harness tests,5 probe policy tests
  and strict harness clippy PASS. No production protocol/rule/config change.

- Update the existing Rustls lock entry from0.23.25 to0.23.46 for four upstream
  TLS security advisories. No new packages, feature changes or TLS validation
  bypasses. All650 real PG/API/server tests and strict affected-crate clippy
  pass; committed full CI remains required. Align the old LR-37 requirements
  with the approved ten-public-match Ranked gate and optional VK linking.

- Read supporter grants, points and aura preference with one database statement,
  preserving one snapshot and explicit opt-out behavior. The independent legacy
  oracle and650 real PG/API/server tests pass. Actual signed1000-client queue
  and all1000 fresh presence rows PASS without Busy or ServerFull; response gaps
  p99=295ms on the local Mac. Add a guarded raw transport boundary probe:
  2048 admitted paths and correlated72-byte ServerFull for the2049th (495-byte
  probe), covering the combined global/per-source boundary.100 actual arenas
  also PASS with100 connected humans/900 server bots; the temporary local DB
  connection limit is restored. The separate native1000-playing follow-up is
  recorded above; egress reduction and RU capacity/deployment remain required. No schema/protocol/dependency or
  production configuration changes.

- Bound Ranked cohort selection to rating sweeps and a fixed set of oldest party
  sizes, preserving exact5+5 packing, FIFO, shared widening and mandatory anchors
  (#21). Queue counters use common indexed snapshots; the exact capacity line is
  recomputed only from tick when membership/policy/source capacity changes.
  Immediate lobby account replies address their requester without resetting the
  periodic broadcast clock. Independent brute-force/randomized regressions,
  56 focused queue tests,649 real PG/API/server tests and server clippy pass.
  Pace authorization refresh across bounded jobs so congested clients do not
  lose their session; preserve the original fail-closed deadline. Deduplicate
  profile presence and submit it in512-entry store batches. Five new refresh/
  presence regressions and three read-batch/barrier/real-PG revocation tests
  pass. Consecutive account reads use up to4 existing lobby connections,
  preserving write barriers and older parked operations. Actual signed
  ready/party/draft journeys and ten-client queue/presence checks pass.
  Lobby maintenance runs once per tick while verified consent/cancel remains
  immediate; lobby receive uses8ms/128 packets and workers retain2ms/128.
  All1000 probe targets reach Waiting with authentication intact, but final
  Busy messages still fail acceptance in that saved candidate. Its full7-job/
  18-stage CI42116356054 now passes; the follow-up query fix above passes actual
  1000 queue/presence. No1000-playing or RU capacity claim is made.

- Share bounded worker status/cancellation snapshots across a whole player-view
  batch (#54), preserving fresh search/cancel admission and monotonic observed
  settlement. A late cancel after terminal completion creates no dodge penalty;
  never-played survivors retain FIFO order. Retained terminal receipts sharing
  a reused port no longer count as extra live arenas at restart. Final623 PG/API/
  server tests and112 runtime checks pass. Signed crash recovery at capacity1
  reuses the same port in2.55s; lifecycle/reconnect tests pass. Committed full-CI
  acceptance passes: all7 jobs/18 public and PG stages, including ten-human
  capacity1 recovery with same-port reassignment in2.45s.
- Release a finished arena's port immediately after this lobby observes its exact
  child exit (#53). Live children and adopted processes without exit proof keep
  their safety hold. Tests cover101 consecutive arenas and restart; final actual
  capacity1 recovery verifies same-port reassignment before the old35s hold.
  Committed full7-job/18-stage CI42097650577 passes.
- Verify the committed Ranked access package in full CI: all seven jobs/17 public
  and PG stages pass, including a real tenth public completion and independent
  standard-map Ranked base victory with exact awards/history for all ten humans.

- Enforce distinct hero classes within a public team (C7): reject conflicting
  Select/Lock and delayed ownership replies, allow opposing mirror picks, and
  free a class on unlock. Timeout and legacy opt-out paths preserve valid human
  locks and give other players/bots available canonical classes before asset
  readiness and durable allocation. Native class tiles show localized Taken
  state, with disabled controls and stale-action guards. Actual signed ten-human
  draft-to-play proof,618 real PG/API/server tests and28 harness tests pass.
  Fixture preparation stays asynchronous so UDP sessions keep heartbeats.
  Thirteen focused native draft tests and final all-target client clippy pass;
  committed full7-job/18-stage CI42090248772 passes; fresh native visual
  acceptance remains pending.

- Update the Home queue regression's expected Ranked label for its explicitly
  qualified profile: the button includes rating1000. The previous expectation
  described a profile-less screen and would fail with the new eligibility fixture.

- Require ten completed public matches for Ranked, without mandatory VK.
  Track a separate authoritative counter with schema9 historical backfill and
  exactly-once settlement; check fresh search progress and locked new allocation.
  Existing allocated seats remain resumable. Home and queue refusals show progress.
  Remakes, interruptions, custom/offline practice and own proved leaves/AFK do
  not count; ordinary completed surrender does. Local612PG/API/server,184shared,
  27harness and13Python tests pass, with headless/native clippy and installed UI
  assets checked. Actual public admission proof passes: wire denial0/9,
  ordinary standard-map play and surrender after600140ms, saved completion10,
  fresh Ranked acceptance10, with no VK link. Prior nine synthetic receipts are
  disclosed. Full7-job/17-stage CI42083864979 passes; fresh native visual
  proof remains pending. Synthetic warmup receipts in process tests
  are disclosed and restricted to a separate loopback-omoba_test-only helper.

- Fix two server Clippy findings caught by C5 CI: express vote-deadline terminal
  handling with `if let`. The repeat full CI42074945255 passes all seven jobs;
  all15 public/PG journeys and both native vote press tests pass. Native visual
  acceptance remains pending.

- Fix the AFK notice QA identifier: the new UI test could not find the rendered
  label by its stable ID. CI caught this after typechecking; the notice now carries
  the ID used by the existing test. All seven repeat CI jobs and all 13 complete
  public/PG journeys pass for 0db576fc.

- Add server-owned remake/surrender votes and native menu/prompt controls.
  Remake is available before 3 minutes after a 90-second teammate absence;
  surrender starts at 10 minutes. Votes last 30 seconds with a 120-second
  failed-vote cooldown. Innocent remakes do not change ordinary career totals;
  a proved ranked leaver keeps the individual penalty. Protocol 15/core schema 8.
  Local verification: 608 real PostgreSQL tests, 183 shared tests, 12 vote
  runtime/policy tests and all-target native clippy pass. Both real public
  process scenarios pass, including all ten saved profiles/histories and
  stale/opponent vote rejection. Native kit execution/full CI and native visual
  proof remain pending. Portal presentation is saved in 8f6314b.

- Move the compact Home build label away from the bottom navigation. An actual
  unlocked RU 852×393 capture verified rating/placement display and exposed the
  overlap; the changed label position still needs a fresh native capture.

- Account for human connected/disconnected and AI-control
  time, with 90-second AFK/reconnect grace and sticky abandon status. Winning
  leavers lose rating and earn no XP; innocent losing teammates receive half
  the normal loss. PostgreSQL settlement records one incident and a persistent
  5-minute / 30-minute / 24-hour cooldown in the same transaction. Local store
  tests pass, including all 593 PostgreSQL/API/store/server cases. Native client
  tests and all 13 complete journeys pass in CI 42061098787. Player-caused
  unattended shutdown still penalizes proved abandons; host failure and duration
  caps are exempt. Native and portal history distinguish personal forfeits from
  team victory; API filtering, profile counters and rating graphs include the
  same penalty. Finding #34 is verified; production deployment remains pending.

- Correlate probe ready consent with the current search so a retained old view
  cannot starve search refresh and falsely penalize reconnecting survivors.
  The party scenario exercises this race for all ten replacement clients.

- Calibrate each player's first 20 rated matches with K=48, then use K=32.
  Choose the coefficient from the locked pre-settlement profile, independently
  for mixed-experience rosters. The full Ranked rehearsal checks exact awards;
  boundary, independent clamping and idempotent settlement are covered (#35).

- Public solo and party queues enter search directly with the profile card's
  preferred class and valid avatar; the allocated draft owns hero selection.
  Offline practice keeps its picker (#65).
- Home shows rating and the first 20 ranked matches on phones, links the
  trusted regional leaderboard and shows rating on the Ranked button. Placement
  count changes refresh the card even when rating is unchanged (#39).
- Lobby reconnection announces lost groups and restarted solo searches globally,
  including after stale party UI expired, once per new server epoch (#45).
- Preserve search age through mobile pauses of less than 60 seconds. Explicit
  match acceptance still expires after exactly 15 seconds; longer silent search
  entries expire at 60 seconds. Foreground mobile search/draft/loading/play keeps
  the screen awake. A long resume refreshes the same search before displaying
  ready state; live unanswered checks sound once and vibrate on iOS/Android (C3).
  Android vibration respects system haptic settings and safely tolerates an
  unavailable vibrator; it uses the already pinned JNI package.
  The process gate verifies retained FIFO after a 30-second pause and eventual
  60-second expiry despite continued signed Home heartbeats.

- Verify the native Russian 15-second match confirmation at 852×393: visible
  acceptance count, countdown and separate Accept/Decline controls. This is a
  desktop-rendered phone viewport; physical mobile checks remain separate.

- Add `make test-postgres-harness`: fresh API registration/device enrollment,
  300-client restart admission, native signed gameplay/reconnect, all public
  readiness/recovery/party scenarios and a full standard-rules Ranked win.
  Both native tests accept the general disposable database setting and reject
  unsafe overrides. Registration peers explicitly answer the 15-second ready
  check. Temporary private keys are removed and filtered-out tests cannot pass
  silently. CI passes all 13 stages and retains diagnostics without private keys (#31).

- Ranked draft exits now persist an exact profile/session cancellation even
  when the account cancellation packet is lost or throttled. Retired unplayed
  workers repeat the return-to-search signal without simulating gameplay;
  join deadlines also retire the worker. Nine survivors keep FIFO age and
  party membership, with no unplayed credit or collateral dodge penalties.
  Public process probes cover explicit Leave and silent disconnect (#43).
- The public probe ignores queued replies from its previous lobby socket after
  worker handoff. A deterministic stale-callback fixture guards authentication;
  failures print bounded client/draft/worker diagnostics for CI.

- Allocated workers accept an explicit rehearsal map only when both lobby and
  worker bind loopback; exposed listeners ignore it. A fast custom-map objective
  run verifies saved Victory with zero rating/XP, separately from the real
  standard-rules Ranked win. Existing local overrides remain stripped (#42).

- Headless fill clients can join the signed public lobby (`bots --public`),
  explicitly accept ready checks, authenticate again at the assigned worker,
  lock/load their hero and play with the existing legal lane AI. Throwaway keys
  stay in memory. `--exit-after-result` waits for durable results and each
  profile's history; an isolated loopback rehearsal checks all ten Ranked
  profiles, Elo and XP without changing map or gameplay rules (#40, #14).

- Commit gameplay activation to PostgreSQL before combat or income begins,
  separately from the allocation acknowledgement. A crash in the first seconds
  now recovers a played Interrupted match; an explicit pre-start cancellation
  racing the activation ACK still settles without career credit. The public
  probe covers every profile/history of a ten-human Ranked roster and supports
  an early crash before the ordinary ten-second checkpoint (#27, #41).

- Server SIGTERM/SIGINT handling finalizes an interrupted/aborted round and
  waits for a generation-bound fsync acknowledgement before exit, with a
  15-second stop budget. Lobby shutdown preserves independently running workers.

- RU monitor detects terminal result receipts pending for at least five minutes
  in lobby and worker outboxes, including unreadable receipts and bounded-scan
  overflow. Active match checkpoints do not trigger settlement alerts (C9).

- Match confirmation: every human has 15 seconds to accept this exact roster.
  No worker is spawned before unanimous acceptance; a timeout returns accepted
  players with their original queue age. Declines and missed confirmations have
  a persisted host-local cooldown (60/300/900/3600 seconds within 24 hours).
  Protocol 13 adds the signed ready answer and recipient-specific ready state;
  native client and server must ship together.
- Unplayed draft/loading allocations settle without matches, XP, rating,
  history or analytics credit. Casual loading timeouts replace only missing
  humans with bots while keeping survivor picks; Ranked timeouts abort for
  re-search. Draft shows the join deadline, Loading names missing players.

- Public groups now report who has not joined the search and continue with
  present members after 60 seconds without losing queue age (#18). Exact
  bounded two-team packing finds valid rosters such as 3+2 versus 3+2 behind
  older parties of four, instead of starving a feasible full match (#29).

- Product-completion work now tracks every remaining lobby finding and critic
  item sequentially in `docs/plans/TODO-LOBBY-2026-11-05.md`, including the
  previously deferred ready-check, fair-play, recovery and scaling work.

- Matchmaking readiness for the RU launch (LR-32 minimum, LR-35, LR-47, ADR-027):
  an allocation that ends before its match starts re-queues the other humans
  with their place and the client searches again with a notice; cancelling a
  found Ranked match costs a 60 s cooldown; a worker nobody reached aborts after
  60 s and a silent worker is killed after 20 s. The Ranked window widens with
  the wait (300 → 600 points, brackets merge at 5 min; parties stay one cohort).
  Ready 5v5 rosters take a scarce arena before solo bot games. Lobby caps:
  `OMOBA_LOBBY_MAX_WAITING` (1024), 4096 recent requests (`lobby_busy`), 2048
  endpoints/career clients, per-IP refusals answer `server_full`. Party views
  are no longer rebuilt on every presence heartbeat; party refusals, lobby
  failure codes, prematch resets and `not_completed` reach players as localized
  text. Leaderboard: career schema 6 index, `GET /v1/leaderboard`, portal page,
  opt-out (portal schema 11). RU kit: 16 arenas, `KillMode=process`, NAT-sized
  limits, `max_connections` check; `make verify-public-mvp`. Automatic returns
  survive the draft/loading screen without issuing a dodge, ready Ranked
  rosters keep their shared players, and the Chinese display subset covers
  the new translations.

- Creator tooling exports a game-owned Classic hero design policy beside the
  animation contract. All 17 bases stay explicitly unconfigured until reviewed;
  strict bindings reject `any`, wrong identities and stale hashes/revisions.
  Legacy v1 remains unchanged; native admission/C3 and rollout remain gates.


- Selected live enemy portraits now connect to the hero’s current projected
  position with a gold outlined line. Offscreen targets keep a clipped edge
  arrow; stale, hidden, dead and modal targets clear the connector.

- Phone top HUD: a smaller144×40 selected target and allied portraits keep the
  top edge together. Passive enemy death timers use a separate row below allies;
  live lock targets keep their right-side slots. Settings/chat sit together
  below the death row. The runtime layout has a fast renderer-free Rust contract
  test, including the avatar-drop regression and narrow-screen fallback.

- Mobile HUD interactions: the movement stick reanchors on a fresh lower-left
  press and keeps its base after release; the kill feed sits below purchases on
  the left. A selected visible enemy portrait shows a gold camera-relative
  direction arrow, with stale/hidden targets excluded and touch ownership kept.

- Mobile in-match HUD: compact reference-sized attack/skills and utility discs,
  larger independent touch regions, bottom-row Recall/Dash/Haste, an inward
  transparent joystick, shallow score ribbon and small settings/chat controls
  beside the minimap. Ally portraits, quick-buy art and ability detail badges
  leave more of the battlefield visible; desktop/menu scale is unchanged.

- Prepare iOS Universal Link return from the existing RU web sign-in flow.
  The main-nib delegate accepts only a fixed per-contour HTTPS return path;
  the signed enrollment and explicit in-game confirmation remain authoritative.
  Xcode/CLI domain entitlements and archive preservation are included. DNS/TLS,
  website publication, profile refresh and physical-device acceptance remain
  rollout gates. See [iOS links](mobile/ios/UNIVERSAL-LINKS.md).
- RU OneTap sign-in accepts the configured portal's exact root redirect in
  addition to its existing browser callback. The Account API still verifies
  PKCE, returned state and provider identity; website registration and signed
  game-first linking retain their existing semantics. No SQL migration or
  production activation is included.

- RU registration: website-first VK ID/OK/Mail.ru sign-in can create a default-stat
  profile and session; game-first linking preserves existing progress. Add portal
  migration 10 with a bounded registration function, reviewed-account device approval,
  separate status-poll quota, revoked-key race protection and provider returned-state
  validation. Native sign-in retries temporary failures without rotating its proof
  and validates completion before staging a key. A real portal/API/PG browser rehearsal
  and signed public-lobby game journey cover the critical path. Live VK app, hosting,
  DNS, release rollout and physical-device checks remain gates. See
  [registration](docs/registration.md).

- Browser practice: an additive Bevy/WebGL 2 renderer runs the existing OMOBA
  authoritative practice simulation in WASM, with seven standard classes, bots,
  the shipped Verdant 2D art, movement, Q/W/E/R combat, dash, recall, pause and
  restart. It has no socket, credentials, career writes or rating rewards.
  `scripts/build-web.sh` produces a lazy-loadable same-origin `/game/` bundle.
  Native simulation clocks keep the exact standard-library type. See
  [browser practice](docs/browser-practice.md) for build and scope.

- Native screenshot/demo launchers seed an isolated returning Global account-region fixture so their ordinary screen captures keep working after first-launch region confirmation. Existing fixture state is preserved; first-launch QA stays empty.

- 0.45.0: default native clients bind an account region (RU or International)
  before regional traffic, restore returning accounts automatically and isolate
  keys/state. Region changes require a cold restart; the restart screen stops old
  regional traffic. Lobby, account login, portal, legal documents, Ekza and purchase
  offers follow the bound region. Player-facing raw server configuration is removed
  in both contours. Native device replies identify their owning region and foreign
  replies are refused. RU dev uses a separate authority; dev also refuses the new
  RU production IP. No server deployment or public package is included. See
  [remaining RU release gates](docs/plans/ru-release-2026-10-28.md).

- RU market: the Russian servers move to the owner's **omoba.ru** domain
  (registered at REG.RU): `https://omoba.ru` is the RU portal and landing (VK ID
  callback `https://omoba.ru/api/auth/vk/callback`), `https://account.omoba.ru`
  the Account API and `lobby.omoba.ru:4000` the lobby. `scripts/markets.py` (zone
  `omoba.ru`), the RU host kit, Caddyfile.ru and the docs use the new names; no
  `*.ru.omoba.io` name remains. `omoba.ru` is now a production zone wherever a
  contour is checked: a dev build refuses it (client `endpoint_allowed_for`,
  `release.py`), and so does the dev host tool. RU builds made before this change
  baked the old names and must be rebuilt.

- Game contract: OMOBA describes what creators may make for it as an Ekza Game
  Protocol document, `shared/assets/catalog/game-contract.json`
  (`ekza.game-contract.v1`, profile `omoba.character.v1`, CC0-1.0): 107 animation
  slots keyed by gameplay identity (101 customizable), 18 targets with their
  checklists and character offers, the default the game plays in every slot and
  the rule table a custom clip must pass, tuned against the 57 shipped motions.
  Generated from the game's own rows, kits, motion library and engine constants
  (`OMOBA_WRITE_GAME_CONTRACT=1 cargo test -p client --lib game_contract_is_current`,
  then `scripts/export_game_contract.py`), with its JSON Schemas, 45 package and
  12 contract conformance fixtures (`scripts/build_game_contract_fixtures.py`) and
  notes on each hero's asset needs for GP5. No engine behaviour changes. See
  [the reference](docs/game-contract.md).

- Documentation: a current architecture set in `docs/architecture/` (system and
  deployment, identity and accounts, protocols, data, build and release,
  methodology, an ADR log) written from the code and fact-checked against it, and
  the launch-readiness plan `docs/plans/launch-readiness.md` (66 specs in three
  milestones from an audit of matchmaking, ranked, bots, operations, client,
  community, security and the RU launch). The RU server kit is marked not
  deployable until its blockers are fixed (LR-02: the portal sends no ingress key
  outside the dev contour). The DEV Account API activation now expects portal
  schema 1–7. The 2026-09-25 architecture snapshots are marked historical, and
  stale passages in supporter.md, the Account API README, CONTRIBUTING.md and the
  VPS README are corrected. See
  [the session note](docs/progress/2026-10-24-architecture-and-launch-readiness.md).

- Markets: one build per region (`docs/markets.md`). `shared::market` bakes
  `OMOBA_MARKET` (`global` default, `ru`, `cn`) and `OMOBA_FEATURE_EKZA|SUPPORTER|
  VK_SIGN_IN` overrides into every crate; an unknown value fails the build.
  `scripts/release.py --market ru [--feature NAME=on|off] [--account-api URL
  --portal URL]` compiles the market's lobby, Account API and portal, names
  packages `Omoba-<v>-ru-*` in `dist/v<v>-ru/`, packages only the market's
  platforms (RU: macOS, Windows, Linux with the RU Account API, Android as
  `space.ekza.omoba.ru`), and refuses another market's servers; `markets`,
  `preflight` and `catalog` commands and `make release-ru*` targets support the
  RU release. `ops/vps/ru/` holds the RU server units, Caddy ingress and env
  examples. CN stays blocked until it has servers and sign-in providers.
- Sign in with VK ID (VK, OK, Mail.ru) for markets with `vk_sign_in`. The Account
  API (portal schema 7) exchanges the portal's authorization code itself and keeps
  a VK user only as an HMAC under `OMOBA_SOCIAL_SECRET`. A linked VK account signs
  the website in; an unknown one registers without creating a game profile and
  is linked only when the game confirms with its active device key
  (`POST /v1/auth/social/link`). In the game, Profile → «Войти через VK ID» opens
  the portal's `/connect?code=…`, checks the request every three seconds, then
  links this profile or switches to the VK account after a restart. Free-market
  Account API builds serve no Supporter or Ekza library route and refuse billing
  settings. See [the session note](docs/progress/2026-10-24-market-profiles.md).

- Market builds are gated at compile time. A build without Ekza (`OMOBA_MARKET=ru`
  or `cn`) starts no Ekza store, account link, wallet pairing or community
  sculpture, pins closed loopback registry and passport endpoints (ignoring
  `OMOBA_REGISTRY_URL`/`OMOBA_PASSPORT_URL`) and shows no Studio, wallet, Ekza
  library or market UI in Collection, hero select and the draft; a saved Ekza
  weapon falls back to the class default. Its server admits no protected avatar
  or `ekza-` weapon and makes no registry or passport request. A build without
  Supporter registers no Supporter or StoreKit plugin and hides "Support OMOBA".
  First launch opens in the market's language, and a non-global market keeps its
  settings in `omoba-bevy-<market>[-<contour>]`. The global build is unchanged.
  See [the session note](docs/progress/2026-10-23-market-gating.md).

- The Ekza rendition builder (`scripts/ekza_build_rendition.py`, profile
  `desktop/humanoid-glb-v1`) now bakes idle/walk/attack/cast/death onto VRM 1.0
  (`VRMC_vrm`) sources instead of failing with `build_failed: no VRM extension`.
  VRM 1.0 thumbs follow the client runtime naming, and the rendition is turned to
  rest facing -Z like VRM 0.x avatars. VRM 0.x renditions are byte-identical; a
  model declaring both VRM versions is refused. The local import
  (`scripts/convert_vrm_to_glb.py`) applies the same VRM 1.0 turn. The runtime
  humanoid rig now requires uniform scale only on humanoid bones and their
  ancestors (accessory nodes with exporter roundoff no longer reject an avatar),
  and a VRM model whose runtime rig is rejected plays its embedded clips in matches
  instead of standing static. See
  [the session note](docs/progress/2026-10-22-vrm1-rendition.md).

- Add a guarded DEV Account API host setup with persistent private credentials,
  a restricted HTTPS ingress and exact-revision activation after database migration.

- OMOBA Dev now includes its own Account API and player portal defaults on desktop,
  iOS and Android. DEV account traffic rejects production runtime overrides; the
  DEV Account API uses DEV Registry/Studio for library consent. Game-server
  updates preserve an explicitly enabled Account API database login.

- Dawnweaver reference pass. **Horizon Ray now burns hardest along its centre**: full
  damage within 0.35 of the axis, easing to 60% at each target's graze point (damage
  80 at the centre, 48 at the edge; previously a flat 72). Radiance detonations and the
  re-applied mark keep their full value. The caster stands still through the 0.8 s
  windup so the ray leaves from the hero who warned it (proposed for owner review), a
  late server tick can no longer swallow a due ray, a fully intercepted spell no
  longer arms Radiance, and marks include the team damage buff. Receipts carry
  additive `core_hit` / `radiance_burst` flags. Presentation: a drawn core band that
  matches the damage core, stronger core hits, a Radiance pop, a release afterglow,
  charge and two-hand release motions, the lane facing kept through the release, an
  audible charge telegraph for every listener, new synthesized beam/core/burst voices
  and lane-gained release audio. Direction skills that ignore aim distance send the
  far point of the aimed ray. Bots hold the Luminous Field, spare towers and lead the
  ray. Catalog `standard-kits-8`, gameplay `dawnweaver-2026-10-11-reference`; matching
  client and server required. See [the iteration record](docs/progress/2026-10-11-dawnweaver-reference.md).
- Fix desktop aiming of held direction skills (reported on Wildspark's Last Spark on
  Linux): the aim lane and the cast now read one mouse aim. Moving the cursor outside
  a windowed game mid-hold keeps the last aim instead of firing along the hero's facing;
  losing focus mid-hold (Alt+Tab, the desktop overview) cancels the hold instead of
  casting; a controller (or a Linux joystick-class device) can no longer take the aim
  off the mouse while a skill key is held; a same-frame key-repeat pair no longer
  releases the cast early. A desktop first cast with no cursor aim is refused with a
  one-line hint instead of flying along the hero's facing (recasts that ignore the aim
  still go out). Touch and controller casting are unchanged; no protocol or
  gameplay change. See [the investigation](docs/progress/2026-10-11-desktop-aim.md).

- Hero aura orbits now use continuous, feathered ribbons with bright heads,
  a gentler body glow and one counter-rotating orbit. The 3D effect uses 23
  elements instead of 35; counted geometry drops from 13,056 to 1,632 triangles
  per aura. Shared static meshes need no per-frame geometry uploads, new lights
  or dependencies. The separately depth-sorted 2D fallback stays at 35 elements.
  Server-owned eligibility and cleanup are unchanged. Local 5v5 practice captures
  verify the 23-element effect on a moving Agnes and its removal after revocation.
  A short desktop frame-time comparison at VSync 60 is recorded separately; it
  does not measure isolated GPU cost or mobile performance.

- Monthly Hero Supporter recognition: a refined cosmetic aura, lifetime credit
  for unique verified monthly support periods, optional public acknowledgement,
  and a paginated supporter directory linked to privacy-aware game profiles.
  Expired support remains credited; refunds and payment replays cannot inflate
  it. Existing server authority and Apple/Solana provider gates remain in place.
  Includes a new Account API migration; deployment and real payment-provider
  activation are separate operations. See [Supporter operations](docs/supporter.md).

- Community sculpture pilot: a Registry-approved, temporary 3D placement beside
  the Wendigo pit, with bounded hash-verified downloads, expiry/revocation, and
  an original waving lucky cat. Click/tap the sculpture to read its moderated
  title, credit and optional multiline description in a scrollable modal; input
  stays blocked through opening/closing gestures and authorization loss removes
  stale information. The GLB animation continues while reading. No objective or
  collision changes. The linked
  Web/Studio workflow is free; cryptocurrency payments remain disabled.
  See [runtime and local verification](docs/community-sculptures.md).

- Shared **Omoba Dev** Xcode scheme for Run and Archive: separate app identity,
  DEV icon and dev lobby, protected against stale local contour/server settings.
  iOS release tooling selects the matching scheme; linked worktrees share the
  primary Cargo cache. See [dev quickstart](docs/dev-quickstart.md).

- Connection profiles and the OMOBA Dev app ([docs/connection-profiles.md](docs/connection-profiles.md)).
  **Production builds have no server selection at all**: the party lobby's server
  field, the Home/phone SERVER button and the Beta/Local presets are gone, and a
  `game_server_addr` saved by an older build is no longer read; desktop developers and
  self-hosters override the lobby, registry and passport with `GAME_SERVER_ADDR`,
  `OMOBA_REGISTRY_URL`, `OMOBA_PASSPORT_URL` (phones read none; the dev app ignores a
  production one). **Dev-contour builds**
  get a Connection panel (kit modal; Home and Party → Connection) with three profiles,
  each one button for lobby, Ekza registry, market, Studio and passport: Dev (default:
  `lobby.dev.omoba.io:4100`, `registry.dev.ekza.io`, `app.dev.omoba.io`,
  `studio.dev.ekza.io`, closed passport), Local (loopback `:4000`/`:8018`/`:3010`/`:5188`)
  and Custom (typed lobby, optional registry; production refused). A switch is confirmed,
  saved, and applies at the next start (desktop: Restart now); Home shows the running
  profile beside DEV. Each profile keeps its Ekza link, store caches and match-resume
  hint in `profiles/<profile>/`. The dev app now also exists on phones:
  `scripts/release.py build ios|android --contour dev` makes `space.ekza.omoba.dev`
  ("OMOBA Dev", DEV-ribbon icon from `scripts/make_dev_icons.py`), which installs beside
  `space.ekza.omoba.beta`; the release workflow builds the dev APK. `PROTOCOL_VERSION`
  is unchanged.

- DEV contour polish. A dev-contour build shows a `DEV` badge (kit badge,
  `common.contour_badge`) beside the Home title and under the match score strip, and its
  Collection and draft hints name `app.dev.omoba.io/market` instead of the production
  market: the dictionaries now hold `{market}`, filled from the build's contour.
  Production builds look the same as before. A saved Ekza connection is now restored at
  startup, in the background, rather than when Collection, hero select or the draft
  first opens.

- Wildspark skin sets and "My Ekza library" weapons. One static `handheld-glb-v1`
  GLB can carry both Wildspark guns (`WildsparkSetRepeater` / `WildsparkSetLauncher`,
  [authoring guide](docs/wildspark-skin-sets.md)); the game shows the variant for the
  replicated weapon mode and moves only that variant's rotor or slide. Two sample sets
  (Candy Neon, Scrap Punk) are in `assets-src/skins/wildspark-sets/`, built by
  `scripts/build_wildspark_skin.py`; they reach players only through Studio. Collection and
  the draft list the connected account's weapons first as "My Ekza library" (claims made
  on `app.omoba.io/market` appear without a restart), and avatars in the library carry
  the same name. Studio items show the registry's attribution line next to creator and
  licence. The picked avatar is remembered across restarts. The server logs one line per
  Ekza handheld/avatar admission decision. Signing out of Ekza in the game also ends
  that link on the registry, in the background and best effort, and a new pairing ends
  the saved link it replaces, so reconnects no longer pile up active links. Needs
  ekza-bevy-sdk `d18ec72` (`AccountSession::assets`, `disconnect`, store attribution);
  free items stay server-admitted by approval; `PROTOCOL_VERSION` stays 11.

- `make sdk-pin-check` checks that the `ekza-bevy-sdk` commit pinned in `Cargo.toml`
  and `Cargo.lock` is on a branch of the SDK's GitHub repository (`SDK_BRANCH=dev`
  requires it merged there). A commit known only to a local `~/.cargo/git` cache builds
  on that machine and fails CI and fresh clones. Tooling only; not part of `make check`
  because it needs the network.

- DEV contour: `scripts/release.py build … --contour dev` makes desktop tester packages that
  point at the dev lobby (`lobby.dev.omoba.io:4100` on the dedicated dev VPS) and
  `registry.dev.ekza.io`. They are named `…-dev-…`, keep settings, session and caches in
  `omoba-bevy-dev` instead of `omoba-bevy`, and are titled `OMOBA DEV` / `Omoba Dev.app`.
  Dev builds use a closed loopback passport instead of the production `avatar.ekza.io`,
  and at run time they offer an **OMOBA Dev** preset and refuse the production lobby in
  every address they validate (typed, saved, `GAME_SERVER_ADDR`, match allocations).
  `--registry` and `--passport` bake those origins for a build. No build, including the
  iOS archive, inherits a compile-time setting from the shell (`OMOBA_DEFAULT_*`,
  `OMOBA_ACCOUNT_API_URL`, `OMOBA_PORTAL_ORIGIN`, `EKZA_DEV_HTTP_HOST`). `release.yml`
  gains `registry` and `contour` dispatch inputs. `ops/vps/omoba-lobby-dev.service` and
  `ops/vps/dev/lobby_dev.py` install the dev lobby (UDP 4100/41100) on `vds-dev` with
  dry-run, production refusals and rollback. The lobby gets its own career database
  `omoba_dev` in the dev Supabase Postgres on that host, because a public lobby needs one
  to start and to match players: roles, database and schema are created on the host, and
  the password is generated there into a root-only file. Production builds, the production
  unit and protocol are unchanged.
- `make release-all` builds macOS, Windows (cargo-xwin cross-build), Linux (Docker,
  offline fallback), a universal Android APK and a signed iPhone archive on one Mac;
  `make release-publish` pins the packages to IPFS and verifies the gateway copies.
  An iPhone export refused on the command line now hands the kept archive to Xcode
  Organizer instead of failing. Release tooling only; no game, protocol or CI change.

## [0.50.0] - 2026-12-23

### Changed

- Choose a mode on Home and start it with Play. Heroes, Appearance, History
  and Party each have their own entry. Offline practice stays available when
  the service cannot be reached.
- Inspect a hero and all four abilities beside the roster. A small star saves
  a favorite. Switching roles or backing out leaves the saved choice alone.
- Browse the shop with your gold and equipped items in view. Return to the
  field from the menu without scrolling past the settings.
- Keep lane choices visible while browsing draft picks. Review both teams
  and the result before playing again or returning to Home.

### Fixed

- Fit portrait rows to the space available on short landscape screens and
  keep the last hero reachable. Match Score fits both five-player teams.
- Keep both teams visible through countdown and loading on phones. The
  match opens directly from the roster without flashing a connection screen.
- First-match tips leave the field visible on phones. The complete guide
  remains available from the menu.
- Reset camera settings separately from graphics and return to the menu
  that opened Settings.

## [0.49.1] - 2026-12-23

### Fixed

- Show a retry option if the region lookup worker cannot start on first
  launch. The player still needs to confirm the suggested region.
- Prevent a deadlock when entering a match on Android.

### Changed

- Home distinguishes offline modes and can show dismissible regional news.
- Updated servers let active matches finish and extend late-game respawn
  times. These changes require a server update.

## [0.49.0] - 2026-12-21

- Save a favorite hero from Home. Practice, direct play and draft share
  17 portraits and role filters. Changing your match pick leaves your
  favorite and custom profile artwork intact.
- Preview seven expressions and remember a look for each hero on this
  device. Reduced motion pauses animated faces. The results screen offers
  a shortcut to make the hero you just played your favorite.
- On compatible updated servers, casual groups with at least two human
  players get 15 seconds after picks to adjust their loadout. Solo practice
  starts without this extra wait. Ranked keeps its own pick rules.
- Read mobile nameplates more easily in a crowd. Gold marks your health,
  green marks allies and red marks enemies. Mana stays blue.
- Keep imported Studio animation clips alongside the standard game slots.
  The approved Cherry rendition is restricted to Wildspark and still
  requires catalog availability and access. No unlock is included.
- Block chat for the current match. Reporting, persistent blocks and
  account deletion requests depend on regional services and account state.
- Load reviewed Verdant scenery against the authored map while keeping
  collisions in place. Studio skin bindings survive changes to display names.
- Try touch controls and standalone 3D practice in the separate browser
  client. The map editor can preview forests and select objects in 3D.
- Keep iOS profile navigation native and display authorized match auras
  without opening checkout. The separate RuStore build uses Russian
  services. The GitHub APK is the standard Android playtest build.
- Find player guides and art contribution instructions in the README.
  Maintainers can check regional availability and the release contract
  with the new product health tools.

## [0.48.0] - 2026-12-19

- Choose one of seven animated masks in Avatars → Face. The selection
  follows your hero in the collection, lobby and match on this device.
  Models need an `OMOBA_Face` display. Photos and the black mask remain available.
- Import an Ekza face animation on desktop. Ekza Bevy SDK 0.10.0 validates
  the file, draws each frame and plays the loop without a network connection.
- Add Face Studio to the companion portal for Ekza-enabled markets. Creators
  can edit frames, download JSON and submit a design for review once the
  matching portal and Account API are deployed.
- Operators need Account API schema 15 and the updated portal grants for
  submissions. Review [the workflow](docs/animated-faces.md) before rollout.
  This release leaves the match protocol unchanged.

## [0.47.0] - 2026-11-24

- Give public Casual PvP and vs Bots rosters 30 bot personas with bundled
  portraits, visible bot labels, and lane duties assigned by the server.
  Each arena draws its own roster.
- Let bots greet the match, congratulate a connected teammate by name after
  a confirmed hero kill, and close out the game in Match chat. The server
  limits the frequency of these lines, and the usual mute controls apply.
  The client displays the lines in English, Russian or Simplified Chinese.
- Keep the separate Ranked ready check and human-only Elo policy. Casual PvP
  can fill vacancies with bots after 30 seconds and uses the existing casual XP.
- Show bot roles in draft and keep avatar and role negotiation advice focused
  on human teammates.

## [0.44.0] - 2026-10-10

### Community Beta 1 — first GitHub release

- First tagged GitHub release, `v0.44.0` (pre-release): Windows x64, macOS Apple
  silicon, Linux x64 and a universal Android APK, all starting on the public test
  server, with SHA-256 checksums, the compatibility manifest and per-package source
  commits. iPhone and iPad testers join through TestFlight. The same packages are
  mirrored on IPFS and linked from omoba.io.

- Fix the Linux client freezing the desktop after audio trouble: cpal 0.17 spun its
  realtime ALSA thread when PipeWire reported `POLLERR` (xrun or suspend), flooding the
  log with "`alsa::poll()` returned POLLERR". A vendored cpal 0.17.3 now recovers the PCM,
  stops on a disconnected device and backs off repeated failures
  (`third_party/cpal-0.17.3/OMOBA-PATCH.md`). No gameplay or protocol change.

- Add `make android-diagnose` for app-scoped launch evidence, installed version,
  device ABI and graphics capabilities. Correct Android compatibility guidance:
  Android 12 meets the OS minimum, while ABI slices do not provide a GPU fallback.
  This tooling change does not modify the shipped client or diagnose an unseen device.

- Add the community class workshop bridge: export compiled rules for 12 modular cores/48 skills, validate named build documents through the shared resolver, and import them into local Combat Test. Extend the existing Account API with private versioned build storage and encrypted, owner-bound Ekza library consent; public/ranked admission is unchanged. The companion portal provides the editor, previews, account saves and portable downloads.

- Add the first creator-catalogue bridge: a deterministic class/skill/asset requirements export, content-addressed licensed handheld references and offline Blender thumbnails. The companion portal can browse the snapshot and prepare revision-pinned contribution briefs. Exact requirement approval, cosmetic sets and runtime replacement of projectiles/props remain future work; no gameplay or network protocol changes.

- Planning only: record the [Studio class/skill asset requirements backlog](docs/plans/studio-skill-asset-catalog.md), with shared web catalogue, artist briefs and a two-gun Wildspark cosmetic-set example. No API or gameplay implementation.

- Reconcile the creator export with Wildspark reference models: separate its default repeater from Riftshot, describe the active rocket GLB, pin client attachment evidence and retain projectile/prop upload limits.

### Wildspark reference iteration

- Original detailed repeater, launcher, finned rockets and hinged trap models; accepted-action barrel rotation, recoil, socket muzzle flashes, aimed W and underhand trap placement. Other class defaults retain their models.
- Last Spark accelerates from 18 to 45 m/s, with timestep-stable flight and a corrected lifetime. Distance scaling and per-victim missing-health damage support a five-target finisher; rocket-mode attacks still charge 4 mana only when accepted.
- Replicate the visible detonation centre/radius and effect identity on blast receipts. Draw one staged explosion across all victims, including a shielded detonation without damage numbers; keep fog filtering and silent projectile disappearance.
- Gameplay revision `wildspark-2026-10-09-reference`, catalog `standard-kits-7`; matching client/server required. Linux production and the locally built Windows candidate are recorded in [the delivery report](docs/progress/2026-10-10-release-044.md). Physical Windows testing remains outstanding.

### First-match guidance

- Improve the first match with an objective-first guide, loading tips navigable by buttons or a single-finger swipe, and a remembered beginner-tips switch in Settings → HUD. Keep advice arrows inside narrow desktop windows. Compact creature health bars, reduce melee/hit/tower sound gains, and use a closer default phone camera while preserving saved zoom choices.

### 0.44.0 candidate — mobile playtest quality

- **Class visual identity (presentation v2).** Each of the 68 skills and 17 basic attacks has its own staged presentation, read from data: a cast accent, a motion from the shared library, a body drawn from replicated geometry, a hit recipe and a voice. `client/assets/config/skills.skillfx` is schema 2 with 68 skill rows, 17 class themes and 17 basic-attack rows; the file refuses the legacy `effect` field, a row without `cast` or `sound.cast` and a registry without a basic row for every class. The shared effect styles, the common cast puff and the built-in basic-motion table are removed. An identity test keeps any two skills from sharing motion family, body and impact, and the 68 cast voices distinct. Authoring vocabulary: [docs/skill-vocabulary.md](docs/skill-vocabulary.md); contract, per-skill table and capture commands: [docs/combat-cosmetics.md](docs/combat-cosmetics.md).
- Skill motions: the shared CC0 motion library grows from 20 to 55 clips. The 38 new ones are derived from the checked-in sources by an exporter table (no new download or licence); `interact`, `pistol_reload` and `roll` are retired. Rows choose clip, playback rate and start; a windup is held for as long as the hero's own telegraph exists. Horizon Ray and Horizon Wave keep their windup pose and facing through a basic attack or a recast, release once when the warning fires and never on a warning that merely vanished. Backstab plays a re-keyed stab whose contact pose comes 0.11 s into the clip.
- Presentation stays honest about the server: hit bursts, links and numbers are drawn only for accepted combat receipts; status visuals (stun, root, parry, shield, mark, brittle, concussion, slow, camouflage, forging) are mesh shapes read from replicated flags; drawn boundaries equal replicated geometry in 3D and in the flat view; an effect that disappears is not drawn as a hit; nothing of a hero in fog is drawn or implied. A hit by a hero the client cannot see is a burst without a direction, drawn and heard once.
- Legacy kits are no longer "rockets": Warrior and Warden basic attacks throw no blade (a short reach streak follows the server projectile), every legacy projectile ability has its own flight form, the Wildspark launcher round is a tumbling brass canister and the rocket model belongs to Last Spark alone. Arrows, blades, claws, bullets, rockets, tower and minion bolts no longer leave a glow puff; effect and projectile parts cast and receive no shadows; the rocket ground mark has the replicated radius (was 2.6); a large blast runs out as a shock wave instead of a standing ring.
- Aim previews are drawn from the server rule for all 48 modular skills: capsules for Horizon Ray, Horizon Wave and Winter Divide, narrow dagger corridors to the aim point, real radii for rings and sectors, dash and blink landings, unit picks, the cage pentagon and the wall bar; self casts are previewed; recast windows show what the recast does or nothing.
- Per-skill voices from the existing samples: each row plays a sample at its own speed and slice, with up to two later notes for the local hero's own action. No audio file or manifest entry changed. Bluff's sound now follows distance like every other cast voice.
- Flat (Sprite2d) view: outlines are the exact replicated boundary (capsule, sector, collapse ring with a progress ring) in the skill colour; accents sit at the hero and follow the accepted facing; a wall that has stopped a projectile shows a crack.
- Other visible changes of the pass: a forced displacement (kick, hook, pull) leaves skid furrows instead of the cyan dash line; area fills are a tint of the skill hue; the amber haste read also shows for skill and passive speed buffs; the Edgeweaver's vital sides are diamond outlines; Rift Step's hit is a dark diamond in a violet glow held within 1.5 units of its receipt, smaller on screen than the ring it replaces; an effect without an authored body keeps its outline in 3D.
- Presence tuning against the old look, data only: Wandering Ember is a deeper amber orb with a larger toss accent and wider flames (its release still measured 0.87 of the old look's changed-pixel area and measures 0.98 in three trial runs after the change, level); the basic-attack hits of the Veilstalker and the Cinderforge have more pieces, a longer life and a dark lead (a dark violet crescent; soot in both slots). No motion, body archetype or impact kind changed. Basic-attack hits of the Warrior, Mage, Ranger, Orbitwright and of the launcher round stay pale.
- Fix a remote hero that stood still but animated a sprint on the spot: the animation driver now runs after network grounding.
- Northwall shows what it stops. Each intercepted projectile lights the wall, pops a star on its keystone and throws chips along it; once the first, free block is spent the keystone stands broken for the rest of the wall's time. The picture names no side and no place of the hit: the server replicates only how many projectiles were stopped.
- A Fault Line pillar whose owner has died still crumbles when its time ends, instead of vanishing.
- Fix skill mechanics that contradicted their own descriptions (authoritative; no catalog number changed, and two of the fixes are rule changes that await the owner's decision: the Anchor Step self shield and Rift Seal on structures): Patient Curse, Fourfold Duel and Orbital Guard no longer fail when a minion, neutral or structure stands nearer the aim than the hero; Thunder Kick cannot be spent on a tower; a root now stops the Echo Strike and Iron Hook recast dash and no longer blocks the Anchor Step lifesteal recast; Thunder Pulse offers its recast only when the pulse hit someone; a Thorn Volley recast turns the hero to the unit it strikes; Iron Hook never drags a close catch past the caster; Rift Seal marks the first unprotected enemy structure, as its text says; Sheltering Leap and Anchor Step no longer grant the caster a double shield on a self-pick.
- Fix effects that undid themselves: the orb's leash return hits each enemy once, Orbital Field no longer cuts a longer haste, the orb's guard aura no longer replaces a stronger defense, and Winter Divide and Orbital Field no longer cut the same caster's longer slow (Winter Shard) short.
- Replicate what the server really does: the Fault Line pillar stays visible for as long as it blocks, also after its owner dies; the Furnace Breath telegraph follows the caster until the blast; Northwall publishes how many projectiles it has intercepted.
- Team vision: switching weapons with Switchfire no longer reveals a concealed Wildspark. A hit dealt by a hero the victim's team cannot see (a trap left behind, a shot from fog or grass) now reaches the victim with a burst, a number and a sound; the attacker stays unnamed and unlocated.
- Practice bots use self skills by need: a heal only at low health, the largest first, and a mana restore whenever the bar can hold all of it, so Mage and Cleric bots no longer starve at a healthy bar or waste the restore while dying.
- Correct four description strings (English, Russian, Simplified Chinese): Frost Lance is not piercing, Longshot has the longest reach of the ranger kit rather than of any kit, and the Backstab and Lethal Blow rear multiplier applies to enemy heroes only.
- Field Dressing and the other six self casts of the legacy kits (Battle Rally, Mana Surge, Renew, Divine Favor, Guardian's Blessing, Barkskin) no longer stop a hero that walks to a clicked point or along a minimap route.
- Mountain Echo offers its recast only while the Cinderforge stands within 4 units of its colossus, which is when the server accepts it; outside that gate the slot shows the cooldown that is really running.
- Rift Step onto a point the server does not allow (forest, map edge, a structure, a risen Fault Line pillar) is refused before it is sent, with "Cannot blink to that point: it is blocked."; the hero keeps walking and no cooldown is predicted.
- Guiding Lantern: the "Take lantern" prompt appears only when the server would accept the request (the ally can move and the Chainkeeper is alive within 24 units).
- Orbital Guard and Sheltering Leap aimed at a point with no ally are refused before they are sent, with "No allied hero at that point. Aim at a teammate or at yourself."; before, the server dropped such a cast without a word after the client had stopped the hero and flashed the cooldown.
- Touch and controller: a tap on Sheltering Leap leaps to the allied hero lowest on health in range, else to the nearest allied minion, else shields the Frostguard where it stands; a tap on Orbital Guard sends the orb to the nearest allied hero in range, else brings it home. A press without the right stick uses the same choice, and the held preview shows that ally.
- Aim previews of Fourfold Duel, Patient Curse and Orbital Guard mark the hero the cast goes to when a minion or a tower stands nearer the aim; the Thunder Kick preview ignores towers.
- Capture tooling: `scripts/capture_standard_skills.py --phases --offscreen` takes three state-gated stills per skill on a hidden window and judges them against the registry (`--flight`, `--aim`, `--interleave`, `--displace`, `--block`, `--mixed-recipe`); `scripts/build_skill_contact_sheets.py` builds class sheets and a look-alike report. See the [iteration note](docs/progress/2026-10-09-class-visual-identity.md) for what was verified and what was not: stills of one English 1280×720 desktop viewport only, no physical device, no phone frame time, no multiplayer session with people.
- Replace the empty startup screen with a boot splash: the Verdant arena artwork, the OMOBA title, the running build label and a status line with real progress of the startup interface and world assets. It holds for at least 1.4 s, never beyond 15 s, keeps the menu inert while it is up (including the Escape and help keys), then dips through the base colour into Home. English, Russian and Simplified Chinese. The iOS launch screen now uses the same dark base colour instead of the system background (white in light mode) in Xcode and TestFlight builds; bundles from `make iphone` do not compile the asset catalog and keep the system background. Desktop launcher sessions keep the splash when they set the asset path, match mode, team size and `OMOBA_DEBUG_UI=0`. Harness, capture and enabled debug-UI launches keep starting without it.
- Turn the forest painting below the island upright for the gameplay camera (a 90° counter-clockwise turn as seen from the home side). It was drawn sideways, and mirrored tiling made it point the opposite way on the other half of the map. One upright tile now covers everything the camera can reach, lengthened in depth to cancel the camera pitch; trees appear about twice as large as before.
- Keep the iPad iPhone-layout preview on. A UIKit device-orientation notification (face up, face down or portrait tilt of a hand-held tablet) ended it although the landscape interface never rotates; only a real host geometry change, leaving the foreground, the toggle or the native return button end it now. A window frame UIKit lays out again is put back up to five times in two seconds and twenty times per preview, and every end is logged with its reason. Verified against UIKit in the iPad simulator, not on a physical iPad.
- Restore the UI screen-map script test (`make check`): map the eight offline-harness frames added with the mist, debug-tools and rematch captures, and list the new splash capture harness.
- Surround the Verdant island with original Higgsfield-generated forest scenery below its cliffs; package the texture for fully offline play. No navigation or playable-area expansion.
- Utility Dash blinks through intervening trees, walls and structures, with a shared safe-landing search for authority and aiming preview. Blocked destinations shorten the blink; bounds, control gates, cooldowns and replay protection remain enforced.
- Fix offline Victory → Play Again repeatedly restarting the new round: discard the delivered rematch command during round-input reset, and accept offline rematches only from Victory. Regression drives two complete UI rematches and checks authoritative player/bot movement.

- Historical account receipts no longer open Match abandoned on login or interrupt another screen; explicit Home navigation wins over late match results.
- Remove duplicate button fills behind textured frames. Pin collection filters above clipped catalogue scrolling, center avatar tiles, enlarge phone previews and hide their crowded animation strip. Unify pause/debug action dimensions and use available tablet height.
- Fix the remaining centered square on iPad: the separate 256×256 battlefield edge-mist image now stretches to the viewport. Center Home build information in a reserved footer below the ornament and above the mobile gesture gutter.
- Correct Bevy 0.19 image geometry: stretch world/minimap fog to its full UV extent, removing the centered dark rectangle and clear edge strips; draw decorative UI frames around padding so debug toggle labels/status retain their 16 px insets.
- Remove screen-space brush dark spots that painted over trees; reproject world fog when the camera moves. Concealed local avatars retain material depth/cutouts with a cool muted tint and eye-off indicator instead of exposing inner meshes through alpha blending.
- Measure render submissions over monotonic time for the FPS readout, independently of simulation timestamps; this is not a physical-device 120 FPS guarantee.
- Separate bot/round-start spawns, widen Wildspark's rocket collision radius from 0.70 to 1.05 m, and add distance-sensitive touch precision shared by aim preview and release.
- Add the finite Wind → Stone → Flame dragon sequence: first at 90 s, next 75 s after the previous kill; team rewards last 180 s (+8% movement, +20 armor/resistance, +12% damage). The Wendigo objective remains separate.
- Coordinate protocol 11, catalog standard-kits-6 and gameplay combat-2026-10-08-mechanics. Both client and server must be updated together; this candidate has not been deployed or distributed.

## [0.43.0] - 2026-10-05

- Upgrade the current game and Ekza SDK integration to stable Bevy 0.19.1 with Rust 1.95.0; preserve the consolidated 0.42 combat, map, Nexus and asset lifecycle work.
- Migrate legacy GLB scene types to world serialization, pixel fonts and packaged font sources to typed text APIs, material mutation and UI stack/input APIs. Preserve original GLB scene labels and mobile pixel sizing.
- Update existing CI/iOS/release workflow Rust pins with explicit owner approval. This engine change does not deploy Beta or upload a mobile build; physical-device performance still requires measurement.

Historical deployment note for the 0.42.0 iteration: Beta and uploaded iOS were 0.41.0 (20), protocol 9. Check release/deployment records for current distribution status; the compatibility handshake intentionally rejects incompatible peers.

## [0.42.0] - 2026-10-05

- Repair Adventurer contact melee, point-blank aiming, rejected predicted cooldowns and final-hit receipts; tune dagger damage and distinguish Wildspark single-target repeater fire from splash rockets.
- Add bone-attached ranged weapons and an original animated Verdant Dragon. Animate the three nexus rings independently and shorten base-side guard tower silhouettes.
- Add practice-only zero cooldowns and disposable moving/attacking targets, with a scrollable phone debug menu.
- Release gameplay input after successful chat, keep native text-editor events responsive, and preserve Victory across late abandonment/empty-roster teardown.
- Show public enemy death countdown portraits without leaking hidden positions; remove redundant shimmering ground triangles and play confirmed enemy attack sounds even when a shield absorbs the hit.
- Compact the shared arena by 20%, narrow the river, expand to ten jungle camps, add fire/ice on-hit rewards, color minimap camps, move forward tower tiers and proportionally reduce tower coverage. Correct tree-blocked bot approach goals and occupied lane-corner progress.
- Remove brush fake-shadow layers that overlay canopy and shimmer. Release contract: protocol 10, catalogue standard-kits-5, compact geometry v2, gameplay combat-2026-10-05.
- See the classified [iteration checklist](docs/progress/2026-10-05-playtest-quality.md) (verification status recorded there). Physical iPhone keyboard/audio/visual checks remain separate.

- Show allied respawn countdowns and animate only the authored Nexus pivots; remove the previously added upper rings.
- Consolidate the pending game iteration and trailer tooling onto main; retain recoverable historical branch/source backups. See [consolidation and release limits](docs/progress/2026-10-05-main-consolidation.md).

- **Trailer v2 capture:** the frame recorder gains frame-stepped capture (`OMOBA_RECORD_STEP=1`): game time advances exactly one frame interval per rendered frame and every frame is saved, so the footage is a true 60 fps at any resolution; the real-time recorder reached about 35 frames per second at 720p and 14 at 1080p. The capture runs on a timer with vsync off, keeps its window above the others (`OMOBA_RECORD_WINDOW_AT` parks it) and no longer depends on window focus.
- **Demo director:** it can drive the in-process offline practice (no server), paces its acts on the recorder clock, renders HiDPI layouts (`OMOBA_QA_SCALE`: a 2532×1170 window at scale 3 is the 844×390 phone layout), sets the camera zoom (`OMOBA_DEMO_ZOOM`), hides the FPS readout and adds the class-agnostic `lane` and `showcase` scripts (`OMOBA_DEMO_LANE`). On phones a finger drags the class list during the class tour and the thumb steers along its lane; a blocked thumb walks by a move order, a dropped joystick is pressed again. Fights use only abilities that are off cooldown and push a quiet lane forward. With `OMOBA_QA_SYNTHETIC_FOCUS=1` the capture keeps running while the desktop is used for other work and scripted clicks leave the real pointer alone.
- **`scripts/record_demo.py --profile v2`** (`make trailer-clips`): six frame-stepped clips (Wildspark, Stormfist, Emberveil and Warden on the phone layout, Dawnweaver and Frostguard on desktop) encoded as clean 60 fps H.264 at the capture resolution, raw frames deleted after encoding. The default profile is unchanged. See [the v2 trailer notes](promo/trailer-v2-2026-10-05/README.md) and the [session log](docs/progress/2026-10-05-promo-trailer-v2.md).

## [0.41.0] - 2026-10-05

- Verify network protocol, skill catalogue, map and gameplay contract before client application traffic. Release labels are informational, so compatible patch releases can differ.
- Show distinct incompatibility and unavailable-verification messages, stop futile mismatch reconnects, and show client/server versions in settings. Every new endpoint, including match-worker redirects, is checked; offline practice stays socket-free.
- Add bounded stateless probes on all server roles, a shared-contract CLI, artifact manifests from the release builder, and regression coverage for version matrix, UDP gating, stale replies and rate limits. No new production dependencies or CI/deployment changes.
- Deploy the new server before distributing new clients: old servers cannot complete the new preflight. See [release compatibility](docs/release-compatibility.md).

## [0.40.1] - 2026-10-04

- Preserve registered server-controlled human seats during career account polling after transport loss or Leave. They remain in the running match and can be reclaimed by their authenticated owner; polling no longer marks them unjoined simply because their internal controller has no network session.
- Keep ordinary endpoint invalidation and signed allocated-Join checks. The retained-seat exception matches the internal address, player identity and session; regression tests cover timeout, Leave and mismatched identities.
- Keep protocol 9 / standard-kits-4; this server patch is compatible with the already-built iOS 0.40.0 (19). See [deployment verification](docs/progress/2026-10-04-beta-0401.md).

## [0.40.0] - 2026-10-04

- Allow four unique compatible skills on arbitrary Q/W/E/R bindings, including four distinct ultimates. Preserve capability requirements and authored unlock levels: moving an ultimate to Q still requires level 6.
- Resolve desktop, touch and controller casting, aiming, names/icons, skill cards, upgrades and predicted cooldown totals from the accepted recipe. Reject malformed recipes without substituting a preset; preserve authoritative remaining cooldowns and sandbox unlock overrides.
- Preserve bound skill identity through animation, persistent effects, damage receipts and recasts. Follow-up costs belong to the skill: Echo Strike, Anchor Step and Thunder Pulse cost 25 on any core; other current follow-ups remain free.
- Share admitted root/stun/slow/charm handling across online/offline skill executors. Admitted Bluff now consumes eligible Brittle once through the existing damage/event path; rejected control preserves the mark and rejected-cast resource rules. Document preserved unstoppable, charm and displacement exceptions.
- Add validated optional recipes to the existing opt-in local Combat Test actor configuration. Public matchmaking, a class editor, account recipe storage and website equip remain outside this change.
- Advance to protocol 9 and standard-kits-4 for the revised recipe/catalog contract and sandbox configuration. Matching client and host builds are required; default presets and legacy classes retain their rules. No new production dependencies.
- Add cross-kit, permutation, four-ultimate, resource and invalid-recipe regressions. Local verification passes: 1,547 Rust tests, 201 Python tests, 50 harness tests and two focused HUD states; [contract and limits](docs/equipped-skills.md).

## [0.39.0] - 2026-10-04

- Make three defensive towers per team on each lane the default: outer, inner and base-side, with sequential protection and the existing two Nexus structures.
- Add optional disabled tower tiers and ready one-/two-tower map configurations for shorter matches; retain stable IDs and omit disabled towers from simulation and snapshots.
- Add six real lane brush pockets with shared concealment/visual geometry and keep clear minion paths.
- Advance to protocol 8 so clients without the new brush geometry cannot join and encounter invisible hiding areas. Deploy matching clients and hosts together.
- Keep brush inspection identifiers behind the QA/test feature boundary so builds without QA pass strict checks.
- Run live gameplay fixtures over the current framed snapshot transport and route the lane-push bot around authoritative structures; retain separate legacy transport checks.
- Refresh the refactoring tracker with completed foundations, prioritized follow-ups and explicit device/balance verification limits; retain the historical September architecture measurements.

## [0.38.0] - 2026-10-04

- Match mobile movement sensitivity to the visible thumb-stick travel, avoiding unintended slow running when reversing to the visible limit; preserve analog walking and authoritative speed modifiers.
- Add Adventurer, a close-range dagger class with Deadly Blow, Bluff, Backstab and Lethal Blow, available as reusable skills in hybrid recipes.
- Bluff stuns and turns an enemy away; rear attacks gain damage, and eligible Backstabs have a server-owned 2% chance to leave a surviving hero at 1 HP. Preserve resource, shield, immunity, replay and reward rules.
- Add an original hand-attached dagger and skill-owned humanoid motions/effects; expose the new preset through normal selection, draft and Offline Practice.
- Advance to protocol 7 and standard-kits-3 for the expanded strict recipe enums. Matching client/server deployment is required; no new production dependencies.

## [0.37.0] - 2026-10-04

- Aim quick-tapped projectile skills at nearby visible enemies, prioritizing locked/pursued targets; dragging keeps manual direction. Long-range aim marks intersected visible enemy portraits on the minimap.
- Add nearby hostile turret range fills and make bots wait for allied minion cover before pushing into turret range.
- Add four river butterfly spawns, visible pickup map markers, confirmed pickup sound and trap-trigger audio.
- Show the authoritative match clock and compact numeric KDA/killfeed. Respawns grow from five seconds through minute two to 35 seconds at minute 22.
- Expand the shop to 16 items with component-credit upgrades, movement/attack-speed/critical/lifesteal options and 500g hero bounties with repeated-death reduction. Results show both teams, individual KDA and gross earned gold.
- Keep running allocated matches and disconnected heroes alive; persist a resume hint across app restarts, reclaim the same hero and let connected teammates vote for bot or idle control. Preserve a route Home during connection loss.
- Fix draft avatar selection/phone scrolling, center the countdown and rotate only the touched preview hero. Add persistent FPS visibility and separate requested/app/display-link cadence diagnostics.
- Use protocol 6 for the expanded inventory enum. Deploy the matching client and server together; older clients cannot decode the new items. No production dependencies added.

## [0.36.0] - 2026-10-04

- Restore online dash, haste and recall for recipe-based classes; retain server authority, cooldowns and replay protection.
- Add tap-to-target portraits for nearby visible enemies, remove the remaining routine attack hint boxes, and place gold and quick-buy directly below the minimap. Offline item purchases now reach the local combat engine.
- Always offer Offline Practice alongside server bot matches, with a clear no-history/progress notice. Local debug chat and reactions work without a server; chat lines, bubbles and errors expire, and delivery acknowledgements no longer leave a status banner.
- Render a magical recall channel tied to the real timer and cancellation state. Request the selected supported iOS display cadence without a lower 30 FPS preferred-range floor; the counter continues to report actual frames.
- Give allocated matches a bounded three-minute reconnect grace and recover cleanly from terminal or abandoned matches, including stale Running snapshots and fresh matchmaking after a retired allocation.
- Enlarge the Home hero by up to 35% while preserving framing and pedestal grounding; reduce phone navigation buttons and add gaps.
- Keep wire protocol 5; no new production dependencies. Client and server must both be updated to receive all lifecycle fixes.

## [0.35.0] - 2026-10-03

- Add an authoritative seven-second return to base, canceled by movement, combat, damage, death or disconnection. Phone controls expose its countdown; desktop uses B.
- Add persistent 60/120 FPS preferences, a measured frame-rate readout, and native iOS display-link pacing.
- Compact the phone HUD: top allied portraits with tap-to-follow, centered target health, smaller menu/chat, a bottom kill feed, and minion/tower controls continuing the skill circle at a uniform angular step. Preserve skill sizes, order and height; shift the combat group left just enough to fit the added right-side targets.
- Remove attack instruction boxes, stabilize drag targeting, speed up touch camera panning, and add directional dash dragging with immediate camera recovery after a dash.
- Add a crossed-eye concealment marker alongside the local avatar fade. Open reactions by tapping the hero and render a placeholder while confirmed reaction images load.
- Add saved joystick/combat-group positioning and reset controls in Settings.
- Keep wide avatar previews grounded on the Home pedestal while fitting their actual vertex silhouette; MegaAngel no longer floats above the platform when the camera zooms out.
- Bump the wire protocol to 5 for recall commands. Online clients and servers must be upgraded together.

## [0.34.2] - 2026-10-03

- Fit avatar previews to measured model bounds, including wide silhouettes, tall heads and offset pivots; preserve framing throughout turntable rotation.

- Include the reviewed exempt-encryption declaration in iOS packages so future TestFlight uploads do not repeat the encryption questionnaire for the current game functionality.

## [0.34.1] - 2026-10-02

- Keep overhead HP and mana in fixed rows so long nicknames cannot squeeze them out.
- Show all surviving towers on the minimap. Rockets carry temporary team sight and have a minimap marker, ground light and brighter exhaust.
- Make mobile skill + badges directly tappable with 44-point touch targets; capture their gestures before world navigation and preserve cancellation.
- Keep basic attacks quiet when no target is available and remove the recurring attack instruction panel. Skill feedback and aiming visuals remain.
- Anchor kill notifications below the top-right HUD inside the safe area.
- Fade the local 3D avatar and handheld while the server reports concealment; restore original materials on reveal without changing shared assets or other heroes.

## 0.34.0 — Public beta server selection

- New installations connect to the hosted OMOBA beta lobby; existing custom server preferences and environment/build overrides are preserved.
- Home exposes an editable server selector on desktop and mobile. OMOBA Beta/Localhost buttons prefill the address; Connect applies and saves it. Desktop party lobby offers the same presets.
- Add a bounded, supervised Linux VPS deployment for two public match workers with dedicated PostgreSQL roles/state and a rollback runbook.

## [0.33.0] - 2026-10-02

### Hosted avatar and weapon lifecycle

- Discover explicitly approved free handhelds through the typed Ekza SDK catalogue, download validated GLBs into the writable user cache and attach them to compatible VRM hands.
- Add equipment selection in Collection and draft, persist the choice, replicate normal join/draft equipment and independently validate game approval on the server. Withdrawn entries disappear on refresh; new admission rechecks approval within five minutes.
- Share gameplay humanoid motion with avatar previews and repair refreshed animation players. Native QA now requires animation time and actual skeletal movement, with an optional hosted weapon ID.


## [0.32.0] - 2026-10-02

### Combat readability and practice controls

- Restore shared dash and haste for standard classes, retaining server cooldown,
  replay, control and collision rules, including temporary skill terrain.
- Add thick blue terrain-following aim corridors, direction chevrons and clipped
  minimap previews for long-range skills; strengthen traps and their map markers.
- Keep camera orientation stable while panning. Touch taps order movement and
  drags pan; touch world gestures avoid captured controls and interactive UI.
- Increase the tablet minimap by 20% while keeping phone sizing. Mobile hero
  name/level/HP/resource plates sit above their heads; allied portraits and HP
  sit beside the map. The redundant mobile status panel is hidden.
- Publish bounded identity-only hero kill notices, with timed portrait/name/team
  feed and round/replay deduplication; no hidden combat coordinates are exposed.
- Add a nearby nonattacking circular target to practice tools, alongside the
  stationary target, sharing the online/offline practice command path.

## [0.31.1] - 2026-10-01

### Ekza demo integration

- Pin the shared Ekza SDK to the integrated main revision, preserving scoped account restoration, complete-catalogue outage handling and explicit debug-only LAN support.
- Record the live Studio publication gate; local SDK collection checks do not certify cloud publication or phone acceptance.

### Local SDK avatar collection

- Add a reproducible 20-avatar developer catalog from pinned Open Source Avatars sources, using the existing Ekza SDK download/store and humanoid rendition pipeline. Keep model binaries out of the shipped avatar manifest.
- Add a local play launcher, cold-install validator, real-server admission checks and an opt-in native preview/gameplay capture runner. Public Space publication remains separate; see the session note for verification status.

### Handheld weapon pilot

- Add original Blender sword, hammer and scepter props attached to semantic VRM hand bones, independently of class and avatar. Warrior defaults to the sword; Combat Test supports replicated equip/unequip choices.
- Import approved free static props through the existing Ekza SDK with bounded downloads, SHA-256 verification and embedded grip metadata. Include the `handheld-glb-v1` profile and registry builder adapter; public Space publication and paid ownership remain pending.
- Fix sandbox avatar replacement recreating the previous model and moving the camera between snapshots. Verify the Warrior pilot on Agnes and Orion, including an SDK-imported scepter.

## [0.31.0] - 2026-09-29

### Shared combat in Offline Practice

- Extract the authoritative combat engine into the internal AGPL-3.0-only `common` crate. Online hosting and socket-free practice share commands, timed skills/passives, bots, projectiles, world entities and damage rules.
- Enable all 16 classes in Offline Practice, including all eleven standard kits. Keep bundled-avatar admission, local debug controls, configured duels, normal snapshots and online-address restoration.
- Replace the reduced offline combat and lane simulation with an in-process host. Practice starts at level 6 with authoritative ranks and a lane-bot roster; dummy and duel controls provide nearby and configured opponents.
- Include shared combat sources in iOS package freshness checks. Add deterministic online/offline roster parity and lifecycle/entity regression coverage.

## [0.30.2] - 2026-09-29

### Illustrated skill actions

- Replace all 64 active skill icons across the 16 classes with original Higgsfield GPT Image 2.5 illustrations. Each image depicts its action, including returning shields, weapon switching, traps, parries, leaps and persistent orb commands.
- Use consistent 256px cells with circular alpha masks in the existing three atlases. Preserve ability IDs, gameplay, cooldown overlays and input behavior.
- Record approved generation prompts, jobs and asset hashes; replace the placeholder glyph generator with a reproducible atlas packer and validator.
- Fix native screenshot helpers rejecting current snapshot frames: read the shared protocol version instead of the obsolete hard-coded version 2. The combat capture observer joins a team for normal shared vision instead of checking empty prejoin snapshots.

## [0.30.1] - 2026-09-29

### Quiet combat descriptions

- Show skill descriptions and the standard-kit explanation panel only after a continuous 1.5-second skill hold. Hover, short presses and basic attacks do not open them; release and gameplay interruption hide them.
- Share the threshold across mouse, keyboard, controller and touch. Preserve touch drag aiming and inspection release without casting; omit the redundant successful-cast text banner.

## [0.30.0] - 2026-09-29

### Expanded standard roster

- Add Cinderforge, Edgeweaver, Stormfist, Veilstalker, Emberveil, Orbitwright, Riftshot, Chainkeeper and Frostguard: nine original presets, 36 skills and nine passives on the reusable recipe runtime.
- Add staged recasts, parry, charm, camouflage, Energy, persistent orbs, temporary terrain, forging, collectible souls, allied lantern interaction and directional projectile interception. Protocol 4 and `standard-kits-2` explicitly separate this contract from older clients.
- Add original glyphs, English/Russian/Chinese skill descriptions, a scrolling roster, combat feedback and shared desktop/touch/controller interaction. Offline practice remains limited to legacy classes.
- Track implemented mechanics, adaptations, verification and remaining constructor/balance work in [the roster progress note](docs/progress/2026-09-29-remaining-roster.md).

## [0.29.0] - 2026-09-29

### Standard combat kits and reusable skills

- Add Dawnweaver (marks, a two-target snare, returning shields, a recastable slowing field and a warned beam) and Wildspark (repeater/rocket weapons, takedown momentum, a slowing shot, armed traps and a long-range finisher), independently of avatar selection.
- Define eight reusable skills, two passives and validated, revisioned loadout recipes. Fixed presets are available now; compatible mixed recipes execute in server tests, while a public constructor and website save/equip remain future work.
- Resolve aimed casts, resources, replay protection, damage, shields, control, effect lifetimes and fog visibility on the server. Protocol 3 explicitly rejects incompatible peers. Existing five classes retain their combat path.
- Add original ability icons, localized descriptions, aim previews, mode/recast indicators and replicated combat effects. New kits require a server, including local bot practice; offline practice keeps its five supported classes.

## [0.28.6] - 2026-09-29

### iPad layout preview

- Settings → Graphics offers an iPhone 16 layout preview on eligible landscape iPads. The native game window becomes a centred 852×393-point rectangle, using the existing phone rendering and touch paths.
- A native Return to iPad button stays above the game. Preview is temporary and restores on backgrounding, rotation or invalid window geometry; actual phones, Android and desktops cannot enable it.

## [0.28.5] - 2026-09-29

### Party and prematch presentation
- Arrange up to five live avatars on a shared 3D stand: your hero in front, teammates in two rear pairs, independently of party leadership. Drag with a mouse or finger to turn the heroes; the formation stays in place.
- Give the lobby a painted arena backdrop, dedicated scrolling social panel, stable presence refreshes, viewer-centred nameplates and clear group play controls on desktop, phone and tablet. Preserve real invites, leadership, friend access and bot/quick-match launch paths.
- Reuse the stand during draft, countdown and loading, with each teammate's accepted class, avatar, lane and confirmation/loading state. Teammates appear on their stands after confirmation; your own live selection remains visible while choosing.
- Give the server-owned draft a 30-second selection window after the team gathers. All locks can finish early; expiry freezes accepted choices after pending avatar checks resolve, then retains the shared countdown and asset-ready barrier.
- Refresh downloaded avatar fallbacks on the stand and retain independent idle animations.

## [0.28.4] - 2026-09-29

### First impression polish
- Compose the Home wordmark, connection state and utility icons in one inset header; keep the version footer inside the tablet ornament and centre the phone hero nameplate beneath its model.
- Replace the prototype character picker with illustrated avatar tiles, class icons, a visible selected-character preview on phone and tablet, an independent admission notice, and touch-scrolling catalogue.
- Restyle Settings/Game Menu with display headings, icon navigation and aligned cards; use sliders for volume and lighting, switches for mute and reduced motion, and fixed close/back controls around a scrolling body.
- Finish revealing painted menu backgrounds even when a capture window is unfocused; pause only decorative motion. Keep vertical touch scrolling from adjusting sliders accidentally.

## [0.28.3] - 2026-09-28

### Tablet composition and offline lanes
- Anchor the Home ornament frame and a fading header scrim to the full viewport; keep the character/content composition fitted separately. Remove duplicate tablet utility controls and desktop keyboard hints on touch devices.
- Align Graphics labels, steppers, motion toggle and reset action in one bounded column; preserve independent scrolling and fixed close/back controls.
- Offline practice includes shared-map towers/bases and three-lane minion waves for both teams, movement/combat, tower fire, typed player targeting, structure protection and bounded/resettable state. Practice stays open after base destruction, without career rewards or ranked settlement.
- Add Russian to the embedded language catalogue and live settings cycle, using existing Cyrillic font fallback and preference persistence.
- Hide application Exit on iOS/Android and reject termination actions there; mobile online sessions have Leave match, while offline sessions retain Leave practice. Desktop Exit is unchanged.

Verification: physical iPad capture confirmed the previous 0.28.2 defects. New Rust regression coverage is added, but compilation, tests and new-build device captures remain pending under the repository's low-disk build stop.

## [0.28.2] - 2026-09-28

- Integrate the pending iPad layout fixes into main, preserving the visible build label. Tablet Home uses a fitted, centered spacious composition instead of fixed phone coordinates.
- Merge requested by the owner without another local build. Prior native desktop/tablet checks passed; final phone rerun, fresh regression gate and physical iPad verification remain pending.

## [0.28.1] - 2026-09-28

- Show the compiled app version and Debug/Release mode at the lower-left of Home on desktop and mobile. Xcode packages also show their build number, short source revision and `*` when built from modified sources.
- Build identification uses the bundled Xcode receipt with a compiled-version fallback, independent of the current checkout or development asset override.

## [Unreleased]

Workspace version 0.28.2.

### iPad UI feedback (0.28.2)
- Home distinguishes compact phones from spacious touch devices, fits and centers its authored canvas, and anchors the hero to the painted platform. The competing 3D pedestal is hidden on Home.
- Home's living background survives foreground/session refreshes. Touch input drives gentle parallax; frame stalls are capped and automatic low-detail transitions fade instead of blinking.
- Drag the Home/picker hero to rotate it; double tap/click plays a random supported expressive clip once, then returns to idle. A wave is available only when the model contains one (bundled Agnes currently offers Attack and Cast).
- Avatars uses framed collection/preview panels, larger tablet artwork and working All / Included / Studio filters. Settings uses Sound, Graphics, Camera and Language sections with a persistent Controls entry and fixed navigation.
- The spacious hero picker keeps a live preview, a readable roster surface and a dedicated launch area. Offline mode hides online account/library controls. Match Score gains framed team columns, portraits with levels, class/name identity, local-player emphasis and aligned statistics.
- Offline towers/minions, match parity and optional moving targets/debug tools are a separate [gameplay track](docs/plans/offline-practice-parity.md), not part of this UI patch. Physical iPad validation remains an owner playtest gate.
- Capture tooling accepts `--viewport 1180x820` for tablet touch previews and rejects a missing/failed offline harness result.

### Verdant Crown HUD, result and living scenes (0.28.0)
- **Home:** rebuilt on the final Stage composition for desktop and phone: an open hero showcase on the painted pedestal, compact profile identity, one dominant PLAY action, bot/offline practice and four icon navigation tiles. Help and Settings are directly reachable on desktop; phone geometry cancels the shell scale so every control follows the 844×390 safe-area redline.
- **Settings reliability:** the Arena painting now stays behind the settings panel instead of covering it. Native shell captures verify the sound and graphics scroll states on both profiles.
- **Match HUD:** desktop and phone now use the handoff HUD plates, portrait and vitals, ability cards, quick-buy/equipment controls, target frame, score strip, minimap frame and production controller/touch focus behaviour. World-anchored overlays compensate for desktop UI scale.
- **Result and loading:** the result/post-match screen is rebuilt for desktop and phone with victory/defeat presentation, live/career result states, progress, rematch status, focus routing and loading/prematch states. The production result QA covers finalizing, saved, guest defeat, abandoned, loading failure and controller focus fixtures.
- **Living scenes:** Home/searching use Stage; lobby, collection, profile, out-of-match career/Supporter/Settings use Arena; result uses Victory or Defeat. The component combines 720/1080 cover layers with deterministic rays, mist, motes and leaves/petals/ash, header/footer legibility bands and a dark focus keyline. Phone automatically falls back to the plate when menu frame-time p90 exceeds 25 ms.
- **Accessibility:** Settings → Motion → Reduce motion persists in `client_preferences.json` and removes parallax/decorative animation while retaining the static plate, foreground, vignette and screen fades. In-match menus keep the live world instead of creating a painted backdrop.
- **Assets/tooling:** Bevy WebP support is enabled; 16 scene layers and eight tintable sprite densities are installed by the hash-locked Verdant asset pipeline. The gallery includes all four living scenes. Asset/token sync checks and the UI screen map remain the source-of-truth gates.
- QA: the complete 44-shot component gallery passed on the native Bevy renderer; production result QA wrote all eight fixtures; Home/Settings shell QA writes 11 desktop and 14 phone frames; client library tests pass. Harness `AppExit::Error` now reaches the process exit code, so a failed native capture cannot be reported as green. Physical iPhone/Android performance and gamepad checks remain release-candidate gates.

### Verdant Crown help / field guide (P0)
- **Client:** the in-match help is now the field guide from the design handoff: six illustrated control cards (desktop) or ten compact cards with a scroll thumb (phone) instead of a text wall, with keyboard, controller and touch legends from their own i18n keys (en + zh-Hans). It auto-shows once on the first match, opens on F1 and over Home, and closes with its button, Esc, controller East or F1. Help is a registered modal (`ModalId::Help`), so controller focus starts on its dismiss button.
- **Settings → Controls:** a new Controls entry in Settings opens the guide and returns to Settings when it closes (help opened from the game menu still returns to the game).
- The controller hint strip moves to the top edge while the guide is open so it never covers the guide's frame.
- QA: `qa/help_qa.rs` captures the guide on both profiles and languages.

### Verdant Crown UI foundation (0.27.0)
- **Client look:** the UI kit is restyled on the approved Verdant Crown design (`omoba-ui/handoff/`). Primary, secondary, danger and team buttons draw 9-slice slabs per state (idle, hover, pressed, disabled; a selected secondary shows its hover slab; team buttons get a 4 px team bar), `ButtonKind::Link` is the tertiary text action with a hover underline, tiles and rows use the Verdant surfaces, the gamepad focus ring is 2 px at 3 px with a halo that follows the control's corners, and every existing screen draws the Verdant colours (legacy palette names are token aliases). Kit labels use Cinzel (display, upper case), Inter (body) and Barlow Condensed (numbers); Chinese uses a Noto Serif SC display subset and Noto Sans CJK SC. Screens are not redesigned in this step; their layouts are unchanged.
- **Tokens as data (DECISIONS R4):** `client/ui/tokens/verdant-crown.json` is a hash-locked byte copy of the handoff tokens (`scripts/sync_ui_tokens.py`, `--check`); `client/build.rs` generates typed constants (`ui::tokens`: colours, desktop/phone `Metric` sizes, spacing, radii, borders, motion durations and easings, font families, the 14 text roles), so a missing token is a compile error. `TextStyle` roles pick face, size per profile, line height and case, pair CJK faces by glyph coverage and keep owner-written labels as written.
- **Components:** icon button, stepper, tabs (top and rail), toggle switch, slider (drag, tap, Left/Right 5 % with hold-to-repeat), cycle row, text input, plain/framed/ornament panels and modal, list row, badge, tooltip (hover 400 ms or focus), toast stack, HP/mana/XP/loading bars with damage trail, ability button (cooldown sweep, key, cost, rank pips, locked, no mana, level-up, ready flash, aiming glow), item slot and shop card, hero tile and portrait, scoreboard row, timer ring and HUD plates. Focus gains `FocusAdjustable` and `FocusSkip`.
- **Assets:** 121 handoff assets (1x + 2x: frames, icons, sprites, backgrounds, 7 fonts) in `client/assets/ui/verdant/` (`scripts/sync_ui_assets.py`), typed by `client/build.rs`; +2.37 MB installed (2,308,179 bytes of assets, fonts 1.78 MB, plus licence texts and manifest). Settings shows the game-icons.net CC BY 3.0 credit line with the Lucide and font licences; `ATTRIBUTION.md` lists them.
- **UI scale and previews:** desktop menus use `UiScale = clamp(min(w/1280, h/720), floor, 2.0)` (R2.3; 1920×1080 → 1.5). A 1024×640 capture at 0.8 put legacy 11–12 px labels at 9–10 px, so the floor is 1.0 until the screens use text roles (roles never render below 11 px). The desktop match keeps 1.0 until its world-anchored overlays divide by `UiScale`. The avatar preview and party stage cameras clear to transparent (R2.4).
- **Kit gallery:** `OMOBA_UI_GALLERY=1` shows every component in every state (F2 desktop/phone, F3 language, PageUp/PageDown pages); `OMOBA_UI_GALLERY_OUTPUT=<dir>` captures 10 pages × 2 profiles × 2 languages at 1280×720 plus 1920×1080 and 1024×640 shots. New `kit` i18n namespace (en + zh-Hans).
- **Engine notes:** translucent tokens are remapped for Bevy's linear-light blending (`theme::perceptual`) so veils, glass, hairlines and the focus halo read like the handoff sheets. Bevy 0.18 has no letter spacing, ellipsis, image desaturation or node opacity; the differences are listed in `docs/ui-kit.md`.
- Tests: client lib 701 → 728 (679 → 704 without `qa`): token round-trip and profile/CJK resolution, font `cmap` and zh-Hans subset coverage, slab and preview painting, toggle, slider, cycle row, toasts, bars, cooldown frames, asset table and 9-slice scaling, desktop scale and preview cameras, every gallery page spawning. Existing screen tests pass unmodified. Workspace: 1185 passed, 0 failed (harness excluded); Python tooling 148 + 43. Docs: `docs/ui-kit.md`, `docs/features.md`, `docs/progress/2026-09-28-ui-foundation.md`.

### Language setting: English and Simplified Chinese (0.26.0)
- **Client:** Settings → Language (pause menu, also reachable from Home) switches every player-facing text between English and 简体中文 live, without a restart: front-end screens (home, party lobby, hero select, draft, searching, loading, post-match, collection, profile card), career (profile, history, friends, result, identity, devices, player website), pause menu and settings, help, shop, match HUD, edge HUD and scoreboard, phone bar and touch controls, chat, reactions and social status, Supporter, Ekza account/passport UI, connection status, game-state banners, combat feedback, hotbar and controller legends, boss and lane labels, and game data (hero names and taglines, abilities, items, roles, auras, reactions, card titles, join and purchase errors). The choice is saved as `language` in `client_preferences.json` (optional field, no schema bump; unknown codes read as English). `OMOBA_LANGUAGE=<code>` overrides the startup language for QA and captures without overwriting the saved choice. Default English.
- **Architecture:** dictionaries are data, one folder per locale: `client/i18n/<locale>/<namespace>.json` (flat `"namespace.key": "text"`, named `{placeholders}`) plus `_meta.json` (code, native name). `client/build.rs` scans the folders and generates a registry that embeds every file, so adding a language is adding a folder (no Rust change, no packaged assets, no new crate). Each locale is parsed once into a hash map; `tr`/`trf` look up the active locale, then English, then show the key. A `Locale` resource (plus a process-wide atomic for spawn helpers) drives Bevy change detection: `Localized` labels are rewritten by one relabel system, per-frame writers re-run on a language change and render-key screens include the locale generation. The CJK font (Noto Sans CJK SC) is chosen for UI text and world `Text2d` after the relabel, before layout, so a switched frame never renders in the wrong font. Game data is shown by id (`i18n::data`); the shared catalogs and wire enums are unchanged. `Name`s and `TestId`s never change with the language: the ones that were built from display text (boss nameplates, HUD bars, structure cues) now come from stable ids that keep the historical spelling.
- **Guards:** tests fail on a missing or extra key in any locale, a placeholder mismatch, a key outside its file's namespace, a bad `_meta.json`, a literal key used in `client/src` that English lacks, and English UI literals left in a module marked `// i18n-strict` (73 modules). `cargo test -p client report_hardcoded_english -- --ignored --nocapture` lists what stays English per file.
- **Stays English:** dev-only tools (Combat Test sandbox, debug tools page, debug HUD/console, animation and humanoid debug text), log messages and QA harness output, free-text errors authored by the server (`CareerView.error`, unrated-reason prose, nickname validation) and text from StoreKit or the Ekza SDK (shown as sent), proper names (avatars, players, Omoba, Ekza), key names and glyphs.
- **Intentional English change:** a match result's unrated reason now shows readable text for the two codes the server sends (`allocated_bots` → "Bots filled open seats, so this match is unrated.", `server_interrupted` → "The server stopped before the match finished, so this match is unrated.") instead of the raw code. Every other English string is unchanged, and existing English UI tests pass unmodified.
- **Chinese layout:** native captures in both languages (desktop 1280×720 and phone-preview 844×390) led to shorter Chinese for the skill-slot rank line, the phone haste button, the offline-practice hint and the party lobby's server hint, and to translating the Studio catalogue line and the avatar preview's clip buttons, which still showed English.
- Docs: new `docs/i18n.md` (architecture, adding a language, migration patterns, key naming, what stays English, zh-Hans glossary), `docs/ui-kit.md` (`Localized`, `UiLabel`), `docs/features.md`, README, `docs/progress/2026-09-27-i18n.md`. No protocol, server or gameplay change; no new production dependency.
- Tests: client lib 660 → 701 (638 → 679 without `qa`): dictionary guards and source scans, registry/fallback, relabel of `Localized` UI and `Text2d`, CJK font in the same frame, persistence round-trip, and per-screen language switches (pause menu, home, draft, career, shop, help, phone UI, chat, supporter, connection status, round result, matchmaking status) run in isolated child processes. Workspace: 1158 passed, 0 failed (harness excluded); Python tooling 139 + 43.

### UI screen map and capture
- `scripts/ui_screen_map.json` lists every UI screen: how a player reaches it, the code that draws it, which harness run captures it (env, server mode), the frame and the profiles, plus the screens no harness reaches yet. `docs/ui-screens.md` is generated from it.
- `scripts/capture_ui_audit.py` (`make ui-audit`) captures every mapped screen on desktop (1280×720) and phone (844×390), files frames by area with an index, and reports missing or unmapped frames. `--check` (and `scripts/test_ui_screen_map.py`) fails when a new `AppScreen`, harness frame or QA module is not in the map. Output defaults to the sibling `../omoba-ui` design workspace.
- Found while mapping: the phone beta-ui edge pass stops on its radial-geometry check in 0.25.0, and draft/loading show every bot's role as "Mid".

### Controller support (desktop and iPhone)
- **Client:** play with a gamepad. Left stick moves the hero camera-relative with analog speed (radial dead zone 0.18; NaN and out-of-range readings are centred), right stick aims, hold R2/RT to attack (80 ms grace for the ultimate chord, shared cooldown, never chases), hold L1/R1/L2 (LB/RB/LT) to aim a skill and release to cast, L2+R2 (LT+RT) for the ultimate in either order (latched until both triggers are up, so it never also casts skill 3 or attacks), Triangle/Y + skill to upgrade (never casts), R3 to lock and unlock a target (an invalidated lock cancels instead of retargeting). Aim assist keeps a candidate within 12 px of the best. Everything goes through the existing paths: `PendingCast`, `BasicAttackState`, `NetworkCommand::UpgradeSkill`. No protocol or server change.
- **Ownership:** a connected idle controller never overrides mouse, keyboard or touch; a new press or a deliberate stick push takes over, any key, click or touch hands back. A modal, focus loss, disconnect, device change, death, round change and Circle/B cancel held and queued controller actions and movement, keep cooldowns and wait for neutral input.
- **Menus:** new generic UI kit focus layer `ui::focus` (`UiFocus`, `FocusNav`): D-pad or left stick moves a gold ring over the kit buttons of the front-most modal (or the screen), Cross/A activates through `SyntheticPress` and the modal gate, lists scroll the focused button into view, a new page starts on its first button and needs a fresh press. Options/Start opens the pause menu through the `≡` button's path and closes it on top; D-pad right opens the shop (`ShopAction::Toggle`), D-pad left the reaction wheel. The touch HUD hides while a controller owns input and returns on touch; the skill bar, aim label and a legend strip use PlayStation or generic button names.
- **Back:** one back signal `ui::back::BackInput` (Esc plus a one-frame `BackPress`): social, help, supporter, career, scoreboard, shop, the lobby server field, the Combat Test panel and the pause menu read it with unchanged order and behaviour. A controller's East is a back press; it closes the pause menu but never opens it.
- **Movement refactor:** the analog step of `move_player_mobile` is `move_player_analog` with an `analog_source` shared by the thumb stick and the controller.
- **iOS:** `mobile/ios/OmobaGameController.swift` (value-only main-thread poll, per-connection identity, no retained pointers) is compiled by `client/build.rs` and links `GameController.framework`; `Info.plist` declares optional ExtendedGamepad support. Android reads no controllers (no gilrs backend there).
- Docs: `docs/controller.md`, `docs/ui-kit.md` (Focus, Back), `docs/features.md`, `docs/progress/2026-09-27-gamepad-v2.md`. **Physical controller and iPhone playtests are not done yet** (hardware acceptance unverified).
- Tests: client lib 622 → 660 (600 → 638 without `qa`): dead zone, gestures and chords, ownership and handoff, safety cancels, combat intents on the real resolvers, analog movement, focus navigation and `BackInput`. iOS packaging tests +1; the native Swift bridge harness passes on macOS.

### Android: `make android` / `make android-check` build targets
- Wired the existing `mobile/android/build.py` local-debug-APK packager into the
  `Makefile` (`android-check`, `android`) so it matches the iPhone workflow
  (`iphone-check`, `iphone`). No packaging behaviour changed — the script still
  needs the Rust `aarch64-linux-android` target, an Android SDK
  (`platforms;android-35`, `build-tools;35.0.0`) and NDK r27+, picked up from
  `ANDROID_HOME`/`ANDROID_SDK_ROOT` and `ANDROID_NDK_HOME`.
- `make android ANDROID_SERVER=host:port` forwards `--server` so a build can
  carry a real LAN server address for testers instead of typing it in-game.
- Documented the flow in `README.md` and `mobile/README.md` (Android section
  now leads with the `make` targets; the direct `python3 mobile/android/build.py
  --sdk/--ndk` invocation remains for custom paths).
- Added `--universal` to `mobile/android/build.py` (`make android-universal`):
  builds `armeabi-v7a` and `x86_64` alongside the default `arm64-v8a` and
  packages all three into one APK, for the rare case a tester's device is
  confirmed non-arm64. `make android`'s default output and filename are
  unchanged. Needs `rustup target add armv7-linux-androideabi
  x86_64-linux-android` once.

### Android: launch crash and missing launcher icon
- **Fix (Android packaging):** the debug APK crashed on launch with `dlopen failed: cannot locate symbol "__cxa_pure_virtual"`. `oboe-sys` (audio, via `cpal`) links `libc++_static`, but current NDKs ship the C++ ABI runtime (`__cxa_*`, `operator new/delete`, RTTI) in a separate `libc++abi.a`, so `libclient.so` linked with 27 unresolved C++ symbols. `mobile/android/build.py` now links `-lc++abi` and passes `-Wl,--no-undefined`, so an unresolved symbol fails the build instead of the device launch.
- **Fix (Android packaging):** the app installed without an icon because the manifest had no `android:icon`. Launcher icons (`mobile/android/res/mipmap-*/ic_launcher.png`, generated from the iOS app icon) are compiled with `aapt2 compile` and linked into the APK.
- No runtime code change. Verified with `llvm-readelf` (no unresolved C++ symbols; NEEDED only system libraries) and `aapt2 dump badging`; Python packager tests pass. Launch on a physical device still needs confirmation.

### Showcase screenshots and demo video
- New `scripts/capture_showcase.py` (`make showcase`) stages and captures website/store screenshots from a local dev build: desktop and phone-preview scenes for the mid-lane fight, the sanctuary shop and hero selection with all five classes, plus a 1600×1000 banner. Scenes (profile, viewport, class, lane point, hold time, kept frames) are declared in one table; the output has the curated PNGs, `showcase-manifest.json` (commit, version, binary hashes, scene parameters, image hashes) and every raw harness frame and log. Scenes retry once, because a live match can kill or body-block the hero.
- **QA (client):** `OMOBA_BETA_UI_SCENE_LANE=<top|mid|bot>:<0..1>` stages the beta-ui gameplay shot on a lane: after the help overlay the hero gets an ordinary `MovementTarget` order to that point (from its own base) and the capture waits for arrival and `OMOBA_BETA_UI_SCENE_HOLD` seconds of live match; scene runs stop after the gameplay frame. `OMOBA_BETA_UI_CLASS` accepts every class, including `warden`. `OMOBA_QA_CLEAN_FRAME=1` leaves the front-end QA watermark out; the showcase manifest records the offline-shell provenance instead.
- **Demo video:** `scripts/record_demo.py` (`make demo-video`) records a short gameplay video from live practice matches: hero selection across all five classes, a shop purchase, the walk to mid (timelapsed 4×), targeting (the real cursor aims at the nearest enemy by the Tab rule: left-click locks, right-click attacks, Q/W/E/R cast, skill points spent), the Warden clearing a jungle camp and the phone controls (joystick steering and ATK/ability taps through real `TouchInput`). Captions come from the director's events; ffmpeg (with drawtext) assembles a 1280×720 H.264 file plus a manifest.
- **Trailer:** `scripts/edit_trailer.py` cuts a ~55 s music trailer from the recorded clips: shots picked by the director's caption events, 0.5 s crossfades, lower-third titles clear of the skill bar (phone titles in the letterbox band), a cold-open logo and an end card, music from a local file or composed with the ElevenLabs Music API (`--generate-music`, instrumental), loudness-normalised AAC. `trailer-manifest.json` records shots, music prompt and hashes. The README links the published trailer.
- **QA (client):** `record_qa` (`OMOBA_RECORD_DIR`, `OMOBA_RECORD_FPS`) reads the window back at a fixed rate with wall-clock timestamps and encodes PNGs off the main thread. `demo_qa` (`OMOBA_DEMO_QA_DIR`, `OMOBA_DEMO_SCRIPT=desktop|jungle|phone`, `OMOBA_DEMO_CLASS`) plays the scripted inputs; after a death or a cleared camp it walks back to the fight. `combat::nearest_enemy` exposes the Tab rule to QA builds.
- README: five classes and the current source version.
- No wire or gameplay change. Tests: client lib +2 (scene lane parsing, demo scripts); Python script tests +7 (scene declarations, demo timing).

## [0.24.0] - 2026-09-25

First tagged playtest release since 0.18. **Highlights:** play with a friend —
form a party, see each other's avatars in the party lobby, and play on the same
team against bots. Desktop players can now type the server address in the game.
Packages for macOS, Windows, Linux, Android and iPhone are built by one script.

### Release tooling and packages
- `scripts/release.py` (+ `make release-*`, `docs/RELEASING.md`): turnkey packages into `dist/v<version>/` with checksums — macOS `Omoba.app` (ad-hoc signed zip with a practice-host script), Windows x64 zip (`Omoba.exe`, host `.bat`), Linux x64 tarball (client, server, systemd example), Android arm64 APK with a stable playtest key and a version-derived `versionCode`, iPhone App Store archive / TestFlight upload. `release draft` creates an unpublished GitHub release; `release ci` runs the new `.github/workflows/release.yml` (tag `v*` → macOS/Windows/Linux/Android → draft release).
- Security: patch updates for open advisories — `rustls-webpki` 0.103.15 (CRL parsing DoS, name-constraint and CRL-matching fixes), `bytes` 1.12.1, `grid` 1.0.1, `rand` 0.9.5.
- Client: the party lobby has a **SERVER** field on desktop (Change → type `host:port` → Enter); it reconnects and is remembered. A release Windows client opens no console window. A macOS app bundle finds its assets in `Contents/Resources`.

### Party, party lobby and co-op vs bots
- **Party.** New additive `ClientPacket::Party` / `ServerPacket::Party` (`shared::party`). The server (`server/src/party.rs`) owns presence, invites (60 s), accept/decline, leave (lead passes on), kick, a five-member cap and the leader-only launch. Parties run on standalone/practice servers and the public lobby, not in match workers; profile members are rebound after a public match.
- **Same team vs bots.** On a practice server a joining human takes a seat on a seated party mate's team; the draft countdown waits up to 60 s for launched members still picking. In the public lobby, a party is queued as one unit (all present members, one preference), allocated into one manifest and one team (`split_teams`); Play with bots allocates the whole party together; the worker manifest contract now accepts a bot-practice roster of one to five humans on one team (was exactly one).
- **Party lobby (client).** New `AppScreen::Lobby` with a 3D line-up of members' avatars (`frontend/party_stage.rs`, render layer 27), name/leader/status plates, online players with Invite, invites with Accept/Decline, PLAY VS BOTS / Quick match for the leader, Leave and Kick. Home: **Party & friends** replaces the Friends button (the career friends list opens from the lobby when storage is on), an invite toast, and PLAY becomes PLAY AS PARTY (leader) / PARTY LOBBY (member). A launch moves every member to hero select once.
- QA: frontend capture adds `14-party-lobby.png` (`OMOBA_FRONTEND_QA_ACCEPT_PARTY=1` accepts a scripted friend's invite); end-to-end script `party_e2e.py` drives two UDP clients against the real server.
- Tests: shared +4, server +16 (party rules, practice seating, launch gate, lobby units/splits), client +9. `make check`: 1075 passed, 0 failed.

### UI kit: layout, TestId QA, last buttons
- Roadmap step 9b, items 5 to 7 of `docs/ui-kit.md` (step 9b is complete). **Layout:** `ui::theme::metric` is the one responsive policy: `Form::{Desktop, Phone}`, `menu_font`, `menu_control_height`, `pause_panel_height`, `phone_class_column`, `phone_shop_card`, `phone_font`/`PhoneText` and the phone panel and bar sizes. `adapt_phone_menu_readability`, `adapt_phone_layout`, `sync_phone_ui` and `size_desktop_pause_panel` apply its numbers; every pixel value is unchanged and pinned by a test.
- **Buttons:** the combat skill bar (`HotbarAction`), the shop and its HUD shortcuts (`ShopAction`), the phone bar and server entry (`PhoneAction`), the match chrome and scoreboard (`EdgeAction`), the connection Retry button (`RetryPressed`) and the `OMOBA_DEBUG_UI` toggles (`DebugHudAction`) carry `UiAction<T>` and a `TestId` and handle `Activated<T>`; no module reads `Interaction` for a press any more. New `ButtonKind::{Skill, SkillUpgrade, ShopItem, Debug(DebugToggle)}` keep the hand-painted colours (moved to `ui::theme`), and `theme::button_pressed_color` keeps the skill slot's and shop card's darker pressed colour. Buttons with a fixed colour (gold shop button, quick-buy slots, OPEN SHOP, CLOSE, phone bar, score strip, menu button, Retry) have no `ButtonStyle`.
- **QA:** harnesses press by `TestId` through `crate::qa::TestIdPresses` (was `NamedPresses`) and `offline_qa`, always with `SyntheticPress` (the `Interaction::Pressed` fallback is gone: every pressed control is a kit button). `TestId` no longer mirrors itself into `Name`; the phone layout pass, the edge HUD layout and the QA node dumps read `ui::test_id::NodeKey` (`TestId`, else `Name`; `crate::qa::QaName`), so dumps list kit controls under the same strings as before.
- **Behaviour change (client): top-only input for the HUD buttons.** The modal registry now gates them: while the shop is open, the gold HUD button and OPEN SHOP no longer close it (ESC and CLOSE do); while the pause menu is open, the phone bar's MENU and ? do nothing (Resume and × do); the debug HUD toggles and Retry do not react under a modal. A QA press is blocked by a modal in front, like a tap.
- **Behaviour change (client, touch):** on a phone these buttons activate on a completed tap instead of on touch-down; desktop clicks are unchanged. The debug HUD buttons now also show their on/off colour after F2/F3, and the kit repaints the skill slots and upgrade arrows while gameplay input is gated (before, only the gated handler painted them).
- No wire change. Tests: client lib 606 → 609 (586 → 589 without `qa`); server 298 (+3 ignored), shared 94, passport 26, career-store 13 (+15 ignored), account-api 6, harness 22 + 24 unchanged; Python script tests 124 (+1 skipped).

### UI kit: screens on typed actions
- Roadmap step 9b, items 3 and 4 of `docs/ui-kit.md`: the front-end screens (home, card, collection, searching, draft, loading, post-match), hero select (`team.rs`), career, social, supporter and the Combat Test panel (`sandbox/ui.rs`, completely: its text fields and teleport picking are not buttons) put `UiAction<T>` on their buttons and handle `Activated<T>` after `UiSet::Dispatch`; the help overlay's dismiss button too, so `MenuButton` could go. Career's `Action` enum is now its `UiAction` type; the hero-select handler calls `team::lock_in` for the lock-in decision.
- Removed: `ui::theme::MenuButton`, `frontend::widgets::{button, tile, compact_tile}` and their painters, the `crate::ui_theme` shim and the `frontend::widgets` palette re-export. New kit widgets `screen_button`, `screen_tile`, `compact_screen_tile`, `screen_label`; new `ButtonKind::Link` and `ButtonKind::Team(Team)` carry hero select's own blue and team colours (`ui::theme::{LINK, TEAM_GREEN, …}`).
- **Look (client):** colours, sizes and borders are unchanged; buttons are painted by `paint_pressables` from the effective interaction. Two hero-select buttons that never lit on hover now do: Back (`Secondary`, `HOVER`) and Refresh Studio (`Link`, like the wallet/account buttons next to it). Supporter buttons, card accent swatches, social wheel choices and the Combat Test value fields and toggles keep their flat look (no `ButtonStyle`).
- **Behaviour change (client, touch):** on a phone these buttons now activate on a completed tap (release inside the button, cancelled by a 10 px move), like the pause menu and career already did, instead of on touch-down; career's tab buttons join that too. Desktop clicks are unchanged. Social button presses are applied by `social_actions` later in the same frame (after the kit's dispatch) and dropped when social input is gated; career, the Combat Test panel (closed) and hero select (locked in) drop presses made while gated instead of leaving them queued.
- QA harnesses press by the same `Name`s through `crate::qa::NamedPresses` (a `SyntheticPress` for kit buttons, `Interaction::Pressed` for the rest); `sandbox/ui/qa.rs` presses by action with `SyntheticPress`. Combat Test controls gained `CombatTest…` ids and supporter buttons `Supporter…` ids.
- No wire change. Tests: client lib 586 → 606 after merging #50 (577 → 591 on its own); others unchanged.

### UI kit: scroll and modal registry
- Client (roadmap step 9b, items 1 and 2 of `docs/ui-kit.md`): one scroll system. `ui::scroll::ScrollArea` on a scrolling node says which inputs move it (wheel step per line and per pixel unit, PageUp/PageDown step, hover-only, touch-drag threshold, desktop/phone/all) and `scroll_areas` in the new `UiSet::Scroll` moves it with the touch path `mobile_ui` shipped (first finger owns the drag, nothing moves inside the threshold, window pixels converted by DPI and `UiScale`, clamped to the content). It replaces `mobile_ui::scroll_phone_panels` and `TouchScrollPanel`, `pause_menu::scroll_desktop_settings`, `career::scroll_desktop`, `social::scroll_chat`, `sandbox::ui::scroll`, `frontend::draft::scroll_panels`, `frontend::collection::scroll_collection` and the grid scrolling in `drag_to_rotate`, `team::scroll_avatar_roster`, `supporter::scroll_panel` and `edge_hud::scroll_rows`. Every panel keeps its wheel step, page step and drag threshold (table in `docs/ui-kit.md`); phone menus drag past `ui::gesture::TAP_SLOP`, the distance at which the tap recognizer cancels a tap, so a drag never presses a button.
- Client: a modal registry. `ui::modal::ModalStack` lists the open modals ordered by the z-index their roots are drawn at (shop, scoreboard, pause, career, phone server entry, supporter); `register_modal` keeps it in step with each modal's resource flag, and `input_context::register_modals` registers the six. `ModalRoot` marks each root; the tap recognizer sets the new kit-owned `Pressable::blocked` on every button outside the top modal, and scroll areas outside it do not move. The pause menu's `gate_buttons_behind_server_entry` (`Pressable::disabled` juggling) is gone: the server entry is simply on top. `input_context` reads `ModalStack::is_open()` instead of the pause, career, shop, supporter, scoreboard and server-entry flags; help, sandbox, social, front-end screens, the hero picker and phone orientation keep their own checks because they are not "a modal panel is open".
- **Behaviour change (client): top-only input.** While a registered modal is open, kit buttons (`Pressable`) and scroll areas outside it do not react: front-end screen buttons under the shell pause menu, the career entry buttons under any modal, pause buttons under the career modal (drawn in front of it), the Combat Test body, social chat log and draft/collection/hero grids under a modal. Before, a phone tap could reach the front-most `Pressable` behind a modal backdrop, and each panel scrolled under any modal.
- **Behaviour change (client): touch scrolling of the draft, loading, collection, supporter and scoreboard panels** follows the finger at any `UiScale` (the delta is converted like the phone menus; before, these moved by raw window pixels, the same only at `UiScale` 1), hit-tests with the DPI-corrected, clipped rect, and must start on the panel it scrolls (before, the supporter panel scrolled from a touch anywhere and the scoreboard from a drag that started anywhere). A second finger on the collection grid while the first turns the preview now scrolls the grid. Scrolling runs in `Update` (`UiSet::Scroll`) instead of `PostUpdate` for the pause menu, career, phone panels, social and supporter.
- No wire change. Tests: client lib 571 → 586 (566 without `qa`), shared 92 unchanged.

### Shared without I/O
- `shared` reads no environment variable and no file at runtime and depends on `serde` and `serde_json` only (roadmap step 13, slices 13a-13e). The sprite presentation roster moved to `client/src/sprite_roster.rs`; `shared` keeps the frozen sprite ids and their normalization. The asset root, avatar roster and Ekza store-avatar registry moved to `omoba_passport::{assets, avatars}` under the same names; `grant_verified_avatar` moved to `omoba_passport::entitlements`; `ekza-bevy-sdk` is no longer a dependency of `shared` (career-store, account-api and the harness stop compiling it).
- `CharacterChoice` is owned by `shared::wire` with the exact serde form of the SDK's `EkzaCharacter` (golden JSON unchanged) and listed in `wire_enums.rs`; the client converts it to the SDK type where it loads SDK models.
- **Behaviour change (server and client, O30): roster lookup.** Server and client read `RosterSource::from_env()` (`OMOBA_AVATAR_MANIFEST`, then `<asset root>/avatars/manifest.json`, then the embedded copy) once at startup and print `Avatar roster: N avatars from <path>` (or `from embedded manifest`). The three working-directory candidates (`client/assets/…`, `assets/…`, `../client/assets/…`) are gone; every launcher and package already resolves the manifest through `OMOBA_ASSET_DIR` or the executable-relative asset root.
- **Behaviour change (O5): roster validation at load.** A manifest entry with an `ekza-` slug or a passport boundary must satisfy the rule `register_store_avatar` applies (valid boundary, slug derived from it) or it is skipped with a warning; before, an `ekza-<hash>` entry without a boundary was admitted as a free cosmetic. The committed manifest already follows the rule. Join admission is otherwise unchanged.
- No wire change. Tests: shared 99 → 92, client lib 567 → 571, passport 18 → 26, server 297 (+3 ignored) unchanged, harness 22 + 24 unchanged; Python script tests 124.

### Process
- Pull requests merge only after every CI check on the PR is green (`docs/REFACTORING.md` rule 2), replacing "open and merge immediately". Recommended by the architecture report (O2) and approved by the maintainer.

### Server-driven debug access
- **Wire-visible, additive (roadmap 11f):** `ServerPacket::Snapshot` gains `debug_access: Option<DebugAccess>` (`{"toggles":bool,"practice":bool}`), serialized only when present (`skip_serializing_if`), so every existing snapshot and the golden JSON are byte-identical and `PROTOCOL_VERSION` stays 2. `shared::debug::DebugAccess` derives serde with `serde(default)` fields. The server sends `Some(debug_access())` in every world snapshot to a joined player, including release and worker rounds (both flags false there); unjoined recipients, the prejoin status reply and the lobby snapshot carry none. Old clients ignore the field; new clients on an old server fall back to `DebugAccess::for_match_mode(match_mode)`.
- **Behaviour change (client, roadmap 11e, approved by the maintainer on 2026-09-25):** the pause menu's practice page is now a "Debug tools" page driven by that access. God mode and a new speed boost line show wherever the toggles are allowed, so a dev match gets them without `OMOBA_DEBUG_UI`; the bots and 1v1 section only where practice commands are allowed; nothing in release or worker-allocated rounds (before, a worker round showed the practice page because its mode reads `"practice"`, and the server refused the commands). In Combat Test the page offers only an entry that opens the Combat Test panel, whose actor config owns the toggles.
- **Behaviour change (client):** the 0.5 s toggle re-send runs wherever the toggles are allowed (before: only with `OMOBA_DEBUG_UI`), and both toggles reset to off locally whenever they are not allowed (leaving practice, joining a worker round or a release match, a disconnect); before, only god mode reset, and only on leaving a practice match. `OMOBA_DEBUG_UI` still enables the HUD buttons and F2/F3 hotkeys (now shown and active only where the toggles are allowed), the on-screen log and F8 debug flight.
- Tests: shared 99 → 101, server 297 → 298 (+3 ignored), client lib 567 → 573 (547 → 553 without `qa`); harness 22 + 24 unchanged; Python script tests 124 unchanged.

### Pre-beta hardening
- **Behaviour change (server, O4): unjoined endpoints on a standalone server.** A standalone server (no `OMOBA_MATCH_SERVICE` role; the LAN and beta-host shape, bound to `0.0.0.0:4000` by default) created a pre-join endpoint for every UDP source address without a limit and sent each one the full vision-filtered world snapshot every 50 ms until `PLAYER_TIMEOUT` (5 s): about 100 snapshots per datagram. Now it keeps at most `MAX_PREJOIN_ENDPOINTS` (64) unverified endpoints (neither joined nor career-authenticated); datagrams from further new addresses are dropped, with a rate-limited log line, until one joins or times out. An unverified endpoint no longer receives the world: for each datagram it sends it gets one status snapshot, at most one per `PREJOIN_STATUS_INTERVAL` (250 ms), carrying the protocol meta, map identity, match mode, `your_id`, `join_error` and the `game_state` phase with empty player and world lists (under 600 bytes). It is the existing `snapshot` packet, framed after `Hello` as before, so there is no wire change and clients (which heartbeat with `Hello` every 2 s and join right away) connect, see join rejections and join as before. Joined and career-authenticated endpoints get full snapshots as before; public roles keep their own admission and are unchanged.
- CI (O6): the `scripts` job also runs the 42 `mobile/ios` tool tests (`make test-scripts` too). The asset-gate test class no longer skips as a whole when the denied historical files are absent: 27 of its 28 tests now run in CI, and only the test that renames each denied binary skips without `OMOBA_DENIED_ASSET_ROOT` or a full clone. Its git fallback is now reachable in a full clone.
- CI (O24): a new `android` job runs `cargo check -p client --target aarch64-linux-android --locked` on every push and PR, pointing cc-rs at the runner's preinstalled NDK (the blake3, ring and oboe-sys build scripts compile C and C++ even for `check`). A new `iOS compile check` workflow runs `cargo check -p client --target aarch64-apple-ios --locked` on macOS weekly and on demand; it does not gate pull requests.
- Protocol (O10): `shared/src/protocol/wire_enums.rs` lists the 43 enums the UDP protocol carries with their variants and matches each one exhaustively without a `_` arm, pinned to `PROTOCOL_VERSION`, so a new variant does not compile until someone decides between a protocol bump and tolerant decoding. A source scan fails when a new serde enum in `shared` is neither listed there nor marked as not carried over UDP. `ARCHITECTURE.md` protocol rules state the policy and the standalone endpoint bounds.
- No wire change. Tests: server 292 → 297 (+3 ignored), shared 94 → 99, client lib 567 unchanged, harness 22 + 24 unchanged; Python script tests 96 → 124 (+1 skipped), `mobile/ios` 42 (new in CI).

### Report fixes
- **Behaviour change (server, O3): movement under packet flooding.** The movement envelope added `MOVEMENT_POSITION_TOLERANCE` (0.10) to every `Transform`, so a client sending 120 transforms a second could cover 17 units a second instead of 5 (a normal 20 Hz client already got up to 7). The tolerance is now a budget: `HeroTimers::movement_slack` starts at 0.10, each transform may cover speed × elapsed time plus the slack, and what the step leaves unspent (capped at 0.10) carries to the next one. A single transform from a fresh budget is accepted exactly as before, and a 20 Hz client with ±15 ms arrival jitter is never clipped; a flood covers at most a second of speed plus one tolerance. The slack resets on round reset and on a session reclaim. `ARCHITECTURE.md` now says which commands carry `request_id` (`Cast` does not) and describes the budget.
- **Player-visible (client, O11):** career portraits load avatar thumbnails through `passport::thumbnail_asset_path`, so store avatars come from `ekza://avatars/…` instead of a bundled `avatars/` file that does not exist (the portrait was blank).
- **Player-visible (client, O7):** the snapshot apply stage compares the draft row's loadout with `TeamSelection` before writing it, so an unchanged prematch snapshot (up to 20 a second in the draft) no longer marks it changed and rewrites the settings file. The settings file is written to `<name>.tmp`, synced and renamed over the old one, so an interrupted write can no longer truncate it and lose `client_session_id`.
- **Player-visible (client, O16):** offline practice follows the server's formulas. The "Level 6" local hero and ring bots get level-6 HP and mana pools (`max_hp_for_level`, new `shared::hero_balance::max_mana_for_level`) instead of level-1 pools; the duelist's mana pool uses its own level. Self heals, mana restores and cast damage are scaled by rank and level power as in `sim/cast.rs` (a 20-HP heal is 23.9 at level 6), mana costs by rank; dead heroes no longer regenerate mana; a dead local hero cannot cast; Q is recorded as `Attack`, like the server, via the new `PlayerActionKind::for_cast` (which the server now uses too). Harness bots are untouched.
- Server (O13): `sim/cast.rs` resolves its target with `basic_attack::resolve_hostile_target` instead of a copy of it (same rules; about 70 lines removed). The projectile `joined` check is unchanged.
- Server (O17): the round lifecycle moved out of the logging function: `settle_finished_round` finalizes a won round as Completed and starts the rematch timer, called by the tick right after `record_match_metrics` and by the career queue and play-again paths that relied on the old side effect. `restart_round` now finalizes an unsettled won round as Completed (with its winner) and anything else as Abandoned; before, a restart in the Victory state before a tick settled it recorded Abandoned.
- Server (O29): the career worker's outbox recovery is a pure `recover_outbox(&Path)` with temp-directory tests (terminal kept, live Start/Checkpoint turned into an unrated Interrupted settle carrying its allocation, rejected ids remembered, unreadable receipts left on disk). The worker is otherwise unchanged.
- Client (O25): the hero-select lock-in decision is a pure `team::lock_in(...)` returning `Ignore`, `Reconnect` or `Join { command, screen }`, with a test over every connection/mode combination; no file move.
- No wire change. Tests: server 285 → 292 (+3 ignored), client lib 562 → 567 (542 → 547 without `qa`), shared 94, harness 22 + 24 unchanged; Python script tests 96.

### Gate hardening
- CI gains a `postgres` job (`postgres:16` service with a health check) that runs on pushes to `main`, on pull requests and nightly (the workflow now also has a nightly `schedule`). It runs `scripts/postgres_tests.py`, which checks the database is reachable, applies the career and portal migrations, creates the restricted runtime roles from `account-api/ops/grants.sql` and runs every career-store, account-api and server test with `--include-ignored` (the 35 PostgreSQL tests that no CI run executed before). `make test-postgres` runs the same locally with `OMOBA_TEST_DATABASE_URL`; it is not part of `make check`. The documented command `cargo test -p server career_store -- --ignored`, which has selected no tests since career-store became its own crate, is corrected in its three places.
- `postgres_live_udp_signed_profiles_queue_real_cast_and_durable_history` fails instead of passing silently when `OMOBA_REQUIRE_TEST_DATABASE` is set (as the script does) and no database URL is given; without either variable it still skips.
- Fix the `match_pool` flake: the coordinator's `flock` survived dropping the pool while another thread was spawning a child (the child shares the lock's open file description until `exec`). `Pool` now unlocks explicitly on drop; the test holds a duplicate descriptor across the drop to pin it.
- Harness: the server's stdout and stderr (stderr was discarded) are kept in a 200-line ring buffer and printed when a test panics while holding the server, and included in start-up errors; a prebuilt `target/debug/server` older than `server/src` or `shared/src` produces a warning.
- Hygiene: the server no longer depends on Bevy, its `sqlx` is a dev-dependency, career-store drops an unused `serde`; the Ekza SDK revision is one `[workspace.dependencies]` entry; five stale `allow(dead_code)` and five local clippy allows that repeat workspace allows are removed (the server's unused `SKILL_SLOT_COUNT` goes with them); the harness uses `shared::math::hero_yaw_towards`; the offline duelist's HP uses `hero_balance::max_hp_for_level`; this file has one `[Unreleased]` section again; `LICENSING.md`, `ARCHITECTURE.md`, `REFACTORING.md` and `mobile/ios/TESTFLIGHT.md` are brought in line with the code.
- No gameplay or wire change. Tests: server 283 (+3 ignored), shared 88, client lib 561, harness 22 + 24 unchanged; PostgreSQL job locally: career-store 28, account-api 23, server 286, all passed; Python script tests 93 → 96.

### Client debug module and session accessors
- New `client/src/debug/` module (roadmap slice 11d). `god_mode.rs` moved to `debug/hud.rs`, `debug_console.rs` to `debug/console.rs` and `practice_sandbox.rs` to `debug/tools_page.rs`; entity `Name`s and test ids are unchanged, and no re-exports are left at the old paths. `DebugToggles { god_mode, speed_boost }` replaces the three client copies: `DebugToggleState` (HUD god mode), `PracticeSandboxState.god_mode` (the practice page's line) and `player::DebugSpeedBoost` (HUD speed boost, read by local movement). The HUD hotkeys and buttons, the practice page, local movement and the local-player snapshot stage read it; `mirror_debug_flags_to_network_state` and `NetworkState.speed_boost_active` are gone because `apply_snapshot_local_player` now reads `DebugToggles` directly (16 parameters). The 0.5 s re-send is `debug::resend_debug_toggles`, still only while the HUD is enabled (`OMOBA_DEBUG_UI` and not in Combat Test).
- `NetworkCommand::Debug(DebugCommand)` replaces `SetGodMode`, `SetSpeedBoost` and `Practice`; `send_network_commands` sends `command.to_packet()` behind the same `join_confirmed()` gate, so the packets are byte-identical. The offline simulation routes every debug packet through `DebugCommand::from_packet` into one `Simulation::debug`, where the speed boost is an explicit no-op (offline accepts any finite client transform). The practice page's visibility is `DebugAccess::for_match_mode(match_mode).practice` instead of the `"practice" | "offline_practice"` literal (same result).
- New `DebugPlugins` group (`SandboxPlugin`, `PracticeSandboxPlugin`, `GodModePlugin`, `DebugConsolePlugin`), added right after `GameplayPlugins`, where the four used to be last, so the build order is unchanged.
- `ClientSession` is encapsulated (roadmap slice 15e, which completes step 15): every field is private to `net`. Outside code reads `state()`, `join_in_flight()` (the old `join_flow_committed`), `server_addr()` (the old `server_addr_display`) and `joined_prematch()`, next to the existing `is_connected()`, `is_offline()`, `join_confirmed()`, `has_committed_join()`, `join_blocked()`, `join_rejection()` and `is_choosing_loadout()`; `abandon_join()` stays the only public write. Tests use new `#[cfg(test)]` setters (`set_state_for_test`, `set_join_in_flight_for_test`, `set_server_addr_for_test`, `set_joined_prematch_for_test`, `clear_last_join_for_test`) next to the existing constructors.
- No wire change. Behaviour is unchanged except where the three copies used to disagree, which only shows with `OMOBA_DEBUG_UI`: the practice page's god mode line now also shows a god mode turned on with F2 or the HUD button, and leaving a practice match now also clears the HUD's god mode (before, the HUD kept showing and re-sending it into the next match). The clear happens on the edge out of a practice match, so a HUD toggle in a dev match is kept. Tests: client lib 561 → 562 (541 → 542 without `qa`), for the test that pins the practice reset and the dev toggle surviving; shared unchanged.

### Debug command family
- New `shared::debug`: `DebugCommand { GodMode(bool), SpeedBoost(bool), Practice(PracticeCommand) }` is one in-process type for the development toggles and the practice sandbox. It has no serde derives: `to_packet()` and `from_packet(&ClientPacket)` map it onto the existing `SetGodMode`, `SetSpeedBoost` and `Practice` packets, which stay the wire encoding (no new `ClientPacket` variant, golden strings and `CLIENT_PACKET_TAGS` unchanged; a test pins every command's encoding to them). `DebugAccess { toggles, practice }` with `for_match_mode(&str)` (`dev`: toggles; `practice` and `offline_practice`: both; anything else: neither) and `allows(DebugCommand)`. The constants `DUMMY_MAX_HP`, `DUMMY_DISTANCE` and `OFFLINE_PRACTICE_MODE` moved here from `server/src/bots.rs` and `client/src/net/offline.rs`. `shared::practice` stays and is re-exported from `shared::debug`.
- `PracticeCommand` gained `#[serde(other)] Unsupported`: a practice command with an unknown `kind` now decodes and is ignored by the server and the offline simulation instead of failing the whole datagram, so future practice commands are additive. The datagram now counts as traffic from the endpoint like a refused practice command did (it refreshes the endpoint's last-seen time) and still runs nothing.
- New `server/src/debug/` (`mod.rs`, `toggles.rs`, `practice.rs`): `ServerRuntime::debug_access()` (the toggles with `rules.debug_commands`, practice with `rules.fills_with_bots`, each only without a worker allocation; a test pins it to `DebugAccess::for_match_mode(rules.mode_id())` for every mode) and `ServerRuntime::handle_debug(addr, DebugCommand, now)`, the one entry point. The practice orchestration (the command handler, the dummy anchor, the duelist set-up) moved out of `bots.rs`; the roster primitives (`spawn_bot`, `remove_bot`, `remove_all_bots`, `place_dummy`) and the bot AI stay there. `runtime/handlers/debug.rs` is now `runtime/handlers/tools.rs` with only the Combat Test `Sandbox` packet. The dispatcher arms keep their positions, clocks and control flow (`Practice` before the paused-sandbox gate on the wall clock, always skipping the post-command tail; the toggles after it on the simulation clock, running the tail once applied) and convert the packet with `DebugCommand::from_packet`.
- New pure planners: `shared::progression::skill_upgrade_order(class, level, ranks, points)` (the ultimate first once unlocked, then Q, W, E) and `shared::shop::plan_purchases(class, gold, owned)` (greedy in the class's recommended order). Server `auto_rank_skills`/`auto_shop` (lane bots and the practice duelist, still one ordinary upgrade or purchase per step), the harness bots' `choose_shop_item` and the offline duel (its `ranks_for_level` and `shop_with` are gone) use them; the catalog's starter-budget test uses `plan_purchases` instead of a local copy. A temporary equivalence test compared the old and new code over every class × level 1-10 × budget 0-1000 (server: every rank vector and point count, every owned-item subset; harness: every owned subset and eligibility; offline: the real `StartDuel` path) and passed before the old code was deleted.
- No other behaviour change and no wire-visible change. Tests: shared 88 → 94 (command encodings, unknown practice kind, access table, two upgrade-order tests, purchase plans), server 283 → 285 (+3 ignored; access parity, unknown practice kind over a datagram), client lib 549 and harness 22 + 24 unchanged.

### Client snapshot stages and session reactions
- The `SnapshotApply::Entities` stage is split into `LocalPlayer`, `RemotePlayers`, `Projectiles`, `Structures`, `Minions` and `Neutrals`, chained between `Resources` and `Finish` inside `ClientNetPipeline::ApplySnapshot`. `LocalPlayer` runs the Draft despawn (every hero, local and remote) or closes the gate with `LocalPending` when the listed local hero has no team and no committed join; the other five run only while the gate is `Full`. The `Transform` `ParamSet` gave way to per-stage filtered queries (hero `With<Player>, Without<MainCamera>`, camera `With<MainCamera>, Without<Player>`, `With<NetworkProjectile>`, `With<NetworkStructure>`, `With<NetworkMinion>`, `With<NetworkNeutral>`), and the dash VFX are still written local first, then remote. The three local-hero spawn bundles (2D sprite, 3D scene, mesh fallback) share one `local_hero_components` helper with the same component set. `SnapshotUiState` is removed. `SnapshotApplied` gains `local: LocalHeroApply` (`Unchanged`, `Updated { entity, corrected, dashed }`, `Spawned { entity, position, team }`, `Cleared`); nothing outside the tests reads `SnapshotApplied` yet.
- The combat round reset (`combat/round_reset.rs`) and the mobile-controls round clear (`read_mobile_controls`) react to `SessionEvent::RoundChanged` instead of tracking the round themselves; `CombatRoundIdentity` and `MobileControls.round_identity` are deleted. Both still run in the frame the new round is applied (after `ApplySnapshot`, whose flush writes the event) and before input. The polling round checks in the shop, the edge HUD, the Combat Test sandbox and the draft screen are unchanged, because they also react to the zero ids a teardown leaves.
- `CareerClient::clear_account()` and `SocialClient::clear()` run on `SessionEvent::ServerScopeReset` (`career::clear_account_on_scope_reset`, `social::clear_on_scope_reset`), and the front end requests the Home screen on `SessionEvent::Left` (`frontend::return_home_on_leave`), all in `SessionReactions`, the same frame as before. `update_session_lifecycle` no longer takes `CareerClient` or `SocialClient` and no longer inserts `PendingScreen`; it keeps clearing `TeamSelection.team`, taking the lobby address from `MatchServiceClient` and signing `CancelQueue` with `CareerIdentity`.
- No behaviour or wire change. The one scheduling difference: each entity stage's Commands are applied at their own sync point, so later stages see earlier spawns and a stale minion is despawned before the neutrals are reconciled instead of after; no stage looks up entities spawned in the same frame by another stage. Tests: client lib 557 → 561 (537 → 541 without `qa`): what `LocalHeroApply` reports (spawn, update, correction, dash, Draft clear) together with the local-then-remote dash VFX order, the teardown gap keeping the last round (moved here from the combat test), same-frame career and social clearing on a scope reset with the next frame's career view surviving, and `Left` requesting Home. The combat round-reset and mobile round-clear tests now feed `RoundChanged`, and the offline leave test runs the front end's reaction. Shared 88 unchanged.

### Client session events
- New `SessionEvent` message (`crate::net::SessionEvent`, registered by `NetworkingPlugin`) for the session's lifecycle edges: `TransportStarted { addr, offline }` (every `spawn_network_transport`), `Connected` (the first applied snapshot of a connect attempt), `Joined { your_id }` (once per join attempt, when `join_confirmed()` becomes true), `Rejected(JoinRejection)` (when the join error changes to a new rejection: protocol or map-geometry mismatch and server rejections in ingest, a denied avatar ticket, the transport's protocol-mismatch signal), `JoinExhausted` (retry budget spent or the Join could not be queued), `Disconnected { reason, reconnecting }` (every teardown; `reconnecting` is false when the protocol-mismatch branch cancels the reconnect), `Left { returning_to }` (`LeaveMatch`), `ServerScopeReset` (wherever career and social are cleared: `StartOffline`, `ConnectTo` to a new address, `ConnectAllocated`, `LeaveMatch` back to the lobby) and `RoundChanged { previous, current }` (a snapshot of another round; zero ids are skipped and a reconnect to the same round is not a change, as `CombatRoundIdentity` does it).
- Emission goes through `ClientSession.outbox` (crate-private to `net`); `flush_session_events` writes the queue as messages at the end of `ClientNetPipeline::ApplySnapshot` and after `retry_pending_join` in `SessionLifecycle` (it bypasses change detection, so `ClientSession` change ticks are as before). New `NetworkState.last_round` and `ClientSession.announced_join`; `TeardownReason` is `pub(crate)`. New empty `SessionReactions` set, ordered after `SessionLifecycle`, for same-frame consumers. Nothing reads the events yet.
- `apply_server_snapshot` is split into the chained `SnapshotApply::{Begin, Session, Resources, Entities, Finish}` stages, all inside `ClientNetPipeline::ApplySnapshot`: `Begin` moves the pending frame into the new `StagedSnapshot`, `Session` and `Resources` are the old first part (connection state, `GameStateSnapshot`, prematch loadout, Draft gate), `Entities` is the old remainder unchanged (both early returns now record the gate), and `Finish` writes the new `SnapshotApplied { meta, your_id, round, outcome }` message (`ApplyOutcome::{Full, Draft, LocalPending}`, no reader yet) and clears the staged frame. `snapshot_apply_systems()` builds the chain for the plugin and the net test apps. `SnapshotUiState` lost `GameStateSnapshot` and stays until the entity stage is split (15b2).
- No behaviour or wire change. Tests: client lib 549 → 557 (529 → 537 without `qa`): Connected before Joined, a reconnecting `Disconnected` on teardown, no `RoundChanged` on a same-round reconnect but one for a new match, one `Rejected` for a geometry mismatch, the protocol-mismatch teardown, the scope-reset/transport/leave order, and the two early-return gates (Draft leaves world entities alone; a listed local hero without team or join spawns nothing). Shared 78 unchanged.

### Data-driven catalogs
- New `shared/assets/catalog/heroes.json` and `shared/assets/catalog/items.json` (`schema_version` 1) hold everything that differs per class or per item: display name, tagline, draft role, base HP, growth caps, basic attack, projectile style, the Q/W/E/R kit (id, name, description, targeting, mana cost, cooldown, cast range and one of projectile damage, self heal or self mana restore) and the recommended item order; item name, description, cost and bonuses. Uniform rules stay in code: `HeroClass`, `ItemId`, `SkillSlot`, rank scaling, unlock levels, the global values in `shared::hero_balance`, `STARTING_GOLD`, `INVENTORY_CAPACITY`, `SHOP_RADIUS` and the Warden's jungle passive.
- New `shared::catalog`: both files are embedded with `include_str!` and parsed once into `LazyLock` tables through private `deny_unknown_fields` structs, then validated (classes and items match their enums one to one and in order, four abilities with exactly one effect each and targeting consistent with it, unique ability ids, positive HP, costs and cooldowns, multipliers of at least 1, flat bonuses of at least 0, known projectile style and bonus fields, every item recommended exactly once per class). Bad data panics with the file and the entry. `catalog::ensure_loaded()` runs first in the server's `runtime::run` and the client's `main`. There is no runtime override; client and server must agree.
- The accessors keep their names and signatures and read the catalog: `basic_attack_for_class`, `HeroClass::{display_name, tagline, primary_role, abilities, ability}`, `ability_for_class_slot`, `hero_balance::{base_hp, basic_damage_multiplier, attack_rate_multiplier}`, `shop::{item, recommended_items}`, `ProjectileStyle::for_class`. They are no longer `const fn`. `AbilityDefinition` and `ItemDefinition` are unchanged and still `Copy` (their strings are leaked once per process). The `WARRIOR/MAGE/RANGER/CLERIC/WARDEN_ABILITIES` constants and `shop::ITEMS` are removed; the new `shop::items()` and `ItemId::ALL` replace them. `ItemId::from_id` searches the enum, so wire decoding never touches the catalog. `hero_balance::DEFAULT_MAX_HP` is the literal `220.0`, pinned to `base_hp(Warrior)` by a test.
- The item count is no longer tied to `INVENTORY_CAPACITY`: the late-game preset and the server tests that fill an inventory take at most `INVENTORY_CAPACITY` items, and the practice comment "the cap buys the full inventory" is now a test.
- Python: new `scripts/catalog.py` reads the same JSON. `combat_test.py --hero` choices, `verify_beta_match.py` item costs and offensive slots (a slot is offensive when its ability deals projectile damage) and `capture_combat.py` projectile styles come from it.
- No gameplay or wire change: a migration test compared every catalog field with the old Rust tables bit for bit (`f32::to_bits`) before they were deleted, and the snapshot byte pins and golden JSON tests are unchanged. Tests: shared 78 → 88 (eight catalog tests, `DEFAULT_MAX_HP` against the Warrior base HP, the duel gold cap), server 283 (+3 ignored), client lib 549 and harness 22 + 24 unchanged; Python script tests 86 → 93.

### Client plugin groups and qa feature
- New `client/src/plugins.rs` with four `PluginGroup`s: `NetPlugins` (persistence, networking, match service, career identity), `UiPlugins` (UI kit, mobile controls, mobile UI, frontend, team select, game-state overlay, match HUD, edge HUD, minimap, shop, help, pause menu, social, career, supporter, StoreKit), `GameplayPlugins` (maps, input context, player, combat, and the debug tooling: Combat Test sandbox, practice sandbox, god mode, debug console) and `PresentationPlugins` (camera, scene setup, model scale, combat visuals and feedback, VFX, reactions, team vision, audio, map visuals, the 2D sprite backend and the 3D model backend). `main` is now `DefaultPlugins`, one `PlayerVisualMode::from_environment()` insertion, `.add_plugins((NetPlugins, UiPlugins, GameplayPlugins, PresentationPlugins))` and `QaPlugins`; the tuple-size workarounds are gone. `SpriteVisualsPlugin` no longer reads the environment and only `init_resource`s the mode (the default, `Models3d`, when added alone). The build-time chain `UiKitPlugin` → `MobileControlsPlugin` → `MobileUiPlugin` is kept at the head of `UiPlugins`; the QA plugins build last. Registration inside every plugin is unchanged; because plugins now build in a different order, the multi-threaded executor may run mutually unordered systems in a different relative order than before (no ordering constraint was added or removed).
- New `qa` cargo feature on `client` (`default = ["qa"]`). The QA harnesses moved to `client/src/qa/` (`animation_qa`, `visual_qa` with `beta_ui_qa`, `edge_hud_qa` and `navigation_qa`, `targeting_qa`, `combat_qa`, `map_qa`, `forest_pickup_qa`, `team_vision_qa`, `frontend_qa` with `frontend_qa/avatar.rs` and `frontend_flow_qa`, `social_qa`, `audio_qa`, `offline_qa`, `career_visual_qa`), and `qa/mod.rs` owns `QaPlugins`. The supporter screenshot capture (`OMOBA_SUPPORTER_QA_DIR`) moved from `SupporterPlugin` to `qa/supporter.rs`. The animation audit entry in `main` and the Combat Test panel harness (`sandbox/ui/qa.rs`, kept in place) are `cfg(feature = "qa")`; `OMOBA_QA_SUPPORTER` and `OMOBA_CAREER_QA_OUTPUT` only take effect with the feature. Scripts, `make` targets, packaging and mobile builds are unchanged because the feature is on by default.
- `cargo clippy -p client --lib --no-deps --no-default-features -- -D warnings` runs in CI and as `make check-no-qa` (part of `make check`). Production items only the harnesses read are `#[cfg(feature = "qa")]` and items the harnesses and tests read are `#[cfg(any(test, feature = "qa"))]` (`MinimapQaScene`, `MapPropInstance.role`, `DamageNumber.event_id`, `SocialClient`'s QA hooks, `CareerClient::present_visual_fixture` and a few accessors). No behaviour change and no wire change; client lib tests 549 (529 with `--no-default-features`).

### Client combat and player modules
- `client/src/combat.rs` (3836 lines) is split into `client/src/combat/`: `mod.rs` (`CombatPlugin`, `configure_target_presentation`, re-exports), `cooldown.rs` (`LocalCastCooldown` and its sync systems, `effective_cast_duration`, `local_hero_class`), `feedback.rs` (`ActionFeedback` and its label), `round_reset.rs`, `selection.rs` (`TargetState`, `WorldPointerState`, `TargetCandidates`, pick radii, `select_target_system` and the nearest/screen pickers), `cast.rs` (`PendingCast`, `try_cast_slot`, `queue_cast_request`, the cast and pending-cast systems, `within_cast_range`), `mobile.rs` (mobile cast and utility, assisted targeting), `hotbar.rs` (skill bar UI and upgrade input), `bars.rs` (world HP/mana bars and `CombatVisualAssets`) and `marker.rs` (target ring). `client/src/targeting.rs` moved unchanged to `combat/targeting.rs`; `lib.rs` re-exports it as `crate::targeting`. The 22 inline tests are `combat/tests.rs`, and `target_presentation_tests.rs` moved next to them.
- `client/src/player.rs` (3135 lines) is split into `client/src/player/`: `mod.rs` (`PlayerPlugin`, `DebugSpeedBoost`, the constants, `ground_origin_y`, re-exports), `input.rs` (desktop and mobile movement input, route planning, viewport picking), `motion.rs` (`Jumping`, `move_player`, the sandbox visual clock, jump, gravity, collisions, `hero_movement_multiplier`), `respawn_ui.rs` and `animation.rs` (`register_hero_animation_systems` and the hero animation pipeline); the two inline test modules are `tests.rs` and `animation_tests.rs`.
- Moves only: bodies, comments and test names are unchanged, system registration and ordering are unchanged, and `mod.rs` re-exports every item other modules import, so no file outside the two directories changed its imports. Items, fields and methods shared between the new files or used by the test modules became `pub(super)`; nothing became `pub(crate)`. No behaviour change and no wire change; client lib tests stay at 549 (only `targeting::tests::…` gained the `combat::` prefix).

### Client domain and render gates
- New `client/src/domain/` holds the client-side model types that `net`, gameplay and presentation share: the new `RoundId` (`round.rs`: `server_epoch` + `match_id`; `RoundId::from_meta(&SnapshotMeta)` is `None` when either part is zero) and, moved verbatim, `Team` with its `shared::map::Team` conversions and `PartialEq` bridges and `as_str` (`team.rs`), `CombatStats` with `MAX_HP`/`MAX_MANA` (`stats.rs`), and the markers `Player`, `PlayerBody`, `VerticalVelocity`, `RemotePlayer` plus the movement intents `MovementTarget`/`MovementRoute` (`actors.rs`). The old paths (`crate::team::Team`, `crate::combat::{CombatStats, MAX_HP}`, `crate::player::{Player, PlayerBody, VerticalVelocity, MovementTarget, MovementRoute}`, `crate::net::RemotePlayer`) re-export them, so no caller changed its imports. `Team::ui_color`/`ui_hover_color` stay with the team-select UI in `team.rs`. `CombatPointerInputSet` and `WorldMovementInputSet` moved to `input_context.rs` (re-exported from `combat`). The combat round reset and the mobile-controls round clear keep `Option<RoundId>` instead of a `(u64, u64)` tuple, with the same semantics.
- New run conditions `sprite::in_models3d()` and `sprite::in_sprite2d()` (`resource_exists_and_equals`, so a missing `PlayerVisualMode` runs neither backend instead of panicking). The 2D backend (sprite proxies, `presentation2d`, `world2d`) and the 3D backend (`presentation3d`, Verdant, jungle, minions and creature assets, bosses, decor, the map-visual prop chain and river repair, projectile models, and `world.rs` model sync, VRM double-siding and lighting) now register under them. Every plugin is still added, because 2D resources are read in both modes. The systems keep their internal mode checks. Systems that branch on the mode (camera, snapshot apply, combat bars, targeting, VFX, minimap, team vision, projectile trails, movement, hero animation) and the battlefield mist overlay are not gated. No behaviour change: the gated systems were already no-ops in the other mode. The one difference is resources that go unused: in 2D the client no longer creates the projectile model meshes and materials or an empty boss asset cache. No wire change; client lib tests 543 → 549 (`RoundId`, the two conditions, opposite-mode and missing-mode backend apps).

### Packet handlers
- New `server/src/runtime/handlers/`: one handler per `ClientPacket` variant, grouped by concern (`join.rs`, `movement.rs`, `combat.rs`, `utility.rs`, `shop.rs`, `debug.rs`, `session.rs`), each a `ServerRuntime::handle_<variant>(addr, <fields>, now) -> ControlFlow<()>` holding the former `match` arm verbatim. `Break` replaces the arm's early `return` and skips the post-command tail (endpoint touch, sandbox roster, practice bots, prematch, round start, career registration); `Continue` runs it. `runtime/dispatch.rs::handle_packet_authorized` keeps its ordered pre-checks and is now one `match`: `Leave`, the career-flow `RequestRematch`, `Practice`, `Sandbox` and the paused-sandbox gate are its first arms, in the old order, followed by one line per handler; the `unreachable!` arms for `Leave`, `Practice` and `Sandbox` are gone.
- Explicit imports: `server/src/main.rs` is the module list and `fn main`. The 24 crate-root glob re-exports (`use balance::*`, `pub(crate) use entities::*`, `pub(crate) use sim::{cast::*, …, *}`, …) and the root `use shared::…`/`use std::…` lines that fed them are removed; every module imports what it uses (`use crate::entities::ConnectedPlayer;`, `use shared::wire::GameState;`), and `use crate::*;` is gone (26 sites, plus 20 file-level `use super::*;` in direct children of the crate root). Test modules keep `use super::*;` for their parent module only.
- No behaviour change and no wire-visible change; test counts unchanged (server 282 + 3 ignored, shared 78).

### Server ports
- New `server/src/career_port.rs`: `trait CareerPort` is everything the simulation asks of the account and result store (`enabled`, `new_result_id`, `profile`, `supporter_aura`, `authenticated_session`, `gameplay_principal`, `view`, `forget`, `touch`, `set_playing`, `recovery_confirmed_since`, `handle`, `poll`, `take_match_requests`, `take_cancelled`, `take_social`, `take_settled`, `start`, `checkpoint`, `settle`, `started`, `start_rejected`, `start_error`, `forget_start`, plus the `test_*` hooks under `cfg(test)`). `CareerRuntime.backend` is a `Box<dyn CareerPort>`. `career_backend.rs` is restructured around a `JobLink`: `CareerBackend<L>` is the signed-account state machine (challenges, sessions, replay protection, pending records), `WorkerLink` is the bounded channel pair to the PostgreSQL worker thread (the production `CareerBackend`), and the test-only `MemoryLink` runs the identical logic on the tick thread. `MemoryCareer::test_backend(epoch)` is the old fixture (enabled, nothing acknowledged until a `test_ack_*` hook, jobs kept in `link.jobs`); `MemoryCareer::immediate(epoch)` acknowledges every job at once the way a healthy worker would (login creates a profile, a start is started, a settle is saved, an access refresh keeps the key active); `MemoryCareer::disabled(epoch)` is the guest-only server without a database URL.
- New `server/src/runtime/ports.rs`: `trait Transport { recv, send_to, local_addr }` (non-blocking, `WouldBlock` ends the receive loop) with `UdpTransport(UdpSocket)` and the test-only `MemoryTransport` (shared inbound queue and captured outbound datagrams); `trait Clock { now }` with `SystemClock` and the test-only `ManualClock` (advanced by the test). `ServerRuntime { transport: Box<dyn Transport>, clock: Box<dyn Clock>, .. }` replaces the `socket` field; `prepare_tick`, the receive loop, the passport-admission completions, the sandbox's snapshot and roster clocks and the constructor read `clock.now()` instead of `Instant::now()`; leaf helpers keep taking `now`. `ServerRuntime::with_ports(transport, clock, server_epoch, career, config, map)` is the one constructor; `new_with_map` and the test-only `new(socket, config)` wrap it with the UDP transport, the system clock and the environment's career backend, so existing fixtures are unchanged; `ServerRuntime::for_test(MemoryTransport, ManualClock, MemoryCareer, config)` is the socket-free fixture. Three tests run on it (a practice start, a release-mode roster check, a new whole-runtime session timeout); a new career test pins the immediate acknowledgements. `run()` and the 10 ms loop are unchanged. No behaviour change and no wire-visible change.

### Match rules
- New `server/src/match_rules.rs`: `MatchRules` is the one place that turns the match mode into decisions. `MatchRules::for_mode(mode, team_size)` fixes `team_assignment` (`Balanced` in release, `ClientChoice` in dev, `PracticeSeat` in practice), `start` (`FullRoster` in release, `FirstJoin` otherwise), `prematch_roster` (`Present` in dev, `Full` otherwise), `fills_with_bots` (practice), `debug_commands` (dev and practice), `combat_sandbox_allowed` (dev), `career_credit` (release), `local_results` (practice) and `career_flow` (not practice). `ServerRuntime.rules` replaces `match_config`; the dispatcher, formation, bots, prematch, sandbox and career code read the field they need instead of comparing the mode, and the runtime conditions they combined with (a worker allocation, the sandbox being enabled, a prematch-capable join) stay where they were. `MatchMode`, `MatchConfig` and the env parsers moved from `formation.rs` into the new module unchanged. No behaviour change and no wire-visible change; a unit test pins the per-mode table.

### Hero stats and redaction
- New `server/src/hero_stats.rs`: `StatModifiers` (`ConnectedPlayer.modifiers`) is the one overlay on top of class, level and gear: `damage_mult`, `attack_speed_mult`, `move_speed_mult`, `armor`, `resistance`, `base_max_hp` and the rule flags `god_mode`, `infinite_hp`, `infinite_resource`, `no_cooldowns`, `unlock_all`, `bypass_vision`, `grant_xp`, `respawns`; `Default` is normal play. It replaces `ConnectedPlayer.sandbox` (the stored `ActorConfig`), `sandbox_infinite_hp`, `god_mode` and `speed_mult`, and every `sandbox.is_some()` gate in the simulation (vision bypass, XP skip, respawn skip, cooldown and resource checks) now reads the flag it needs. The effective-stat formulas live there once: `combat_bonuses`, `basic_attack_damage`, `basic_attack_cooldown`, `ability_cooldown`, `skill_recovery`, `move_speed`, `movement_envelope`, `max_hp`, `max_mana`, `mitigate`; `sandbox::effective_*` and the duplicated movement, attack-speed and max-pool arithmetic in `session.rs`, `bots.rs` and `sandbox.rs` are gone.
- `sandbox::SandboxRuntime::apply_actor` converts an `ActorConfig` into modifiers plus the hero's loadout once and keeps the config (by hero id) only to echo it in the telemetry, with the values the hero has owned since (ranks, inventory, the god-mode and speed toggles) read back from the hero; the hand-copies from `apply_skill_upgrade`, the debug toggles and the shop's re-apply on purchase are gone. The practice dummy's flat HP is `base_max_hp`. No sandbox telemetry or owner-view change; a sandbox purchase no longer resets the actor's unspent skill points.
- Wire-visible: `public_view` now blanks the private economy for everyone but the owner. Non-owners, teammates included, receive `gold`, `earned_gold`, `inventory`, `item_bonuses`, `last_purchase`, `basic_attack_request_id` and `utility.last_request_id` at their serde defaults; level, XP, ranks, HP, mana and the cooldown copies stay public. `snapshot::build_players_snapshot(world, recipient, now)` builds the recipient's own entry through `owner_view` and the rest through `public_view`, in the sandbox too. No protocol version bump (every blanked field is `#[serde(default)]`); the client reads another player's economy nowhere (remote heroes do carry a `PlayerEquipment`, built from the blanked fields, but every reader of it queries the local `Player`; the scoreboard's earned gold comes from the ledger).

### Hero state
- New `server/src/hero.rs`: the authoritative hero lives in server-owned structs. `Hero` holds `identity: HeroIdentity` (id, `is_bot`, team, class, character, avatar, sprite, supporter aura; set at join or reconnect, never by the simulation), position, yaw, HP and mana, `progress: HeroProgress` (XP, level, next-level XP, skill points, ranks), `utility: HeroUtility` (`last_request_id`, `dash_sequence`) and `last_action: HeroAction` (sequence, kind, slot). `HeroEconomy` holds gold, earned gold, inventory, item bonuses, the last purchase receipt, the basic-attack request mark and the former loose `purchase_sequence` and `gold_income_remainder`. `ConnectedPlayer { hero, economy, timers, .. }` replaces `ConnectedPlayer.state`; the wire `PlayerState` is no longer stored anywhere on the server.
- `PlayerState` is built only by the views: `ConnectedPlayer::owner_view` maps `hero` and `economy` onto the wire struct and fills the derived cooldown, utility-clock and shop fields; `public_view` still equals it. `shop_is_available` and `neutral_horizontal_distance_sq_from_anchor` take `&Hero`; `apply_level_up` and `grant_player_xp` take `&mut Hero`; `Hero::new(id, spawn)` is the pre-join placeholder the join packet then fills.
- No wire-visible change: snapshot bytes are identical for every recipient. `server/src/tests/player_view.rs` now compares the view against a hand-written `PlayerState` literal built from `hero` and `economy` plus the hand-computed clocks, so the field mapping is pinned independently of `owner_view`.

### Hero views
- The replicated `PlayerState` is a view: `ConnectedPlayer::owner_view(now, map, phase)` fills the cooldown copies (`basic_attack_cooldown_secs`, `basic_attack_remaining_secs`, `skill_cooldown_remaining_secs`, `skill_recovery_remaining_secs`), the utility clocks (`dash_remaining_secs`, `haste_remaining_secs`, `haste_active_secs`) and `shop_available` from the authoritative timers at the tick's `now`; `public_view` is the redaction hook and equals the owner view for now. `snapshot::build_players_snapshot(world, now)` builds every replicated player through it. The stored `ConnectedPlayer.state` keeps those wire fields at their defaults; the per-tick refreshers (`refresh_basic_attack_cooldowns`, `refresh_skill_cooldowns`, `refresh_utilities`) and every direct write of those fields are gone.
- New `server/src/hero_timers.rs`: `HeroTimers` (`player.timers`: last movement, per-slot casts, last basic strike, dash/haste readiness, haste expiry, respawn) replaces seven loose `ConnectedPlayer` fields; pure reads (`basic_attack_remaining`, `skill_cooldown_remaining`, `skill_recovery_remaining`, `dash_remaining`, `haste_remaining`, `haste_active`) are the gates for dash/haste requests, the cast recovery check and the sandbox telemetry; `normalize_hero_timers` holds the side effects the refreshers used to hide (clearing the basic-strike instant when dead or `no_cooldowns`, the utility cooldowns when `no_cooldowns`, the haste expiry when dead) and runs once per tick after respawns.
- No wire-visible change: snapshot bytes are identical for every recipient, pinned by `server/src/tests/player_view.rs` through join, purchase, skill upgrade, cast, basic attack, dash, haste, death, respawn and sandbox `apply_actor`.

### Server tick
- The server no longer runs a Bevy `App`: `runtime::run` is a fixed-step loop calling `ServerRuntime::prepare_tick` and the new `ServerRuntime::tick(now, dt)` (formerly `simulate_after_mana`, now also covering mana regeneration and the minion projectile pass). `ecs.rs`, `gameplay/`, the `Player`/`Transform3D`/`Health`/`Mana`/`TeamMarker` mirror components, `EcsPlayerEntities`, `EcsMinionEntities`, `DamageEvent` and the sync systems are deleted; `GameWorld` is the only copy of the state.
- One mana regeneration: `sim::regenerate_mana` (joined, living heroes, `dt > 0`, clamped to the pool) replaces the ECS system and the test-only copy in `session.rs`.
- One projectile path: `sim::projectiles::simulate_projectiles_filtered` flies every target kind through one `step_homing` helper and applies minion hits with `apply_minion_damage`; the tick runs the minion-targeted pass where the ECS systems used to run and the rest where `simulate_projectiles` ran before, so timing is unchanged. Minion impacts are now applied in projectile id order like every other kind, instead of hash order.
- No wire-visible change. Test loops that drive `ServerRuntime::tick` now also resolve minion-targeted projectiles (they used to skip the ECS pass); no test expectation changed.

### UI kit
- New `client/src/ui/` (roadmap step 9 pilot, `docs/ui-kit.md`): `UiKitPlugin`, a `UiPlatform` resource read where systems used to call `platform::ui_profile()`, one theme (`ui/theme.rs` merges `ui_theme` and the `frontend::widgets` palette, both kept as shims), one tap recognizer (`Pressable`, `TapTracker`, `recognize_presses`, `GestureEpoch`, `SyntheticPress`) replacing the pause menu's and career's copies, typed button actions (`UiAction<T>` → `Activated<T>` via `add_ui_action::<T>()`), `ButtonStyle` painting and `TestId` (mirrored into `Name`).
- The pause menu and the practice sandbox are rebuilt on the kit: `PauseAction`/`PracticeAction` enums and four handlers replace 19 marker components and 10 per-button systems; every QA-visible `Name` is unchanged. Career buttons use `Pressable` and bump the gesture epoch on modal changes. The audio QA harness presses kit buttons through `SyntheticPress`. Behaviour is unchanged except: career taps share the unified gate (landscape + focus) and get mouse emulation in mobile preview builds; the pause header `×` keeps its tile colour on hover instead of turning primary green after the first hover.

### Client network module
- `client/src/net.rs` (5600 lines) is split into `client/src/net/{mod,components,transport,session,commands,ingest,apply,interpolate,status_ui}.rs` plus a `cfg(test)` `test_fixtures.rs`; the 40 inline tests moved next to the code they cover. `mod.rs` keeps `NetworkingPlugin`, `ClientNetPipeline`, the wire re-exports and re-exports the public types, so `crate::net::X` paths used by the rest of the client are unchanged. Items shared between the submodules gained `pub(in crate::net)`; `offline.rs` and `public_transport.rs` import what they need explicitly instead of `use super::*`. No behavior change; the session-event redesign (roadmap step 8, second half) is still pending.

### Server runtime structure
- `server/src/main.rs` (6000 lines) is split into `runtime/{mod,dispatch,tick}.rs`, `snapshot.rs`, `formation.rs`, `entities.rs`, `ecs.rs`, `game_world.rs` and `sim/{mod,cast,projectiles,minions,neutrals,towers}.rs`; its 50 inline tests moved to `server/src/tests/`. `main.rs` keeps the module list and `fn main`.
- New `GameWorld` groups the entity maps, team buffs, forest pickups, game state, map layout/config, id allocators and the wave clock; `ServerRuntime.world` replaces 15 loose fields. Simulation (`simulate_projectiles/minions/tower_attacks/neutrals`, `spawn_minion_waves_if_due`, `handle_respawns`, regeneration), request handlers (`handle_cast_request`, `handle_basic_attack_request`), vision (`target_visible`, `filter_snapshot`, `sources`) and formation take `&mut GameWorld` with a `TickCtx { now, dt }` instead of 5-12 map parameters; `ensure_player_connected`, `ensure_player_for_join` and `reset_match_with_map` became `GameWorld::{ensure_connected, ensure_player_for_join, reset_round}`. The dispatcher and the tick no longer destructure `self`; the snapshot broadcast is `ServerRuntime::broadcast_snapshots`. No behavior change; the wire format and every test are unchanged.

### Crate hygiene
- New `career-store` crate holds the Postgres career store, its migrations and the queue policy; the game server and the account API link it directly, so the account API no longer depends on the whole game server (Bevy, the Ekza SDK). The server package is binary-only again.
- Remove the orphan `skills` crate (nothing depended on it and its numbers contradicted `shared`), the unused `PlayerAbilitySnapshot`, 64 redundant clippy allows already covered by the workspace policy, and two references to a documentation page that never shipped.

### Shared balance and facing
- Hero speed, debug speed multiplier, mana pool and regeneration, projectile speed, respawn delay, level HP/mana growth, XP thresholds and bot engage range now live once in `shared::hero_balance`; the server, client prediction, offline practice, minimap and harness import them. Offline practice used to regenerate mana at 12/s (server 8/s), fly projectiles at 30 (server 19) and default the first level threshold to 120 (server 90).
- `shared::math` defines the two model facing conventions (heroes look along -Z, minions and neutrals along +Z); every yaw in the server, client and offline simulation goes through it, and the Combat Test actor no longer runs backwards.

### Shared wire protocol

- Move the gameplay UDP/JSON packet types (`ClientPacket`, `ServerPacket`, `PlayerState`, `ProjectileState`, `StructureState`, `MinionState`, `NeutralState`, `GameState` and their enums) into `shared::wire`; server, client and harness use that one definition. Bytes on the wire are unchanged and pinned by golden tests taken from the previous server.
- Replace the server and client `Team`/`Lane` copies with `shared::map::{Team, Lane}` and delete the identity converters; the client keeps `team::Team` and `net::StructureKind` as Bevy components with `From` conversions at the network boundary.
- Drop the client-only `career` field from `Snapshot` (the server never sent it; career data keeps its own datagram).
- Harness: the protocol mirror is gone (it lacked `warden`, `passport_ticket` and the social/career envelopes); bots log the first undecodable packet instead of dropping it silently.
- Add `wire` golden and round-trip tests to `shared`, and the review rule that wire types are never copied.

### Quality gate
- Add GitHub Actions CI (format, clippy with warnings as errors, workspace tests, the headless harness, Python tooling tests), pin the toolchain in `rust-toolchain.toml`, and add `make check` / `fmt` / `lint` / `test` / `test-scripts`.
- Fix the clippy findings the pinned toolchain reports and let the asset-gate script test skip when its historical fixture is absent.

### Offline practice
- Offline practice heroes now face the way they run (their yaw pointed the model backwards), and the round keeps a live scoreboard so K/D/A counts kills and deaths.
- The pause menu's "Practice sandbox" page works offline too: god mode, target dummies, clearing or restoring the circling heroes, and a 1v1 opponent of your class that walks mid, strikes and casts its unlocked kit at the chosen level with the chosen gold spent on items. Dying offline respawns you at base after five seconds.

### Practice sandbox
- The pause menu gains a "Practice sandbox" page in local bot practice: god mode for yourself, a stationary target dummy in front of you (up to four, respawning on their spot), "Clear all bots", "Standard bots", and a 1v1 opponent on mid with a chosen level (skills ranked for that level) and gold (spent on items at base).
- Practice bots now buy their class's recommended items whenever they stand in their base shop, rank every unlocked skill, and cast their whole hostile-target kit instead of only Q.
- God mode and speed boost are accepted in practice matches (already unrated), not only in development mode.
- Round statistics register anyone who joins after the roster was drafted before the first hit, and the server logs a hero hit whose participant has no scoreboard row instead of dropping it silently.

### Practice bots, utility effects and targeting polish
- Practice bots now face the way they run and the unit they strike; the server used the +Z yaw convention while hero models face -Z, so every bot ran backwards.
- Dash shows a departure ring, staggered cyan afterimages along the travelled path and an arrival flash with sparks, for the local hero and for remote heroes and bots, which now teleport instead of sliding to the destination.
- Haste leaves an amber double speed trail behind the hero and pulses under it while the buff lasts, so the speed boost is readable even standing still.
- Settings gain a Camera > Distance row (55%–225%, 10% steps) that is remembered across restarts and stays in sync with wheel zoom; Reset graphics restores it.
- A hero in melee reach turns to face its target when it strikes instead of swinging with its back to the enemy; the stick and an explicit move order keep facing authority.
- On phones, dragging ATTACK onto a unit only locks it as the target; approaching and striking still require tapping or holding ATTACK.
- Refresh the staged Rust executable timestamp so incremental Xcode device builds re-sign the current executable.

## [0.23.0-rc.6] - 2026-09-24

- Add the fifth class, Warden (wire id `warden`): a melee jungler with Feral Swipe, Barkskin, Hunter's Mark and Primal Maul, 210 base HP and its own growth, claw projectile style and item order.
- Add the server-authoritative Warden passive Forest Tracker: +35% damage to jungle camps (+15% to bosses), +40% gold and +25% XP per ordinary camp kill.
- Give each class a primary draft role (Warrior Solo, Mage Mid, Ranger Carry, Cleric Support, Warden Jungle); picking a class in the draft proposes its role without overriding a deliberate choice.
- Practice bots fill teams as a five-role composition around human picks; the bot Warden clears camps on its own half before joining mid lane.
- Add a fifth Warden row to the skill icon atlas (original rows unchanged; provenance in `client/assets/ui/skills/PROVENANCE.md`).
- Clients older than this release decode `warden` as Warrior; ship client and server together.
- Keep the Xcode-reformatted project and scheme without a committed team ID (set it in the ignored `mobile/ios/Omoba.local.xcconfig`), and add `make iphone-box` for timestamped unsigned iPhone packages.

## [0.23.0-rc.5] - 2026-09-23

- Add Offline practice from Home: choose a bundled hero/avatar and test 3D movement, class attacks, all four skills and dash/haste without starting or reaching a server.
- Practice starts at level six with recovering targets and mana; it never awards online progress, match history or rating. Leaving restores the saved online endpoint.
- Keep a touch-sized close button and navigation footer visible in Game menu; scroll settings and main actions in short windows and prevent drag gestures from activating Controls guide.
- Validate actual menu layout and touch scrolling at phone/iPad viewport and DPI sizes, plus native offline rendering.

## [0.23.0-rc.4] - 2026-09-23

- Add server-authoritative shared team vision and ten symmetric, walkable brush patches in the 3D battlefield.
- Conceal enemy heroes in brush until an allied observer enters the same patch or the enemy performs an accepted hostile targeted action; the latter reveals them for two seconds within ordinary team sight.
- Filter hidden actors, projectiles, combat events and pickup receipts per recipient, reject fresh hidden-target attacks, and apply visibility to bot, minion and tower targeting.
- Preserve visible killing-hit effects for dead minions, neutrals and structures while still filtering hidden impacts.
- Add soft live battlefield/minimap fog, swaying gameplay grass and a local concealed/revealed indicator, with native desktop/mobile preview verification.
- Document sight distances, already-launched homing behavior and bounded rendering in `docs/team-vision.md`.

## [0.23.0-rc.3] - 2026-09-23

- Add readable magic orbs, orbiting sparks, bounded projectile particle trails and larger confirmed-hit bursts; replace the Warrior's segmented yellow projectile with a steel blade.
- Add six shared healing butterfly flocks: server-authoritative 5% maximum-HP collection, single contested winner, 30-second respawn and replicated availability.
- Add a noninteractive soft oval battlefield vignette, with glowing animated butterfly presentation in both 3D and Sprite2d.
- Add native pickup lifecycle captures and document rendering budgets and gameplay rules in `docs/forest-combat-vfx.md`.

## [0.23.0-rc.2] - 2026-09-23

- Rebalance starting health and Q cadence across all four classes, add bounded level-based movement, basic damage/rate and skill growth, and prevent same-tick cross-slot skill volleys.
- Reconcile authoritative skill cooldowns on the client, buffer the next skill through recovery, and match player/bot movement to the shared progression curve.
- Preserve early tower safety with a built-in hero-target damage multiplier while retaining minion siege cadence and custom-map defaults.
- Add repeatable before/after combat matrices, finite-mana/sustain samples, objective safety measurements and research-backed tuning notes in `docs/balance-tuning.md`.

## [0.23.0-rc.1] - 2026-09-23

- Add an opt-in local Combat Test launcher and unified developer panel with direct hero selection, actor progression/stat/equipment controls and reset/teleport.
- Add authoritative training dummy measurements, configurable enemy AI, direct two-client duels, reusable test presets, real minion controls and simulation pause/speed/frame stepping.
- Add actual animation graph inspection and combat geometry/state overlays while keeping network clocks live. Sandbox commands are isolated from practice, release and rated matches.
- See `docs/combat-test.md` for launch commands, controls, damage semantics and developer extension instructions.

## [0.22.0-rc.5] - 2026-09-23

- Keep avatar collection controls stable during account/catalogue updates and expose wallet approval status and retry actions.
- Open Ekza account and wallet approval pages through the native iOS browser bridge.
- Add explicit Debug-only local Studio configuration and a LAN rehearsal launcher using the existing isolated test database.
- Pin the Ekza SDK fix for opt-in private-host HTTP development; release SDK builds retain HTTPS requirements.

## [0.22.0-rc.4] - 2026-09-23

- Add server-authoritative own-base healing at 12% maximum HP per second inside the shop zone.
- Repair mobile settings/results drag scrolling, preserve nonshrinking result cards, and keep settings Back outside the scroll body.
- Make mobile career actions activate on short release, cancel them on a drag, and verify live scoreboard delivery through UDP and client ingest.

## [0.22.0-rc.3] - 2026-09-23

- Align practice bot routes with authoritative base footprints so every lane advances after spawn and respawn.
- Align local structure movement with server sweeps and retain route clearance while sliding around buildings to prevent prediction drift.

## [0.22.0-rc.2] - 2026-09-22

- Add a versioned Xcode iOS application project and shared Archive scheme for the existing Rust game, including bundled assets, icons, privacy manifest and matching debug symbols.
- Keep signing and TestFlight distribution in Xcode; provide ignored local team/build/server settings without storing personal credentials.

## [0.22.0-rc.1] - 2026-09-22

### Public multiplayer MVP
- Add an authenticated lobby with quick bot fallback, humans-only waiting and solo bot matches, backed by a bounded pool of isolated arena processes.
- Freeze each allocated roster, wait for team draft/loading and durable start, preserve returning participants, and reject fresh mid-match joins.
- Save approved bot-match history and progression (50/25 win/loss XP) without competitive rating; keep eligible full-human rating authoritative and settlement idempotent.
- Add return-path UDP admission, signed replay-resistant gameplay commands, bounded traffic work and private worker manifests/outboxes.
- Preserve lobby preferences during worker handoff/reconnect, allow leaving draft during outages, refresh saved results on the result screen, and package public service launch instructions.
- Add real PostgreSQL, public-protocol lifecycle and 100-client capacity probes. Public hosting and platform distribution remain operator release gates.

### Persistent Ekza account connection
- Restore a connected Ekza library after restart with the SDK's private, atomic,
  backend/project-scoped credential file and fresh Registry validation.
- Background refresh retains sessions through outages and clears revoked sessions.
  Hero selection and Collection expose local sign out and retain catalogue/scroll updates.
- Pin Ekza Bevy SDK 0.7.0 at `42c39e4`; preserve dynamic catalogue entitlement changes.

## [0.21.0-rc.5] - 2026-09-22

### Shared run animation and VRM humanoid foundation
- All 15 shipped 3D heroes use a real shared sprint motion during normal local or remote movement. Walking remains a separate motion reserved for future debuffs; existing 2D Run sequences remain unchanged.
- VRM0/VRM1 humanoid metadata drives runtime retargeting from one engine-owned motion library. Per-instance skin-index binding supports validated clipless models without baking animation into each skin or changing approved model bytes.
- Added a bounded offline VRM compatibility validator and explicit unsupported-rig diagnostics. Existing Studio profile, integrity and ownership admission checks remain intact; external clipless profile rollout is documented separately.
- Added all-roster motion audits, malformed-rig/instance lifecycle regressions and a labeled native capture harness.

## [0.21.0-rc.4] - 2026-09-22

### Coordinated team draft and avatar presentation
- Mobile attack now sits at the exact center of a shared circle: four skills, minion targeting and tower targeting use one radius, with separate dash/haste controls. Desktop keeps its centered bottom skill bar. Compact phones retain safe touch areas and a smaller upper-left map.
- Find match assigns the team and starting side automatically. A shared draft shows teammates, avatars, classes, intended roles and lock status, with composition warnings. Teammates see accepted changes before locking in.
- A common countdown leads to a shared loading roster. Gameplay waits for required clients' actual map/avatar readiness and the existing durable match-start acknowledgment. Dropout, reconnect and loading timeout preserve an explicit retry path.
- Collection previews open facing the viewer, stationary, and rotate with the drag. Validated SDK downloads replace preview and match fallback models when ready.
- Default avatars precede a persistent Ekza Studio/library section with asynchronous refresh, thumbnails and truthful loading, empty, cached and unavailable states. Temporary catalogue failures retain the cached roster; existing authorization and model validation remain in place.
- New protocol fields are opt-in for legacy clients and harnesses. Physical-device testing and the previously observed renderer-teardown issue remain release follow-ups.

## [0.21.0-rc.3] - 2026-09-22

### Compact mobile MOBA controls and live match information
- Both profiles place the minimap at upper left with money and two recommended quick purchases underneath. Money opens the shop; purchases retain server confirmation and base/inventory rules. Equipment is inspectable in the shop.
- Mobile keeps movement at lower left and groups attack, minion/structure targeting, four skill circles and utilities at lower right. Skill rank rings and a single full-size upgrade mode replace detached upgrade buttons. The center and lower center stay open; desktop keeps its center-bottom skill cards.
- A compact top strip displays team kills and personal K/D/A beside chat, reactions and menu icons. The score opens both teams' live scoreboard with identity, K/D/A, level and earned gold. Income excludes the starting wallet grant and never decreases when shopping.
- Selected targets have a compact top-center health bar with exact HP, supporting heroes, minions, structures and neutrals. Local health/mana/level remain in the left edge module; detailed objective guidance is available in the scoreboard and controls guide.
- Mobile dash travels up to 5 units with a 20-second cooldown; haste grants 40% movement speed for 3 seconds with a 25-second cooldown. Both are server-authoritative, bound to the current round, and validated against cooldown/life state. Dash respects obstacles and explicitly reconciles even when blocked short of its full distance.
- Native QA covers the revised resting layout, category controls, rank mode, target health, live purchase receipts and scoreboard states. Phone captures are development previews; physical-device verification remains a release gate.

## [0.21.0-rc.2] - 2026-09-21

### Art-directed interface and clear combat sightlines
- A compact desktop tactical dock groups the minimap, hero resources, abilities, and
  equipment along the lower edge. Match and target information sits beside that dock;
  the upper-middle battlefield stays visible when opponents approach from the north.
- Landscape phone HUD groups status beside the minimap and keeps the middle approach
  clear while retaining the movement stick, attack fan, upgrades, chat, and shop.
- Verdant menus share a restrained palette, consistent borders, typography, spacing,
  and clear primary actions. Home gives the selected hero a composed showcase and
  groups player identity and matchmaking in a single framed layout.
- Phone shell controls retain full touch targets and readable type instead of shrinking
  with the desktop composition. Modals use their actual phone layout scale.
- Help is shorter and easier to scan. Game-menu controls and settings rows align;
  career navigation highlights the current tab and shares menu hover feedback.
  Settings remain usable while the menu is offline, and phone utility controls
  yield to the shop so its Close action remains exposed. Explicit Help requests
  also work before joining; closing the guide restores the fitted phone home.
- Native screenshot checks now measure the protected north sightline, HUD text fit,
  and panel overlap, and include essential frontend actions, game-menu, server form, and scrolled
  settings captures. Longer class-specific ability labels have their own reserved space.


### Phone attack button finds and chases a target
- With nothing locked, the attack button now looks beyond its own reach (at least 12
  units, attack range + 6 for ranged heroes) instead of only inside the attack range, so
  a Warrior finds the enemy standing a few steps away.
- It always takes an enemy hero when one is in reach, then the nearest minion or jungle
  camp, then a structure. Previously heroes only had a distance bonus, so a minion at
  your feet could win over a hero nearby.
- On a phone the hero now walks up to an out-of-range target and attacks when it
  arrives, as on desktop. It used to stop with "Target out of attack range". Moving the
  stick still takes over at once and drops the walk.

### New app icon
- The iOS app icon is the new Omoba logo. The source art ships with pre-rounded corners
  on black; the icon is a full-bleed 1024x1024 square with the panel's own edge colours
  extended into the corners, so the iOS mask never shows black edges.

## [0.21.0-rc.1] - 2026-09-21

### Front end: home screen, avatar collection and a hero pick before the match
- The client now opens on a home screen instead of dropping the player into the live
  map with a picker floating over it. Screens are an explicit state machine
  (`Home -> HeroSelect -> Searching -> Loading -> InMatch -> PostMatch`), and every
  menu screen blocks gameplay input through the existing input context.
- PLAY opens hero select. The join packet - which is also the matchmaking queue entry -
  is only sent when the player locks in a class, an avatar and a side, so the map now
  appears after the hero is chosen instead of before.
- Matchmaking has its own screen: the server's queue view, the formation counters, the
  chosen hero and a cancel that returns to the home screen. A match found leads to a
  loading screen and only then into the world.
- Avatar collection with a live 3D preview: every shipped, owned and community avatar
  can be inspected on its own render layer, turned by dragging, and played through any
  animation clip the model actually declares. The preview never touches the match
  world. An avatar can be put on the profile card or selected for the next match.
- Profile card: nickname, level, rating and W/L from the career profile, plus a chosen
  main class, showcase avatar, accent colour and a title unlocked by wins. The card is
  stored locally in `profile_card.json` next to the client preferences.
- Match history and friends open from the home screen through the existing career
  modals; the result screen after a match offers "Play again" and "Back to menu", the
  latter leaving the session cleanly instead of holding the seat for a reconnect.
- `OMOBA_FRONTEND_QA_OUTPUT` captures the shell screen by screen and fails the run if
  a screen leaves a 1280x720 viewport; adding `OMOBA_FRONTEND_QA_FLOW=1` instead presses
  the real buttons against a live server and records the screen sequence it produced.
  Headless evidence runs (`OMOBA_AUTOJOIN`) and the screenshot harnesses bypass the
  shell and still reach a match directly.
- Beta polish pass on the shell: the home screen shows the card's hero in 3D next to a
  right-hand action rail and the build version; hero select gains a live panel with the
  chosen avatar in 3D, the class line and that class's Q/W/E/R kit, and its wallet and
  account controls collapse into one strip under the grids; the connection panel and the
  in-match career bar keep out of the menus, which print their own status line. Layouts
  are checked at 1280x720 and 1024x640 and hold at both.
- Front-end failure paths, found in review and fixed:
  - New `Leave` client packet. The server releases the seat or the queue entry at once
    and keeps nothing for a session reclaim, while the endpoint stays connected. "Back to
    menu" and the search screen's Cancel both use it, so leaving works the same on a
    practice, dev or ranked server, and the same client can lock in a different hero
    straight away. Previously leaving only swapped the local transport: the next join was
    refused as `SessionActive` or handed back the old seat with the old hero.
  - A rejected or exhausted join now returns to a working picker that says why. The dead
    join is dropped, so the lock-in works again, and the reason is shown in the picker
    header until the next attempt.
  - A transport teardown in the middle of a match no longer throws the player onto the
    home screen: the shell tells a reconnect from a leave by the committed join, not by a
    flag the teardown clears.
  - A teardown with nothing committed no longer pulls the player out of the home, card or
    collection screen into hero select. Instead the menus retry the connection themselves
    every five seconds.
  - The lock-in is ordered before the network send, so the search screen never opens on a
    join that is not committed yet.
  - The 3D preview tags its model onto the preview layer until the scene reports ready,
    however slow the load, lives far below the arena, and is released when no screen
    shows it, so a preview avatar can never stand in a match. A model without animation
    clips now says so instead of loading forever.
  - A showcase avatar from the store or the community list survives a restart: the card
    no longer drops a slug the catalogue simply has not delivered yet.
  - The collection grid scrolls (wheel, Page Up/Down); avatars below the fold were
    unreachable.
  - Smaller: the accent swatch follows the choice, every `*_QA_OUTPUT` world harness
    bypasses the shell (decided once, not per frame), and the home footer no longer
    advertises an F1 overlay that only exists in a match.
- Phone and tablet: the menus scale to the window height (an iPhone in landscape is about
  400 logical pixels tall; the screens are laid out for 640) and return to full size for
  the match, whose HUD and touch controls are laid out for the real screen. The phone
  picker keeps its own tuned layout; its Back button sits under the class column, and the
  desktop-only parts (3D side panel, wallet strip) stay hidden there. The phone bar
  (?, MENU, SERVER) now shows on the home screen and the picker instead of hiding under
  them, so a phone can reach settings and the server address from the menus. Checked
  with the touch UI at 874x402.
- Fix eight pre-existing clippy findings so `cargo clippy --workspace --all-targets -D
  warnings` passes again under clippy 1.93 (`account-api`, `server/passport_admission`,
  `client/career_devices`, `client/map_visuals/river`). Behaviour is unchanged.

### Ekza account: your own library in the picker, no wallet
- "Connect Ekza account" in the avatar picker: the game shows a short code and opens
  Ekza Studio, the player signs in (email, later Google) and confirms, and the picker
  gains a "My Ekza library" group with the free avatars that account saved or created
  and that are approved for Omoba. The library is re-read every 15 seconds while
  connected, so an avatar saved in the browser appears without restarting the game.
- The connection grants nothing. The server still admits a free avatar from its own
  registry read, so a connected account and a guest can wear exactly the same avatars;
  the account only decides what the picker lists first.
- Update `ekza-bevy-sdk` to 0.6.0 (`account` module). Wallet pairing is unchanged.

### Ekza community avatars: free, no wallet
- Avatars a creator published through Ekza Studio, prepared for Omoba and approved by
  an Omoba project owner now reach the game with no wallet and no ticket. The picker
  shows them as "Ekza community avatars"; the model installs on first use through the
  same verified SDK store as a purchased avatar.
- The server decides from its own read of the registry's unified catalogue
  (`/v2/avatars`, `access: "free"`), off the game tick. A client can never declare an
  avatar free: an owned template, an unknown slug or a forged entry is still refused.
  A known avatar is re-checked after five minutes, so a withdrawn approval stops
  working; an unknown slug may trigger a new read at most every ten seconds; a registry
  outage keeps what was already approved.
- Update `ekza-bevy-sdk` to 0.5.0: unified catalogue, `ekza:avatar:<uuid>` identities,
  `StoreAvatar::free`. Purchased avatars and their tickets are unchanged.

### Ekza avatars: the game owns its rendition builder
- Add `scripts/ekza_build_rendition.py`, the builder behind the Ekza rendition profile
  `desktop / humanoid-glb-v1`: a VRM goes in, a GLB with the five retargeted clips
  comes out, named by its SHA-256. The Ekza registry runs it as an external command,
  so Omoba's requirements and the code that satisfies them stay in this repository.
  One JSON document on stdout; exit 0 on success, 2 with typed issues when the avatar
  cannot become a rendition. No network, standard library only, idempotent.

### Developer workflow
- `scripts/ekza_demo.py serve` also starts Avatar Studio from `../ekza-registry/web`
  when it is built, points the storefront's old `/studio` links at it, and enables
  the registry's Studio API when Supabase settings are present in the environment.

### Repository hygiene
- Make this checkout the single place every platform is built from. The separate
  local copies used for the iPhone, mobile beta and passport work were retired;
  their task evidence and the first physical iPhone build log were moved here.
- Stop versioning `.agent/` task evidence (248 log and report files that predated
  the ignore rule). The files stay on disk; only the index entries are removed.
- Extend `.gitignore` with signing material, Xcode/Gradle/IDE state and packaged
  artifacts so platform tooling cannot leak them outside `/target` and `/builds`.

### Ekza avatar loop, demo ready
- The demo runner uses the registry from its own `ekza-registry` repository
  (falls back to `ekza-mirror/backend`).
- "Connect Ekza wallet" button in the avatar picker: pairing runs through the
  SDK `PairingFlow` without blocking the game, the approval page opens in the
  browser, the code and link stay on screen, and the picker rebuilds with the
  purchased avatars once the wallet is approved. The `OMOBA_PASSPORT_CONNECT=1`
  terminal flow still works.
- `scripts/ekza_publish.py`: operator tool that turns an on-chain avatar
  template into a registry catalogue entry: reads the minter program, verifies
  the source VRM, bakes the five Omoba clips into a `desktop/humanoid-glb-v1`
  rendition, writes content-addressed assets and an explicit approval record.
  It never signs, spends or deploys.
- `scripts/ekza_demo.py`: local demo of the whole loop on devnet
  (`publish`, `serve` = registry + storefront/passport + game server, `client`).

### Ekza avatars through the SDK
- Purchased Ekza avatars now reach a running game through `ekza-bevy-sdk` 0.4.0.
  The client reads the public registry catalogue in the background, lists the
  store avatars the paired wallet owns, installs a model on first use into the
  private settings directory (`ekza://` asset source) and only after the SDK
  size/SHA-256/GLB checks and Omoba's humanoid-clip check pass.
- The avatar picker has two groups: "Default avatars" (the 15 shipped CC0
  skins, free for everyone, unchanged) and "Your Ekza avatars" (not in the box:
  bought on Ekza and delivered through the SDK), with an explanatory hint when
  the group is empty.
- Another player's store avatar is downloaded and verified on demand; the
  legacy model stands in until it is installed, instead of rendering nothing.
- The server admits an `ekza-<sha256>` slug from the consumed passport ticket
  alone: the slug is the hash of the granted identity and rendition, so no
  pre-synced manifest or asset copy is required. Forged, mismatched, replayed
  and ticketless joins stay denied.
- `omoba-passport` no longer carries its own passport HTTP transport; it wraps
  the SDK client and keeps the Omoba-specific checks and the staged importer.
  The passport origin defaults to the public Ekza storefront
  (`OMOBA_PASSPORT_URL` / `EKZA_PASSPORT_URL` override it); the registry origin
  is overridable with `OMOBA_REGISTRY_URL`.

### Build reproducibility
- Repin the SDK to its content-identical rewritten Passport revision after Git
  attribution cleanup, preserving the locked dependency graph and platform features.

### Visual effects
- Add animated forest butterflies and pooled confirmed-hit particles: melee slash
  arcs and sparks, expanding magic rings and motes, and ranged impact flashes.
  Reuse skin impact colors and fixed budgets in both 3D and sprite rendering.
- Upgrade live Supporter auras with three inclined electron-like orbits, bright
  cores, soft camera-facing glow sprites, tapered light trails and rising glints. Keep a fixed
  35-element budget per hero, shared materials, and hidden/dead actor suppression
  in both 3D and sprite rendering. No combat or entitlement changes.

### Documentation
- Reframe the README and mission around a collaborative open world of avatars;
  add verified Ekza Space/SDK links, a developer integration path and concrete
  entry points for artists, modelers, animators, players and contributors.
- Refresh native practice, phone/PC connection and iPhone/TestFlight instructions;
  distinguish source-beta features from public distribution and provider readiness.
- Normalize mission and licensing-guide Markdown paragraphs/list spacing; preserve
  license terms and remove an accidental editing suffix from the mission.

### Developer workflow
- Make bare `make` show `make help`; derive the command list from target comments
  without starting game processes or checking the iPhone toolchain.
- Prepare Xcode archives from existing signed physical iPhone apps for later
  TestFlight distribution; include an original beta icon, required-reason API
  manifest, explicit build numbers and an Apple account/signing handoff guide.
- Add an enrolled-iPhone install/launch helper and a home practice-server launcher;
  prepared kits keep signed app/IPA and the native Mac server outside compiler caches.
- Consolidate physical iPhone build/signing tools and tests in the main repository;
  add `make iphone-check` / `make iphone` and separate retained `builds/` packages
  from disposable Cargo caches. Refresh the reviewed prop asset inventory.
- Add `make play` / `make play-bots` to build locked current sources and launch
  supervised local 3D practice with nine bots, with owned-process cleanup.

## [0.20.0-rc.5] - 2026-09-16

### Added
- Shared native-account enrollment with explicit portal approval, one-time recovery
  codes, device revocation and preserved local identity backups.
- Server-authorized Solar, Lunar and Verdant Supporter auras, isolated native
  preview, account status and cosmetic selection without gameplay advantages.
- PostgreSQL provider events and expiring payment periods with replay, ownership,
  cancellation, refund and reconciliation handling.
- Account-bound Solana Pay quotes, finalized USDC transfer validation and recent
  orders that remain recoverable after a browser reload.
- Native StoreKit purchase/restore bridge compiled by the regular iOS Cargo build;
  unfinished purchases await committed server verification.

### Changed
- Career and portal migrations advance to version 3. Runtime roles gain narrowly
  scoped device/cosmetic permissions; revoked game keys cannot be reused.
- Payment providers remain unavailable without explicit verified configuration.
  Live Apple/Solana purchases, App Store products and deployment are operator
  rollout steps, separate from local synthetic payment verification.

## [0.20.0-rc.4] - 2026-09-16

### Fixed
- Reduce practice-bot stop/turn jitter with stable targets, immediate route
  continuation and bounded collision-aware hero separation. Smooth remote
  players with a short snapshot buffer, including reconnect/teleport resets.
- Anchor BOT names above normalized models using current rendered hero/camera
  poses, independent of animation bounds and model yaw.
- Replace overlapping Verdant river planes with a continuous joined surface
  below roads; close bank seams and clip water cleanly at map corners.
- Keep the phone chat input, Send and Close in the top safe-area row; preserve
  drafts when hiding the keyboard and accept the native iOS Return key.

### Added
- Original class-specific artwork for all sixteen abilities on mobile and desktop,
  with readable availability/cooldown overlays and asset provenance.
- Mobile stationary skill inspection on a 450 ms hold. Inspection never casts
  on release; taps and deliberate directional drags retain their combat behavior.

### Changed
- Mobile basic targeting follows a forward aim ray independently of thumb reach.
  The visible handle stays short; actual attack range and server validation remain
  unchanged. Release commits only the same eligible target shown in the preview.
- iPhone builds retain debug symbols; TestFlight archives require a matching dSYM
  and validate its UUID against the packaged game executable before archiving.

## [0.20.0-rc.3] - 2026-09-15

### Fixed
- Update target selection visuals after interpolation and grounding using current
  target/camera poses before UI layout, eliminating mixed-frame screen projection.
- Replace the rotating, bobbing bounding-box marker with a stable terrain-anchored
  ring in 3D and 2D; animation bounds and model rotation no longer move it.
- Hide both indicators immediately for invalid, dead or despawned targets.

## [0.20.0-rc.2] - 2026-09-15

### Fixed
- Keep native friend/profile input widgets alive while typing, preserving scroll,
  focus and IME state on desktop and mobile layouts.

### Added
- Editable public `nickname#1234` addresses in the game and player portal, random
  initial names and tags, exact signed friend lookup and collision feedback.
- Atomic career v2 migration preserving internal account IDs, friendships, ratings
  and historical match receipts; Unicode case-insensitive uniqueness requires ICU.

## [0.20.0-rc.1] - 2026-09-15

### Added
- Rust Account API and separate portal schema for game-confirmed browser sessions,
  private match reports/history, statistics projection, friends and preferences.
- Native desktop/mobile profile action to confirm a website code with the existing
  game identity; HTTPS worker is bounded and approval remains explicit.
- Atomic browser operation receipts and friendship version preconditions, preserving
  recreated relationships when an old removal request is retried.
- OpenAPI contract, PostgreSQL role grants, local deployment/restore guidance and
  real database, browser and load-test support for the standalone Next.js portal.

### Changed
- Enable Bevy std for standalone server builds, using OS sleep instead of the
  no-std spin fallback that consumed a full core between ticks.
- Game database migrations run explicitly with `migrate-career` or Account API
  `migrate`; game and API runtime startup only verify the existing schema version.
- Authoritative career/matchmaking persistence is shared through the server library.

## [0.19.0-rc.8] - 2026-09-14

### Added
- Bundled CC0 instrumental music loop, distinct combat-style impacts, local
  hero/match notifications and interface sounds; exact attribution and asset
  provenance accompany the compact Ogg Vorbis pack.
- Local audio presentation driven by accepted server combat and match state,
  with round/reconnect baselines, distance attenuation, bounded voices and rate
  limits. Missing sounds are dropped without delaying gameplay or replaying later.
- Smooth music gain changes, focus/mute handling and separate persistent master,
  music, effects and interface settings on desktop and mobile. Preferences migrate
  without changing older graphics or player selections.
- Versioned cue manifest using safe packaged paths, an original sound-synthesis
  builder and native audio/settings diagnostics.

### Scope
- Audio uses the existing Bevy/Vorbis stack; no new production dependency or
  network protocol is introduced. Native phone-sized previews do not establish
  physical Android/iOS output or browser autoplay acceptance.

## [0.19.0-rc.7] - 2026-09-14

### Added
- Explicit native bot practice: immediate solo start, labelled bot heroes, late
  human replacement, safe reconnect and bounded round rollover. Bots follow map
  navigation and use authoritative attacks, skills, cooldowns and damage.
- `make practice` and `make practice-server`; packaged practice uses native
  server bots. Existing `make play` retains its legacy local-release workflow.
- Opt-in match/team chat and short-lived picture reactions through a separately
  framed social stream. Server-owned identity, audience filtering, deduplication,
  signed profile requests and shared rate limits protect the message boundary.
- Desktop/mobile chat, local mute controls and a reaction wheel opened by holding
  the local hero, a visible button or T. The UI cancels gameplay orders and blocks
  closing-frame click-through. Four original starter reaction pictures are bundled.
- Versioned reaction catalog and local presentation manifest, with a fail-closed
  entitlement boundary for future approved cosmetic/NFT packs.

### Compatibility and scope
- Human result JSON remains compatible with rc.6 immutable receipts. Rated storage
  rejects bots; an existing participant cannot change its human/bot identity.
- Practice results are explicitly local and unranked, including with PostgreSQL
  configured. No permanent career XP/MMR/history credit is claimed for bot practice.
- Runtime reaction access currently includes the free starter pack only. Generic
  NFT ownership verification, minting/marketplace, party queue and voice remain
  future work. Physical-device and global-load validation remain separate checks.

## [0.19.0-rc.6] - 2026-09-14

### Added
- Server-owned match totals and persistent PostgreSQL careers: historical nicknames,
  heroes/skins, outcome, K/D/A, damage by target category, last hits, levels,
  progression and outcome-based rating. Atomic immutable settlement prevents double credit.
- Device-key profile authentication and signed account operations, with explicit
  guest/unranked compatibility when career storage is not configured.
- Separate desktop/mobile result, history, profile and friends panels. Persistent
  friend requests, accept/reject/cancel/remove, friend profiles and presence.
- Licensed bundled CJK font fallback for Chinese/Japanese/Korean names, with
  existing Latin/Cyrillic typography preserved.
- Authenticated release queues that use saved rating and newcomer experience;
  a durable account allocation gates match start and prevents simultaneous seats.
- Bounded background PostgreSQL work, durable local result outbox, owner leases,
  expired-owner recovery, and explicit play-again after viewing results.

### Fixed
- Preserve actual accepted round totals through disconnect and cosmetic event expiry.
- Freeze the first terminal winner before further same-tick projectile/minion impacts.

### Release scope
- PostgreSQL configuration and deployment remain operator tasks. This beta has one
  arena/queue per process; global routing, party invitations, chat, account recovery
  UI and replays are not implemented. Device keys currently identify installations.

## [0.19.0-rc.5] - 2026-09-12

### Added
- Validated map-object profiles with stable IDs, configurable lane tower count,
  placement, HP and attack parameters, loaded once at server startup.
- Ordered lane siege tiers, configured rematch reconstruction and replicated
  map/structure presentation identity.
- Reusable prop archetypes, per-instance visual overrides and a shared palette
  for live tower/base models and 2D sprites, with asset/collision fallbacks.
- Contributor map-tuning documentation and native/UDP verification artifacts.

### Changed
- Share Verdant layout coordinates between client and server and reject a
  mismatched map geometry instead of discarding static collision.
- Preserve the existing eight-structure layout and gameplay numbers by default.
- Clip player movement against live structures and measure minion siege reach
  on the ground plane so valid lateral tower adjustments remain attackable.

## [0.19.0-rc.4] - 2026-09-12

### Added
- Class-specific arrow, arcane, holy and crescent projectiles, with a versioned
  local cosmetic registry for class/action and avatar/sprite overrides, packaged
  models/sprite animations, trails, impacts and avatar clip aliases.
- Floating damage numbers and impact bursts sourced from bounded, deduplicated
  server damage receipts with actual HP removed and typed actor identities.
- Two melee fighters and one ranged caster per existing three-minion wave.
  Casters launch traveling projectiles; both roles have distinct silhouettes
  and sequence-driven attack poses. Minions are visually 50% taller.

### Fixed
- Mark the unfinished Orchard 2D animation pack as art pending, disable new
  selection, and use an explicit render fallback for legacy identities. Retain
  its stable ID/portrait without requesting absent files or claiming finished art.

### Compatibility
- Gameplay stays authoritative. Cosmetic configuration cannot change damage,
  reach or projectile travel. Additive protocol-2 fields keep legacy defaults;
  rebuild both peers to see the full presentation and mixed-minion behavior.

## [0.19.0-rc.3] - 2026-09-12

### Added
- Standard reciprocal open-source licenses: AGPL-3.0-only server and MPL-2.0
  client/shared source, with separate content and third-party scope.
- Open Moba mission, contributor rights, brand and exact-source distribution
  guidance. Packagers include the project license texts and notices.

## [0.19.0-rc.2] - 2026-09-11

### Added
- Six point-symmetric ordinary jungle camps, three types on each side, using
  shared reachable positions. Anyone can farm them for last-hit gold and XP;
  ordinary monsters return with full HP 40 seconds after death. The living
  last hitter also recovers 20% maximum HP, capped at their maximum.
- Distinct original procedural jungle creatures with grounded models and
  persistent living/depleted minimap camp markers on desktop and phone.

### Fixed
- Reset stranded jungle monsters when their target dies, disconnects or leaves
  the leash. Ordinary chase respects static forest obstacles.

## [0.19.0-rc.1] - 2026-09-11

### Added
- Pair the native client to a browser wallet through the Ekza passport device
  flow. Keep the free roster and show only owned, explicitly approved Omoba
  renditions among protected choices. Tokens remain in process memory.
- Stage purchased GLBs through a bounded SHA-256 importer and versioned public
  roster; client and server restart against the same manifest. Preserve
  canonical template identity separately from the buyer's NFT mint.
- Consume a project/session-bound one-use ticket before authoritative paid
  admission, asynchronously and with bounded concurrency. Reject forged slugs,
  missing or rejected proofs, mismatched renditions and paid-session downgrade
  bypasses. Replicate the exact protected slug through the normal game path.

### Verification
- Native build, SDK/parser/importer tests and real UDP admission with a local
  passport fixture. Live devnet and renderer results are recorded separately in
  [the integration note](docs/progress/2026-09-11-avatar-passport-roundtrip.md).

## [0.18.0-rc.10] - 2026-09-11

### Fixed
- Remove the dead-end corner detour from side-lane minion routes. Dragon/bottom
  waves now leave the green base directly toward their lane; the mirrored top
  route is corrected for blue, including the opposite far-base approaches.
  Preserve road artwork, tower locations, spawn formation and wave timing.

## [0.18.0-rc.9] - 2026-09-11

### Added
- Separate no-mana basic attacks with class/equipment stats, independent server
  cooldowns, hostile/range/protection checks and round-bound replay protection.
- Phone ATTACK button surrounded by Q/W/E/R, stationary hold repeat and growing
  drag reticle with explicit candidate preview, target lock and cancel control.

### Changed
- Desktop left click selects; right click attacks hostiles or moves to ground.
  Movement cancels attack orders; S/Backspace stop movement and attacks and clear target.
- Phone skills use an explicit locked target without silently choosing another
  when the selected foe is out of range. Phone attacks do not chase.
- Wire protocol is now 2; old clients/servers fail compatibility checks clearly.
  Existing Q/W/E/R values and Q attack-speed item behavior are preserved.


## [0.18.0-rc.8] - 2026-09-11

### Changed
- Move the desktop minimap to the upper-left corner and reserve objective-panel
  space beside it. Keep the desktop inventory inside narrower windows and retain
  the separate phone HUD and computed-coordinate minimap navigation.
- Increase the normalized hero height from 1.45 to 2.1 world units and move the
  default 3D follow camera 15% closer at the same angle. Creature sizes, combat
  ranges, navigation clearance, 2D projection and zoom controls are unchanged.
- Halve decorative reed height and reduce grass-fan height by 35% in the
  deterministic runtime art derivative. Preserve ground contact, XZ placement,
  trees, rocks, materials and all 236 solid collision polygons.
- Migrate the previous 1.45 default once through preference schema 4 while
  preserving custom scales and the older default migration rules.

### Verification
- Add actual-vertex plant-height/grounding checks, narrow desktop inventory and
  saved-preference regressions, and native upper-left minimap placement evidence.
  See the dated [readability record](docs/progress/2026-09-11-hero-readability.md).

## [0.18.0-rc.7] - 2026-09-11

### Added
- Add native phone controls: an independent left joystick, right attack/ability
  cluster, drag targeting/cancellation, upgrades and focus/modal/rotation cleanup.
- Add a landscape phone HUD, compact minimap, reflowed entry/shop/help/results,
  touch-accessible menu and in-game server address entry for hosted playtests.
- Prepare Android NativeActivity packaging and an iOS Simulator bundle scaffold,
  shared native entry, packaged asset handling and private mobile preferences.
- Extend the existing actual-renderer capture command with phone dimensions and
  an explicit touch-control mode; retain desktop input and the shared UDP protocol.

### Changed
- Select desktop/mobile UI once from the compiled target OS. Android/iOS use
  mobile UI; Windows/macOS/Linux use desktop UI. Restrict mobile preview on a
  desktop to development builds and exclude phone forms/IME handlers there.
- Refine the phone HUD against the supplied Wild Rift reference: a tighter
  right-thumb skill fan, HP/mana/progression at upper right, minimap at upper
  left and shop below it. Reserve separate space for the objective and menu.
- Include objective-panel overlap checks and an explicitly labelled opt-in
  skill-upgrade layout fixture in native HUD capture verification.

### Release status
- Mobile implementation candidate, with Android/iOS toolchain, installable-build,
  real-phone and public-server gates still open. No phone download is published.
  See `mobile/README.md` and the dated mobile beta progress record for evidence.

## [0.18.0-rc.6] - 2026-09-08

### Changed
- Move the local hero's remaining route and destination to the minimap; remove
  movement-path gizmos from the world. Show the shared forest collision mask
  beneath tactical markers and the camera footprint.
- Derive 236 solid footprints from shipped Verdant geometry: 113 tree trunks,
  boulders, rock outcrops and ruin walls. Canopies, grass and walkable surfaces
  remain passable; authored lanes, spawns and objective approaches stay open.
- Share a cached spatial index, bounded A* search and swept collision between
  the native client, server movement authority and fill bots. Routes respect
  hero clearance, smooth safe segments and replan when live structures change.
- Enforce tree/stone collision on movement packets, including long steps;
  preserve normal movement speed and the existing input/modal controls.

## [0.18.0-rc.5] - 2026-09-08

### Added
- Right-click the battlefield or minimap to order a persistent hero route. Local
  golden waypoints and a destination ring show the intended movement; another
  order replaces it and cancels a pending approach/cast.
- Route around solid towers and bases using their existing collision radii;
  project obstructed destinations to reachable clearance and stop on arrival.
  This uses the current collision model, not a terrain navmesh.
- Native input-driven navigation capture with independent UDP confirmation of
  obstacle detouring, destination arrival, menu/orbit isolation and camera pan.

### Preserved
- Left-click/touch movement and attacks, left-click/touch minimap camera pan,
  Alt+right-click orbit, speed limits and server movement authority.

## [0.18.0-rc.4] - 2026-09-07

### Added
- Add a server-authoritative six-item base shop, class recommendations, starter
  gold and passive match income. Equipment affects damage, attack/spell rate,
  movement and resources; paid purchases survive death/reconnect and reset on rematch.
- Add circular hero portraits, a gold local-player halo, lane/river markings
  and the actual yellow camera ground-footprint outline to the bottom-right minimap.
- Add shared radial detection for enemy hero minimap markers. This is minimap
  detection only; world rendering and network snapshots still expose full positions.

### Changed
- Increase default hero presentation height by 26% with a one-time saved-default
  migration; preserve custom hero settings and existing creature sizes.
- Give both teams a fixed camera orientation with a diagonal midlane matching
  the minimap; retain deliberate orbit, zoom, follow and recenter controls.
- Rebuild the playable HUD with compact resource bars, ability states,
  inventory/gold and a modal shop using bundled OFL-licensed Inter typography.
- Extend native UI capture to real receipt-confirmed purchases, shop dismissal,
  both team spawns and 720p/1080p; extend normal-rules match acceptance to equipment.

## [0.18.0-rc.3] - 2026-09-07

### Fixed
- Keep dead heroes at zero HP when shared XP grants a level, until the normal
  authoritative respawn restores them.
- Remove the pause-menu local restart that stranded an admitted player. Add
  clickable help dismissal and make Escape close help before opening Pause.
- Hide healthy connection status over the minimap, improve HUD contrast and
  bound the result panel with an accurate automatic-rematch countdown.
- Face both home spawns from the lane side so the sanctuary cannot hide a
  newly admitted hero behind its arches in the default camera view.

### Changed
- Tune team-shared lane XP for the full five-player roster; fill bots use legal
  unlocked offensive abilities, distribute classes across both factions and
  rally through an open lane after level 6 to finish the base push.
- Add a bounded real-UDP, normal-rules two-round acceptance runner with roster,
  objective protection, reset, progression and snapshot-health evidence.
- Add source-independent practice, host and remote-join launchers with validated
  player counts/addresses, session logs and cleanup of their owned processes.
- Add native 720p UI capture coverage and a tester-first beta guide for September 8.

### Release status
- Controlled native 3D beta candidate for the tested macOS ARM64 package.
  See the dated beta readiness record for measured match/UI evidence and
  remaining human, hardware, platform/network and dependency-review limits.

## [0.18.0-rc.2] - 2026-09-05

### Changed
- Bring the original Verdant Confluence Blender arena into native 3D: jade/sage
  forests, pale stone routes, turquoise river, ruins, sanctuaries and watchtowers.
  Warm sun/cool fill and a wider play camera support the new architectural scale.
- Derive runtime assets deterministically from the preserved scene; normalize
  walk surfaces and reconcile mitered base ramps without changing server routes.
- Attach faction structures to authoritative owners, including destruction and
  rematch; share environment/actor assets and preserve optional 2D behavior.
- Remove El Bueno, both imported slimes and Wendigo Hollow plus their previews.
  Keep 15 heroes and King Mutatio; original animated stone/crystal minions and
  guardian retain the removed creatures' gameplay roles.
- Replace the unconditional internal-review package guard with a content check
  of actual files, denied hashes, approved provenance and embedded permissions.
- Add opt-in native GPU screenshot evidence and an isolated capture runner.
- Order local-player fallback spawning after snapshot admission to prevent a
  duplicate entity and startup panic. Hide development controls/hotkeys when
  debug UI is disabled; use supported ASCII separators in gameplay text.

### Release status
- The four-model asset conflict is addressed by exclusion and original
  replacements. The package remains a controlled playtest candidate; human
  sessions, long performance runs, platform/network coverage and remaining
  dependency dispositions are separate gates. See the dated Verdant test guide.

## [0.18.0-rc.1] - 2026-09-05

### Changed
- Prepare the native Models3d candidate for controlled playtests, with a dated
  implementation ledger and reproducible package containing binaries and assets.
- Join is idempotent, reconnect restores complete authoritative state, reserved
  seats count toward capacity, and abandoned matches reset after a bounded grace.
- Rematches rebuild all gameplay state and repeat release formation/countdown;
  release servers reject development god/speed commands.
- Protocol 1 negotiates snapshots in datagrams of at most 1200 bytes, with bounded
  reassembly and epoch/round/tick ordering; legacy JSON scripts remain supported.
- Join retries until authoritative admission or visible rejection, with recovery.
- Models3d camera orbit uses held Alt+right mouse; shared modal/debug input rules
  isolate gameplay. Roster layout excludes inactive content and scrolls at 720p.
- Shipped heroes play attack/cast/death clips, with distinct allegiance shapes,
  bounded combat effects, visible action feedback and hotbar availability.
- Models3d startup uses shipped assets without optional 2D loads or SDK downloads.
- Bases require a protecting lane tower to fall first. Scenario bots spend skill
  points, use applicable self-sustain and require wave support for tower dives.
- Match logs report progression, deaths, objectives, disconnects and victory.
- Update existing crossbeam-channel to 0.5.15 to address GHSA-pg9f-39pc-qf8g
  in the client networking dependency, without adding packages or changing the SDK revision.

### Release status
- Asset provenance conflicts in four models restrict the current package to
  internal review. Public distribution needs rights-holder evidence or replacements.
- This is a candidate with outstanding human, visual, performance, platform and
  network certification gates. Automated tests do not certify a public release.
- XP rewards remain unchanged pending measured full-roster pacing; gold has no
  spending path. Optional 2D asset failures remain outside this 3D milestone.

## [0.17.1] - 2026-09-05

### Fixed
- Clean-checkout locked builds now retain the existing git SDK revision in
  Cargo.lock, without dependency upgrades or a sibling checkout override.
- Include the two existing CC0 slime minion models and their provenance
  manifest in version control so the default 3D renderer can load them.
- Derive the large UDP regression fixture from the shipped avatar roster and
  assert the replicated identity, avoiding dependence on local Arena downloads.
- Keep the shipped avatar roster to the 16 committed offline models; remove
  references to local-only Arena downloads while preserving those local files.

### Documentation
- Add the current 3D readiness audit, prioritized gameplay/UI/network roadmap,
  reproducible verification results and a mandatory full-match/rematch test gate.
  This patch is a development delivery fix, not a playtest-ready release.

## [0.17.0] - 2026-07-29

### Added
- Desktop and mobile now share direct screen-space combat input: click or tap a
  living hostile hero, minion, neutral, tower, or base to select it and request
  the Q attack. Touch-sized logical-pixel hit areas remain stable across 2D
  camera zoom, while Tab and middle-click selection remain available.
- Out-of-range unit casts now queue a bounded approach to the moving selected
  actor and emit exactly one cast after entering the shared scaled ability
  range. Manual ground movement, target death, or target removal cancels it.
- Ground taps provide the same 2D click-to-move path as desktop primary clicks;
  target, minimap, and UI presses are consumed so one gesture has one action.

### Changed
- Keyboard Q/W/E/R and the 64-pixel on-screen skill buttons now queue through
  the same target-aware cast path. Self-target skills still cast without an
  enemy. Missing-target, cooldown, mana, and approach states have explicit
  diagnostic feedback.

### Fixed
- Local cooldowns no longer begin for out-of-range requests that the server
  would reject without producing an attack. Direct 2D target selection no
  longer depends on a middle mouse button or a zoom-sensitive ground radius.

## [0.16.1] - 2026-07-28

### Changed
- `Y` now toggles hero camera follow in both visual modes. If the minimap is
  currently supplying a focus override, `Y` clears it and immediately restores
  hero follow; `Space` remains the force-recenter shortcut.
- 2D player nameplates now scale against hero height and estimated label width
  instead of using a fixed oversized transform.

### Fixed
- 2D ground movement no longer stops accepting commands when camera follow is
  unlocked. Right-click and Alt also no longer accidentally toggle follow or
  capture the cursor in `sprite2d`; their legacy 3D behavior is preserved.

## [0.16.0] - 2026-07-28

### Added
- **TASK-2D-PRODUCTION-READINESS-01 — readable match actors.** Genuine 2D
  mode now presents the six authoritative lane towers with Green-square or
  Blue-diamond team badges and explicit TOP/MID/BOT labels. Both teams' lane
  minions use the same color-plus-shape language. Proxy reconciliation runs
  after snapshot/interpolation updates, remains one-to-one with authoritative
  owners, and recursively removes its bounded cues when an owner disappears.
- Added occupied-alpha bounds to every non-player 2D actor definition and an
  offline screen-space readability validator. Focused ECS tests cover the
  exact six-lane-tower plus two-base plus 18-minion render world, idempotent
  24→23 lane-tower/minion cleanup, sustained teardown/recreate bounds,
  team/lane cues, authoritative projection, and `models3d` isolation.
- Added a real-server 5v5 UDP regression which receives and verifies a full
  runtime-dependent JSON datagram in the asserted `8192 < bytes <= 65507`
  range containing ten players, eight structures, and 18 minions, then proves
  the server recovers after malformed and oversized client datagrams.

### Changed
- The genuine 2D camera is twice as close and render-only actor sizes now use
  occupied pixels to preserve the tower > hero > minion hierarchy at default
  zoom and maximum zoom-out. The selection portrait atlas now covers all ten
  manifest characters while preserving the original five cells byte-for-byte.
- Client and harness receive storage is now 65,536 bytes, covering the legal
  IPv4 UDP application-payload ceiling of 65,507 bytes. The server checks a
  complete serialized snapshot against that ceiling before sending, rejects
  oversized client requests whole, and rate-limits malformed/send diagnostics.

### Fixed
- Removed the exact-8-KiB receive truncation that produced repeated Serde EOF
  failures at column 8192 and intermittently hid trailing structures/minions.
- Lane towers and minions no longer collapse to near-subpixel silhouettes at
  supported 2D camera zooms.

## [0.15.0] - 2026-07-28

### Added
- **TASK-FULL-2D-WORLD — genuine orthographic 2D game mode.** `sprite2d` now
  creates a planar XY render world with one `Camera2d`, deterministic 55×55
  tiled terrain, paths, a traversable diagonal river, forest belts, both
  bases, all lane structures, camps, and boss pits. Heroes, minions,
  structures, neutrals, bosses, projectiles, markers, bars, labels, and
  bounded combat VFX use cached Bevy 2D sprites; the mode no longer renders
  the old 3D arena, GLBs, mesh billboards, or directional-light scene.
- Added a tested XZ↔XY projection/picking layer, orthographic follow/free-pan
  camera with clamped zoom and minimap focus, stable foot-Y layer sorting,
  deterministic prop placement, a 4,096 static-entity ceiling, and a 256 VFX
  cap with two-second cleanup.
- Added original CC0 world art produced through Higgsfield Recraft V4.1,
  `client/assets/world2d/manifest.json`, a topology-aware offline validator,
  negative fixtures, and final world/contact-board proof artifacts.
- **TASK-2D-RELEASE-VERTICAL-SLICE — networked 2D combat presentation.** All
  five sprite heroes now have manifest-driven attack, cast, hit, and death
  one-shots in addition to idle/run. Accepted server casts replicate a safe
  action sequence/kind/slot so local and remote clients play each action once;
  HP deltas drive hit/death/respawn transitions with deterministic priority.
- Added an art-directed `presentation2d` layer for the arena, towers, bases,
  team minions, neutrals, both raid bosses, projectiles, cast/hit/heal/death
  VFX, portraits, and UI framing. Sprite mode replaces primitive/GLB combat
  actors with cached billboard art while preserving their gameplay roots;
  the default 3D path remains available.
- Added a frozen style bible/gap matrix, expanded asset validation for the
  sprite manifest v2 and presentation atlas, and a real-UDP two-client combat
  action test covering accepted, rejected, sequential, legacy, and unknown
  action fields.
- Added `make game2d` as the direct single-client launcher for the illustrated
  presentation; it preserves `GAME_SERVER_ADDR` behavior from `make game`.
- **TASK-2D-SPRITE-PROTOTYPE — optional animated 2D player visuals.** The
  pre-join screen now keeps independent 3D-avatar and 2D-sprite selections
  and offers five original characters: Mossback Teapot, Neon Axolotl Courier,
  Origami Storm Heron, Clockwork Turnip Oracle, and Void Jelly Astronaut.
  `models3d` remains the default; set `OMOBA_PLAYER_VISUAL_MODE=sprite2d` for
  billboarded, unlit sprite-sheet visuals in the existing 3D arena. Local and
  remote sprites select idle/run loops from owner movement, and the optional
  cosmetic id is validated, reconnect-retained, and snapshot-replicated.
- Added `client/assets/sprites/manifest.json` as the runtime source of truth,
  CC0 provenance documentation, and `scripts/validate_sprite_assets.py` for
  structural PNG/manifest validation (including negative contract tests).

### Changed
- **`ekza-bevy-sdk` is now a git dependency.** `client` and `server` depend on
  https://github.com/ekza-space/ekza-bevy-sdk (branch `main`) instead of a
  relative `../../ekza-bevy-sdk` path, so a fresh clone of this repo builds
  without any sibling checkout. Local development still uses the on-disk SDK
  via a gitignored `.cargo/config.toml` `[patch]` override.

## [0.12.1] - 2026-07-06

### Fixed
- **Character select popped up mid-game (TASK-25).** Any client-side
  connection teardown (3 s snapshot staleness, transport failure, wait
  timeout) respawned the team-select overlay even for a joined player — a
  transient hiccup silently kicked you back to "pick a character" and let
  you re-enter. Now every teardown logs its reason, and a session with a
  committed join never shows the select screen again: the client
  auto-reconnects on the 2 s retry cadence and auto-rejoins with the
  remembered loadout + persistent session id (the server reclaims the
  session for up to 30 s, so hero/team/position survive short outages).
  The connection panel shows "Connection lost — reconnecting (attempt
  N)..." meanwhile; the select screen still appears for players who never
  joined, and the manual Retry button keeps working.

## [0.12.0] - 2026-07-06

### Added
- **TASK-24 — slime minion models.** Lane minions render as team-colored
  CC0 "Mimic Slime" creeps (Halloween Rising, Polygonal-Mind; green
  "Classic" / blue "Water") staged from the Open Source Avatars collection
  with retargeted UAL clips, replacing the placeholder spheres. Minions go
  through the shared model-scale pipeline (0.6× hero height, tweakable via
  `model_scale_overrides.json` keys `slime-green`/`slime-blue`), stand on
  their measured foot offset, get the VRM double-sided material fix, and
  animate from the replicated AI state (marching/chasing → walk,
  attacking → attack). Headless analyzer now measures `minions/` too
  (36 models).

### Fixed
- **Camps and raid bosses were entombed in decorative boxes.** The three
  neutral camps and both boss pits sit exactly at jungle-block centers, so
  the 12×4×12 decorative boxes fully enclosed the creatures. Blocks within
  10 units of a camp/boss anchor are no longer spawned (5 of 10 removed):
  camps and bosses now stand in open clearings and are visible from the
  battlefield.

## [0.11.0] - 2026-07-06

### Added
- **TASK-23 — bot lane-push AI.** Fill bots now actually play instead of
  wandering at spawn: each bot takes a lane (Mid/Top/Bot round-robin),
  walks its lane waypoints toward the enemy base (geometry mirrors the
  server's lane control points, oriented by the server-assigned team),
  fights enemy players and minions it meets (approach into Q cast range,
  hold, cast — ranges from the shared per-class ability kits), sieges
  enemy towers in reach, and rejoins its lane from the nearest waypoint
  after a respawn. The server stays fully authoritative: bot movement
  steps fit the speed budget and the server enforces cast range/cooldown/
  damage. New `harness::bot_ai` module (pure, unit-tested brain), harness
  snapshot mirror now models minions and structures for targeting, and a
  live integration test proves a brain-driven bot pushes ≥20 units along
  its lane on a real server with server-accepted positions.

## [0.10.0] - 2026-07-06

### Added
- **TASK-22 — matchmaking and gated match start.** The server now has two
  explicit match modes (`OMOBA_MATCH_MODE`): `release` (default) queues
  joining players, forms the match to a full 5v5 roster
  (`2 × OMOBA_TEAM_SIZE`, default 5, clamped 1–16), assigns balanced teams
  server-side (client team choice becomes a preference), runs a 3-second
  countdown, and only then starts the match; `dev` preserves the historical
  instant start on first join for local development. New replicated match
  phases `forming { ready, needed }` and `starting { countdown_ms }`;
  countdown rolls back to forming if a player drops, and an empty queue
  returns to lobby. Joins beyond a full roster are rejected and logged.
- **Client matchmaking UX.** The lobby overlay now walks through the search
  states: "Searching for match...", "Waiting for players — X/10",
  "Match found! Starting in N...". The client adopts the server-assigned
  team on spawn (release-mode balancing) instead of waiting for its
  requested team to be acked.
- **Fill bots for solo testing.** `cargo run -p harness --bin bots`
  (`make bots`, `make play-bots`) joins N dummy UDP clients (round-robin
  classes/avatars, join-resend until acked, ping keepalive, light wander)
  so one developer can fill a 5v5 queue and walk the full matchmaking flow.
- **Makefile/dev-flow split.** `make server` (release), `make server-dev`,
  `make start` (dev quick-start, unchanged UX), `make start-release`,
  `make play-bots`, `make bots BOTS=<n>`, extended `make stop`; RUNBOOK and
  README document modes, env vars, and the solo bot flow, and state
  explicitly that instant start is dev-only.
- **Tests.** 10 new server unit tests (mode parsing, formation gating at
  9/10, countdown + rollback, 5v5 balancing, full-match rejection, dev
  instant start), a client overlay-state test, and a release-mode harness
  integration test (`OMOBA_TEAM_SIZE=1`: solo waits, second player triggers
  countdown → running, teams balance 1v1). Existing harness gameplay tests
  now run the server explicitly in dev mode.

## [0.9.1] - 2026-07-06

### Fixed
- **Characters walked backwards.** Movement code aligned the entity's +Z axis
  with the walk direction, but character models face -Z (Bevy forward), so
  every model rendered 180° from its heading. Local yaw now points -Z along
  the movement direction (`(-dx).atan2(-dz)`); the flipped yaw replicates
  as-is, so remote players match. Raid-boss models (same VRM-staged facing)
  keep the server's +Z yaw convention and get a 180° model-child rotation
  instead.

## [0.9.0] - 2026-07-06

### Added
- **TASK-21 — world-relative character size.** Characters were normalized to
  0.26 world units in a world tuned for `PLAYER_SIZE = 1.0` (46-unit base
  pads, 4-unit jungle blocks, camera at ~19 units) — barely visible.
  `DEFAULT_MODEL_TARGET_HEIGHT` is now 1.15 with range [0.3, 3.0]; persisted
  target heights saved under the legacy scale (below the new minimum) are
  migrated to the new default on load instead of being clamped.
- **TASK-21 — spawn platform traversal (League-style).** The base pad is now
  walkable: `MapLayout::terrain_height(x, z)` describes the pad top and a
  6-unit linear ramp band around it, matching four new visible ramp slabs
  spawned per pad (corner-overlapping, team-colored). Local player gravity,
  the jump-fallback hop, remote players, and minions all ground onto that
  surface client-side; the server keeps its flat ground plane (no protocol
  change). Normalized models now also expose a measured foot offset, so
  character feet rest on the surface instead of the entity origin floating
  at cube half-height (models used to sink ~0.2 into the 0.7-tall pad).

## [0.8.0] - 2026-07-05

### Added
- **TASK-20 — character scale normalization module.** New
  `client/src/model_scale.rs` owns all model-size logic. Every character and
  boss GLB is measured once in bind pose straight from the loaded glTF data
  (node transforms × mesh bounds — independent of animation state or spawn
  timing; raw heights ranged 0.64 m..2.41 m across legacy models, roster
  avatars, and bosses) and its root is rescaled absolutely to the shared
  target height, so all characters render at exactly the same size by
  default. Per-model multipliers live in
  `client/assets/config/model_scale_overrides.json` (slug → multiplier,
  missing = 1.0), hot-reloaded ~1 s while the game runs. A headless analyzer
  mode (`OMOBA_MEASURE_MODELS=1 cargo run -p client`) prints the measured
  height table using the same code path the game uses.

### Fixed
- **Model rescaling no longer compounds.** The old normalization sampled the
  world-space AABB after spawn (timing/animation dependent) and re-applied
  relative factors on top of the already-scaled transform when the target
  height changed. Scales are now always derived from the raw measured height;
  the AABB fallback for primitive stand-ins remembers its first raw
  measurement and stays absolute too.

## [0.7.1] - 2026-07-03

### Fixed
- **Server: pre-join ghost players.** Any packet (including the transport's
  immediate `Ping` heartbeat) used to create a fully joined default player
  (Green, default character) that appeared in everyone's snapshots and could
  start the match. Endpoints are now tracked as `joined = false` until their
  `Join` packet arrives: they still receive snapshots (for addressing) but are
  excluded from the replicated player list and from all gameplay (movement,
  casting, skill upgrades, rematch/god-mode/speed-boost requests, minion and
  tower and neutral targeting, buff regen, and kill-reward splits).
- **Client: lobby overlay blocked the character-select screen.** The
  full-screen "Waiting for match to start..." overlay is now `Pickable::IGNORE`
  and only shows once the local join is committed, so the pre-join class/
  avatar/team select UI stays visible and clickable on a fresh server.
- **Client: team click while disconnected silently lost the join.** Picking a
  team with a dead transport no longer commits the selection and despawns the
  select overlay (which stranded the player); it now triggers the same
  reconnect flow as the Retry button and keeps the select screen up.

## [0.7.0] - 2026-07-03

### Added
- **TASK-19 — raid bosses: epic neutral objectives with team buffs.**
  - **Two raid bosses on the neutrals system**: Wendigo (bottom pit, spawns at
    60 s match time, 900 HP) and King Mutatio (top pit, spawns at 180 s,
    1500 HP), placed at 180°-rotationally-symmetric pits derived with the same
    map formula as the jungle camps. Bosses aggro when attacked, use a larger
    leash (full-HP reset at the pit), and respawn 180 s after death while
    camps keep their 40 s cooldown. All tuning is named constants in
    `server/src/balance.rs`.
  - **Team buffs on boss kill**, replicated via a new additive
    `team_buffs` snapshot field (`serde(default)`): Wendigo's Favor (+15%
    ability damage, 90 s) and Mutatio's Might (+25% ability damage plus
    2 HP/s team regen, 90 s). Re-kills refresh the timer; both buffs combine
    multiplicatively; the server applies the damage multiplier and the regen
    authoritatively. Rematch (`reset_match`) clears buffs and restarts the
    boss spawn schedule.
  - **Client presentation**: bosses render their staged CC0 GLB models
    (`client/assets/bosses/`, staged/retargeted/validated by the existing
    avatar pipeline with a dedicated manifest) scaled to ~3x player height,
    with HP bar, floating nameplate, idle/walk animation driven by the
    replicated AI state, and a match-HUD indicator listing the local team's
    active buffs with remaining seconds. Boss slugs live outside the player
    roster manifest, so they are never selectable as player avatars
    (covered by a shared-crate test).
  - **Tests**: server unit coverage for the spawn schedule, boss stats/pits,
    per-type respawn, buff apply/expiry/refresh/team scoping and authoritative
    buffed damage/regen; harness integration coverage for live boss spawn
    timing and stats over the wire; HUD text unit tests; asset validation for
    the boss directory (`--roster-min/--roster-max`).


## [0.6.0] - 2026-07-03

### Added
- **Ekza Arena avatar sync (`arena-sync` crate).** New workspace tool that
  pulls Avatar cards from the on-chain Ekza Arena registry (raw JSON-RPC
  `getProgramAccounts` + minimal borsh parsing, no anchor client), fetches
  each card's metadata, enforces the model-format classifier (only `vrm` /
  `glb` — what Bevy's glTF loader handles; mirrors the on-chain
  `ProjectProfile "omoba"` in solana-stellar), downloads the model +
  thumbnail into `client/assets/avatars/`, and idempotently merges the
  entries into `manifest.json` under collection "Ekza Arena".
  Usage: `cargo run -p arena-sync -- [--rpc …] [--dry-run]`.

### Changed
- **Avatar roster is now file-first.** `shared::avatar_roster()` reads
  `client/assets/avatars/manifest.json` at runtime (override with
  `OMOBA_AVATAR_MANIFEST`); the compile-time embedded manifest is only the
  fallback. Avatars synced from the chain appear in the team-select grid
  after a client restart — no rebuild. Client and server must share the same
  manifest file, otherwise the server's slug validation rejects runtime-added
  avatars.
- Roster unit test now checks invariants (lower bound, unique slugs,
  non-empty license/source) instead of a hard 10–20 size window.

## [0.5.0] - 2026-07-03

### Added
- **TASK-18 — environment decoration: procedural vegetation from primitives.**
  - New client-only `DecorPlugin` (`client/src/decor.rs`) that dresses the
    arena with stylized low-poly props assembled purely from Bevy primitives
    (Cuboid, Sphere, Cylinder, Cone, Capsule3d): 3 tree variants, 2 bush
    variants, grass tufts, 4 flower variants, and 2 rock variants — no
    external art assets.
  - Deterministic seeded scatter (`generate_layout`, inline splitmix64 PRNG,
    no new dependencies): forest belts along the arena edges, trees/boulders
    ringing the jungle blocks, grass/flowers/bushes across the open meadow.
    Exclusion zones derived from the real map constants keep lanes, base
    pads, towers, neutral camp clearings, the river, and the jungle blocks
    completely clear; covered by unit tests.
  - Purely cosmetic: no collision, no server/shared changes, no networking.
    Fixed layout: 396 props = 970 entities (budget ceiling 1200), spawned
    once at `Startup` under a single `DecorRoot`, reusing 5 shared mesh and
    12 shared material handles so Bevy batches instances.
  - Client-local F4 debug toggle hides/shows the whole decoration layer
    (Visibility flip on `DecorRoot`, logged).
  - `MapLayout` now exposes the lane/river/jungle-block/camp geometry as
    shared methods consumed by both the map renderer and the decor layout,
    so the exclusion math cannot drift from the rendered map.

## [0.4.0] - 2026-07-03

### Added
- **TASK-17 — playable demo: hero classes + VRM avatar roster.**
  - **Four hero classes with distinct Q/W/E/R kits** (Warrior, Mage, Ranger,
    Cleric; 16 distinct ability definitions) defined in the `shared` crate and
    resolved **authoritatively on the server** per player. Kits reuse the
    projectile-damage / self-heal / self-mana-restore primitives with per-class
    numbers; rank mechanics unchanged (max rank 3, `rank_effect_scale`,
    cooldown/range scaling) and slot unlock levels preserved (Q@1/W@2/E@4/R@6,
    now enforced server-side per cast). Casts carry a slot index and cool down
    per slot; skill upgrades cap at the shared max rank.
  - **CC0 avatar roster (16 VRM avatars)** staged as GLB with embedded
    retargeted clips (`idle`/`walk`/`attack`/`cast`/`death`, Quaternius UAL,
    CC0) under `client/assets/avatars/` with a provenance manifest. The
    manifest is embedded in the `shared` crate so client and server agree on
    the shipped set; unknown slugs fall back to the default model (and unknown
    class ids decode as Warrior) without breaking packets.
  - **Pre-join selection flow**: class buttons (name + kit summary), a
    16-avatar thumbnail grid, then team; the join packet carries
    `{team, character, hero_class, avatar, session_id}` and the server
    replicates class + avatar to every client. `OMOBA_AUTOJOIN=<class>:<slug>:<team>`
    joins without UI for automation/evidence runs.
  - **Runtime avatar animation**: roster avatars load lazily, spawn for local
    and remote players, and drive the idle/walk locomotion graph from movement
    state (with a short idle-grace hysteresis so snapshot interpolation does
    not flap the animation). The VRM double-sided material fix now covers the
    whole roster (previously Paco-only).
  - **Class-aware HUD**: the hotbar shows the selected class's ability names
    and per-slot rank; the match HUD lists each slot's ability with effect
    numbers, per-slot cooldown, and lock level.
  - **New tests**: shared kit/unlock/rank/roster unit tests; server tests for
    per-class cast resolution, self-target heals, unlock gating, rank caps, and
    avatar-slug normalization; harness end-to-end scenarios for two clients
    joining with different class+avatar (replication + distinct kit costs),
    locked-slot rejection, and hostile class/avatar values falling back safely.

### Fixed
- Roster thumbnails that were actually JPEG data under a `.png` name are now
  staged with their real extension (Bevy picks the image decoder by extension);
  the client enables the `jpeg` Bevy feature. `scripts/stage_avatars.py` sniffs
  the magic bytes when staging.

### Earlier unreleased work shipped with this release

### Added
- **VRM avatar support + one CC0 humanoid (`Paco`):** the engine now loads VRM 0.x
  avatars through the existing glTF model catalog. VRM 0.x files are glTF 2.0
  binary containers whose VRM-specific data (`VRM`, spring bones, blendshapes) is
  listed under `extensionsUsed` only — never `extensionsRequired` — so Bevy's
  standard `GltfLoader` ignores it and still loads the mesh + skeleton. The
  avatar is staged as `.glb` (a byte-identical glTF 2.0 container) so the asset
  server selects the glTF loader by extension; the validate-and-copy step lives
  in `scripts/convert_vrm_to_glb.py`. Added a new `EkzaCharacter::Paco` variant
  (SDK enum + `ALL` + `BUILTIN_MODEL_MANIFEST` → `downloaded/paco.glb`), so it
  appears in the character-select UI and spawns/normalizes like other models.
  Avatar: *Paco* (Avatar 211) from ToxSam's **100Avatars R3**, **CC0** — see
  `ATTRIBUTION.md`. The avatar ships **no animation clips**, so it renders as a
  static skinned mesh via the existing anim-less fallback (no idle/walk
  locomotion); see the progress note for how to add clips later.
- **Headless gameplay test harness (`harness/` crate, `publish = false`):** a new
  workspace member that spins up the *real* UDP server on a unique loopback port
  per test and drives it with typed bot clients over the JSON wire protocol — no
  GPU, no renderer, no human. Layered into `protocol` (a documented test mirror of
  the server wire format), `server` (`ServerProcess`, RAII: kills the child on
  drop), and `bot` (`Bot`, typed packet senders + freshest-snapshot polling).
  Integration scenarios in `harness/tests/gameplay.rs` assert: join → snapshot at
  full HP; god mode prevents all damage (with a no-god-mode control proving damage
  is detectable); speed boost widens the movement-authority clamp; and an
  `upgrade_skill` with zero points is a server-side no-op. Run via
  `make verify-gameplay` (builds the server first, then `cargo test -p harness
  -- --test-threads=1`). No server/client source was modified.
- **TASK03 — upgradable skills:** the primary ability (Q) now scales with an
  authoritative per-slot rank. Server tracks `ranks: [u8;4]` in `PlayerState`,
  handles a new `UpgradeSkill { slot }` packet (spends one skill point, capped at
  `MAX_SKILL_RANK`), and the projectile damage is `PRIMARY_ABILITY_DAMAGE_BY_RANK`
  by Q rank (now an increasing table 20→52). Client shows each slot's `Lv N` and an
  upgrade ↑ button (lit when a point is spendable); the `U` key upgrades Q.
- **TASK04 — God Mode (debug):** a left-side toggle button makes the local player
  invulnerable for gameplay debugging. Authoritative: `ClientPacket::SetGodMode`
  sets a server-side `god_mode` flag that skips all player damage (projectile,
  neutral, and minion attacks). Not networked back; the requesting client owns it.

### Added
- **TASK05 — Debug Speed Boost:** a button next to God Mode (bottom-left) toggles an
  authoritative movement multiplier (`DEBUG_SPEED_MULTIPLIER`). The server widens the
  movement-authority clamp so the boosted client is not rubber-banded; the client
  moves faster locally. Re-asserted on (re)connect.

### Fixed
- Minions now always prioritize enemy minions over players: while any enemy minion
  is within vision a minion never targets a player (overrides sticky player aggro);
  players are only chosen when no enemy minion is in range. Covered by
  `minion_prefers_enemy_minion_over_closer_player`.
- Debug toggles (God Mode / Speed Boost) now take effect reliably: a single
  edge-triggered send could be lost (UDP, connection races, fresh server session),
  leaving the server flag unset — so god mode "did nothing" and speed boost
  rubber-banded. The client now re-asserts the current toggle state to the server
  ~2x/sec (idempotent; server logs only on change), and the snapshot reconcile
  widens its local snap threshold while boosting so the boosted player is not
  snapped back. Verified end-to-end against a live server (`set_god_mode` /
  `set_speed_boost` received and applied).
- Debug toggles can now be driven by keyboard (**F2** god mode, **F3** speed boost)
  as a reliable fallback if the on-screen buttons do not receive clicks; toggling
  logs `[debug] god_mode/speed_boost -> <bool>` client-side, and the server logs
  receipt, to diagnose the command path end to end.
- God Mode now reliably keeps the player alive: besides skipping damage at every
  player-damage site, the server restores god-mode players to full HP **and full
  mana** each tick (after damage, before respawn) and on toggle, so no missed path
  can kill them and abilities can be cast freely.
- Stopped per-frame `"idle/walk animations were not found"` log spam for models
  without locomotion clips: the animation library now skips a GLTF once evaluated
  (gating on `evaluated_characters`) instead of re-checking every frame.

### Changed
- Skill upgrade arrows now appear **only when a point can actually be spent** on that
  slot (hidden otherwise) instead of always showing dimmed.
- God Mode debug button moved to the bottom-left, on the same line as the skill bar,
  and is re-asserted to the server after a (re)connect (the server resets the flag for
  a fresh session).
- First level is reachable in ~3 minion kills (`LEVEL_XP_THRESHOLDS[0]` 120 → 90) so the
  skill-upgrade flow is easy to exercise during playtests.

### Fixed
- Target selection (`Tab` nearest-enemy and middle-click) no longer picks **friendly minions**: minion candidates now skip same-team units like players and structures do, so the enemy base tower can be selected near friendly minion waves (`client/src/combat.rs`).
- Head HP/Mana bar for player models is now anchored to a deterministic normalized head height (`NormalizeModelScale.head_local_y`) instead of unstable per-frame AABB sampling, so the bar sits above the head for every character regardless of GLB pivot (previously drifted to mid-body for `wang`/`toka`).

### Added
- **UI/UX iteration:** team-select buttons now show their `Green`/`Blue` labels (previously bare colored squares) plus a flow hint ("Pick a character, then a team to join the match."); the in-match HUD gains color-coded HP and Mana bars (HP tints green/amber/red by ratio) shown only while the match is `Running`.
- Production authority hardening: stable optional client session ids in join packets, client-side persistence for the id, and server-side reclaim of timed-out player slots from a new UDP endpoint.
- Standalone sibling `ekza-bevy-sdk` repository with stable Ekza-Stellar character ids, built-in 3D model manifest metadata, GLB validation helpers, and a Bevy-gated model catalog loader for local/remote GLB assets.
- SDK model validation module and examples: typed GLB validation reports, configurable rules, issue enums, a `model_check` CLI example, a headless `model_cache` built-in source verifier, and an interactive Bevy `model_viewer` viewport.
- TASK-12: centralized server gameplay tuning in `server/src/balance.rs` with `docs/balance-tuning.md`; release gate checklist, manual QA matrix + run log, and release readiness report under `docs/`.
- `scripts/verify_task_12_qa_matrix_live_udp.py` and `make verify-task-12` for recorded two-client UDP join (M1) and cast/mana/damage smoke (M3).
- `PRIMARY_ABILITY_DAMAGE_BY_RANK` / `SKILL_SLOT_COUNT` in `balance.rs` for documented per-rank and four-slot progression hooks.
- Server regression test tying jungle camp templates to `balance` constants; `cast_drains_mana_respects_cooldown_and_blocks_empty_mana` for cast/mana/cooldown invariants.
- **TASK-13 (client):** Match HUD column (level, XP, skill points, upgrade key hint, HP/mana, target summary, objective line, F1 reminder); bottom skill bar with four labeled slots (`Q`–`R`) wired to the same cast action until the server exposes distinct skills; centralized key labels in `input_bindings`; F1 help overlay with control and objective copy; clearer victory/defeat next-step text; help panel only renders during `Running` so lobby/victory overlays stay readable on reconnect/snapshot transitions; bracketed skill slot line and display strings derived from `SKILL_SLOT_KEY_LABELS`; unit tests for binding/display consistency.
- **TASK-14**: Client connection lifecycle (`Connecting` / `WaitingForServer` / `Connected` / `Disconnected`), bounded wait and stale-snapshot handling with named thresholds in `session_config`, transport failure signaling from the UDP thread, teardown that clears replicated entities and re-opens team select, manual **Retry** after disconnect, ingest/apply snapshot pipeline ordering for Bevy 0.18, snapshot-channel disconnect detection (`NetIncomingDisconnected`), pause menu closes on **Disconnected**, minimap visible only while **Connected**, preferences save when the resolved server address resource updates, settings panel shows current server address text, and `docs/network-client-session.md` for constants and manual QA cross-reference.
- Client preferences file: graphics (lighting, model scale), character selection, and optional `game_server_addr` with load precedence `GAME_SERVER_ADDR` → saved file → default; pause menu **Reset graphics to defaults**; paths documented in `client/src/persistence.rs` and `RUNBOOK.md`.
- **TASK-15:** Playtest and ops documentation — root `README.md`, `docs/playtest-script.md` (10–20 minute session), `docs/bug-report-template.md`, `docs/mvp-scope-and-limitations.md`, `tasks/MVP-CHECKLIST.md` (MVP vs deferrable), expanded `RUNBOOK.md` troubleshooting with recovery steps, cross-links from `docs/features.md`, and `.gitignore` whitelists so these paths stay versioned (previously blanket-ignored).
- Added a reproducible multiplayer session verification harness at `scripts/verify_task_02_multiplayer_session_flow.py` that exercises sequential and simultaneous joins, repeated joins, timeout cleanup, reconnect-as-new-player, server restart recovery, and four-client snapshot consistency against the live UDP server.
- Added focused client coverage for authoritative local-player selection so duplicate local `Player` entities cannot silently break gameplay systems that rely on `Query::single()`.
- Added multiplayer session policy documentation and a `TASK-02` progress log with the recorded session matrix.
- Jungle neutral camps: three server-simulated camp types (Skirmisher, Bruiser, Spitter) with distinct HP, damage, attack range, and kill rewards; placement mirrors client jungle layout (off-lane).
- Server-authoritative neutral AI (idle, proximity/damage aggro, chase, attack, leash reset, respawn), snapshot sync, and `TargetKind::Neutral` for player casts.
- Client rendering for neutrals (sphere mesh) and HP bars consistent with other units; TAB and middle-click target selection includes neutrals.
- Level-based player progression driven by server-authoritative XP thresholds and stat scaling.
- Snapshot propagation of progression fields (`level`, `xp`, `next_level_xp`, `skill_points`) for synchronized client state.
- Local HUD progression readout for level, XP progress, and available skill points.

### Fixed
- Neutral kill XP now uses `grant_player_xp` so jungle rewards level the same way as other XP sources.

### Changed
- Server movement/cast authority: transform packets are clamped by server speed/time/map bounds instead of being trusted as teleports, and cast requests now require authoritative range checks against live player, minion, structure, and neutral target positions.
- Client/server character identity now uses the shared `ekza-bevy-sdk::EkzaCharacter` type while preserving existing snake_case packet values.
- Server: allow `clippy::items_after_test_module` on the binary and `clippy::too_many_arguments` on `simulate_projectiles`; allow `clippy::assertions_on_constants` in `balance` unit tests (keeps `-D warnings` clean for `cargo clippy -p server`).
- Server refactor: split monolithic `server/src/main.rs` logic into focused modules (`progression`, `neutrals`, `world`, `session`) while preserving runtime behavior and test coverage.
- Server runtime loop now runs under a headless Bevy `App` + `ScheduleRunnerPlugin`; mana regeneration was moved to ECS (`Player`/`Health`/`Mana` components and systems) with a sync bridge to the existing authoritative state maps.
- Server ECS combat slice: introduced `server/src/gameplay/combat.rs` and `GameplayPlugin` for message-driven `projectile -> minion` collision/damage resolution (`DamageEvent`), with minion ECS mirroring and legacy minion-hit handling removed from `simulate_projectiles`.

## [0.2.0] - 2026-04-01

### Added
- Implemented TASK-05 player leveling and stat progression, including XP thresholds, level-up scaling for HP/mana, and respawn compatibility with upgraded stats.
- Added progression-oriented server tests covering multi-level XP transitions and respawn behavior after scaling.
- Added client progression ingestion and HUD presentation of progression state.
- **TASK-03**: Full match lifecycle — `Lobby → Running → Victory → (rematch) → Running` state machine on both server and client.
  - Server starts in `Lobby`; match begins when the first player sends a `Join` packet.
  - Victory state blocks all movement and cast input from clients.
  - Auto-rematch after 10 s or immediately on `RequestRematch` packet; resets structures, minions, projectiles, and players without restarting binaries.
  - Client UI: Lobby overlay ("Waiting for match to start..."), Victory overlay with winner text and rematch countdown, no overlay during Running.
  - Added lifecycle state diagram in `.agent/tasks/TASK-03/spec.md`.
- Synchronized agent workflow guidance for Cursor and Claude, including task reuse, repo task proof loop continuation, and mandatory `git worktree` usage for non-trivial isolated work.
- Repository-level documentation rules for changelog maintenance, feature inventory updates, progress logging, and SemVer-based version handling.
- Initial `docs/features.md` and `docs/progress/` structure for ongoing release tracking.
- Added `docs/agents/README.md` with copy-paste prompts for single-task and parallel task execution.
- Standardized agent prompts and repo-facing coordination docs on English for this international project.
- Added project-scoped Cursor subagents in `.cursor/agents/` (`verifier`, `code-reviewer`, `search-agent`, `reasoning-agent`) to improve verification, review, search, and architecture support workflows.

## [0.1.0] - 2026-04-01

### Added
- Initial repository version baseline from `[workspace.package].version`.
