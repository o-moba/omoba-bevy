# OMOBA product integration checks

Keep the product checks with the game. The game defines the regions, release
contract, map geometry and player journeys. A change to one of these contracts
should update its integration test in the same review. The portal and Registry
own the tests that require their servers, data stores and build outputs.

## Run a check

| Command | Environment and purpose |
| --- | --- |
| `make product-health` | Public services, no login. Check availability and flag rollout gaps. |
| `make product-release-check` | Same requests, plus the compatibility manifest built from this checkout. Every missing capability fails. |
| `python3 scripts/product_health.py --strict --network-region ru` | Run from a real RU network. Repeat with `global` from outside RU. A flag states the expected region and never changes the source IP. |
| `python3 scripts/product_health.py --contract path/to/compatibility.json --strict --json` | Check an exact packaged client and print machine-readable statuses. |
| `python3 -m unittest discover -s scripts -p 'test_product_health.py'` | Offline tests, including failure paths. |

The [Product health workflow](../.github/workflows/product-health.yml) runs
on the default branch at minute 17 each hour and on manual dispatch. It
only runs in the upstream repository. Strict dispatch checks the public
capabilities. Use the local release command as well for a particular Rust
contract. Do not send credentials or deploy from this workflow.

- **PASS** means the observed contract held at check time.
- **FAIL** means a required contract failed, including transport failures.
  The checker continues with other services and exits nonzero.
- **GAP** means a rollout capability is incomplete. A successful hourly
  run can contain gaps. A release run fails on every gap. Treat missing
  coverage as a release blocker even if the rest of the service is online.

The rollout exceptions are RU native methods returning 403, incomplete
provider sets, Global registration explicitly closed with no edition and
its corresponding legal pages, a directory reporting
`game_directory_unavailable`, missing map credits or scene endpoints,
and a game package without editor support. Remove the relevant exception
and update its test when each feature goes live. An unexpected 5xx,
a cross-region response, a forbidden provider or a redirect fails the
corresponding check. Never fix an outage by broadening the exceptions.

## Acceptance scenarios

| Journey | Where to run | Evidence required |
| --- | --- | --- |
| Open the game | Hourly, both markets | Landing and play pages respond, the manifest describes a clean WebGL 2 practice package with WebAssembly, and the served entry matches its digest. The digest detects mixed deployments. |
| Reach the lobby | Hourly, both markets | A real UDP handshake returns the correlated server contract. Compare protocol, catalog, map geometry and gameplay across regions. Release checks also compare each server to the client. Version labels alone do not establish compatibility. |
| Resolve an account region | Hourly and from each expected geography before release | Both services agree on the visitor's region, each reports its own account region and readiness, and native and portal methods agree. RU never offers Google. A visitor in RU gets no Global provider. |
| Enter as a guest | Hourly | The portal returns an expired-session 401 and the native public origin denies the private profile route with 403. Check the registration edition against both published documents. |
| Discover servers and view standings | Hourly | Check the directory region, contour, validity window and at least one open lobby with a compatible contract. Native client tests verify signatures. The public leaderboard page check covers rendering only. Use the authenticated portal suite for rows and season progress. |
| Register, enter a match and recover | Isolated PostgreSQL in [CI](../.github/workflows/ci.yml) and nightly | `make test-postgres-harness` exercises synthetic provider registration, admission, reconnect, lifecycle, ready checks, party exits, worker recovery, remake, surrender, Ranked eligibility and victory. Inspect each named phase and confirm fixture removal. |
| Start a new web round | Local release build | Use [the browser checks](../browser-client/touch-smoke.mjs) against the built package. Verify WebGL 2 frames, movement, accepted actions, pause and a new round with another hero. |
| Inspect an approved creation | Hourly | Registry and portal must agree on geometry, revision and per-target model digests. Published credit rows must refer to active models and match the author and Hub profile shown by the portal. The editor needs a compatible browser package. No user model is downloaded by the scheduled job. |
| Create, review and revoke a model | Disposable Registry, Hub and portal | Follow [the portal test guide](https://github.com/o-moba/omoba-web/blob/main/docs/browser-play.md). Check upload, review, owner selection, two active clients, artist navigation, withdrawal, group inheritance, individual overrides, unsaved trial and cancel. |

For the database suite use a disposable local `omoba_test` database and
the setup in the PostgreSQL job. The harness creates real database state.
Never point it at a hosted player database. A provider fixture does not
prove that VK, Google or a mail provider delivered a live sign-in.

## Operations and privacy

Use the Actions summary for the failing check name. Confirm it from a
second network, then check the corresponding service's private logs.
If a lobby fails, distinguish UDP reachability from an incompatible build.
If methods disagree, compare the native API, portal and deployed legal
edition for that region. For a map mismatch check deployment order and the
Registry revision before replacing an asset. Repeat after the fix.

Public source may contain public client endpoints, synthetic fixtures,
test logic and fixed status labels. Keep test accounts, provider secrets,
database access, SSH details, private topology, backup locations, raw logs,
traces and screenshots with personal data in restricted infrastructure.
The scheduled job uses only HTTPS GETs to fixed targets and the existing
UDP compatibility probe. It never follows returned links or starts a match.
Production sign-in, payments, deletion and publication need separate
consent and controlled test identities.

The hosted runner is a single observation point. For continuous operations
use the [external probe](../ops/probe/README.md) from independent networks
and private host checks for service health, disk, backups and restore drills.
Confirm the last successful check and alert delivery separately. The public
job cannot prove database isolation, restore readiness or provider delivery.
GitHub schedules can be delayed or disabled after inactivity. See
[scheduled workflow behavior](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule),
[secure workflow use](https://docs.github.com/en/actions/reference/security/secure-use)
and [OWASP logging guidance](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html#data-to-exclude).
