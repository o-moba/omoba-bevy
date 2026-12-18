# RU release checklist

Run this for every RU release before it is announced, and keep the result: copy the
[result template](#result-template) to `docs/progress/<date>-ru-release-<version>.md`
and fill it in. A release ships only when every row is PASS or an owner-approved N/A.
This replaces the April 2026 gameplay-slice gate
([docs/release-gate-checklist.md](../../../docs/release-gate-checklist.md), kept as a
historical record).

Platforms: Windows, Linux, macOS and Android (iOS has no RU build,
[docs/markets.md](../../../docs/markets.md)). For the unified release, use the player
packages from `dist/v<version>/` exactly as published on both portals. The RU-only
server bundle is under `dist/v<version>-ru/server/`. Record the published SHA-256s.

`<RU portal>`, `<RU Account API>` and `<RU lobby>` (host:port) below are the RU
profile's names in [scripts/markets.py](../../../scripts/markets.py), the only place
they are written; `python3 ops/vps/ru/ru_host.py names` prints them.

## Current pre-release snapshot — 2026-11-11

This is a readiness snapshot for the fully verified continuation game baseline
`a7cd574b9accc211c5c4f09033f2e0661163ec61` and portal baseline
`84525384bc6e8d37991e2ad3fe4f2dd4a5d30d41`, **not a release result**. No RU version
has been selected and no S3/S4/S10 deployment or publication has been authorized.
The current decision is **NO SHIP**. `OPEN` means no acceptable evidence for this
exact RU release; it does not mean a check failed. Replace this snapshot with the
filled result template only when executing an authorized release.

| Rows | State | What is already known / what is still required |
| --- | --- | --- |
| S1 | OPEN | Baseline `a7cd574b` passed its own CI 43016841080 (7/7) and Release 43016841500 (4/4). The owner-required local `make check` on the final selected release commit is not recorded; subsequent documentation commits do not transfer this baseline to another SHA |
| S2 | OPEN | Four-platform PR packaging is evidence of buildability, not `make release-ru` output in `dist/v<version>-ru/` with its contract and hashes |
| S3–S4 | OPEN | Exact server/portal bundles have not been shipped or accepted on the RU host; owner-controlled action |
| S5–S9 | OPEN | No current RU host status, external preflight, lobby/worker compatibility or reboot result for this candidate |
| S10–S11 | OPEN | No authorized GitHub RU release/catalog/IPFS publication or Russian-network download/hash/count check |
| S12 | OPEN | No current RU monitor/probe/test-alert acceptance for this candidate |
| P1–P9, all four platforms | OPEN | Existing unit, browser and loopback tests do not replace fresh-player scenarios on exact published RU packages; Android requires a listed physical Vulkan device |

Additional launch blockers outside those rows: independent human review of PR148/33;
isolated actual/identical RU-host stepped and sustained capacity with actual cgroup
usage and uplink/network overhead; WAN/multi-host/fault and public trust/directory
provisioning; independent off-host recovery with measured RPO/RTO; owner decisions
for C2/C4; legal/provider/signing/catalog gates. The shared-dev mixed30s control
reached 549.64 MiB summed process RSS (not PSS/cgroup usage), so the historical
500 MiB lobby limit and 16-arena setting remain unvalidated. See
[exact workload evidence](../../../docs/evidence/linux-capacity-workloads-2026-11-10/README.md),
[current portal loopback evidence](../../../docs/evidence/portal-loopback-2026-11-10/README.md)
and [current handoff](../../../docs/plans/HANDOFF-LOBBY-2026-11-07.md).

## 1. Server and build gate (once per release)

| # | Check | How | Pass when |
| --- | --- | --- | --- |
| S1 | Local gate | `make check` on the release commit (the owner decides on local results, not GitHub CI) | green |
| S2 | Unified packages and RU servers | Build the player packages once with `--market global` and the RU servers with `release.py build server --market ru`. Keep `compatibility.json` and `SHA256SUMS`. | All four platforms and the RU server bundle are built. The same player files will be published on both portals. |
| S3 | Server ship | `ru_host.py ship --package dist/v<v>-ru/server/omoba-<v>-ru-server-linux-x64.tar.gz --check`, then `--apply` | preflight `ok`, result `DEPLOYED` (or `UNCHANGED`), the pre-migration backup listed (an off-host set and a rollback dump) when a schema existed |
| S4 | Portal ship | `ru_host.py portal-bundle --web <omoba-web>`, `ru_host.py ship-portal --bundle … --apply` | `DEPLOYED` (or `UNCHANGED`) after the RU Account API readiness response identifies its region as `ru` |
| S5 | Host status | `ru_host.py status` | `"ok": true`, no problems (backups included: a set off-host from the last 26 h, a passed restore drill, a current escrow) |
| S6 | Public preflight | `make release-ru-preflight` from a computer outside the host (DNS, the lobby's UDP compatibility check, HTTPS routes; `python3 scripts/release.py preflight --market ru --contract dist/v<v>-ru/compatibility.json` also compares the release) | prints `"ready": true` |
| S7 | Lobby compatibility | `cargo run --locked --quiet -p shared --example compatibility -- check <RU lobby> dist/v<v>-ru/compatibility.json` | exit 0 |
| S8 | Worker compatibility | while a bot match from P3 runs: the same command against `<RU IPv4>:41000` (or the worker port in `journalctl -u omoba-lobby-ru`) | exit 0 |
| S9 | Reboot (new host, or after a kit change) | `ru_host.py reboot-check --apply` | `"ok": true`; note `seconds_to_ready` |
| S10 | Downloads | Use the [unified publication commands](../../../docs/RELEASING.md#one-player-client-for-russia-and-the-international-market) and install each catalog on its own Account API. The public RU source tag identifies the unified client's source revision. | `"ready": true` with `--unified-with https://app.omoba.io/api/releases`: both portals serve identical bytes for each platform and release. |
| S11 | Download from a Russian network | Download one package from `<RU portal>`'s download page over a Russian connection (no VPN); `ru_host.py downloads --since <today>` | the sha256 matches the page and the count for that platform went up; note the network and platform |
| S12 | Alerts | `ru_host.py status` (no `monitor:` problem); on the probe host `systemctl is-active omoba-probe@ru.timer` and `python3 /opt/omoba-probe/market_probe.py check --env-file /etc/omoba-probe/ru.env`; once per new host or bot, `ru_monitor.py test-alert` on the host ([README › Monitoring and alerts](README.md#monitoring-and-alerts)) | timer active, probe `ok`, the test message arrived; no unit alert was sent during S3/S4 (a planned restart is not a failure) |

## 2. Per platform

Run each row on every platform with a fresh player unless the row says otherwise.
For Android use a Vulkan device from the published minimum list (LR-25).

| # | Check | Steps | Pass when |
| --- | --- | --- | --- |
| P1 | Clean install, first run in Russia | Start the unified package with fresh test settings from a Russian network. Confirm the suggested region and select Russian on the card. Open both documents, accept, press «Продолжить» and restart. | The picker suggests Russia. Both documents open on `<RU portal>`. The RU lobby starts after confirmation. The region and document edition survive restart. About shows the build, `12+`, both documents and the RU source link. |
| P2 | Regional sign-in | Use VK ID and email from the Russian first-launch sign-in screen. For each provider, create a profile from the game and sign in to a profile created earlier on the site. Approve the device, confirm in the client and restart. | Each journey reaches its original RU profile after restart. The international portal and API do not accept its RU device or session. |
| P3 | Bot match | Play a server bot match («Боты на сервере») to the end. | The match ends normally; the result and XP show in the game and in the history on `<RU portal>` |
| P4 | Casual queue | Two clients (any platforms) queue Casual. | They land in one match (bots fill after the wait); the match is unrated and appears in both histories |
| P5 | Ranked queue | Queue Ranked. | The searching screen shows the queue count; after 5 minutes it offers Casual without leaving Ranked (O-1); with 10 humans the match is rated |
| P6 | Reconnect | Mid-match, kill the client (Android: swipe it away), start it again within 180 s. | «Вернуться в матч» rejoins the same seat; a bot played it meanwhile |
| P7 | Update from the previous RU release | Install the previous RU release with a test account and play a match. Launch the unified package with the existing desktop settings. Where the app ID changed, install the unified app and sign in to the same RU account. | The same profile and history are available. An in-place desktop update keeps the existing key and settings. A separate install enrolls a fresh device key for the same profile. |
| P8 | Incompatible server | Start the previous release (or a client with a different protocol) against the new server. | The localized update-required prompt with a download button (LR-14), no endless reconnect, no crash |
| P9 | Protect progress and reinstall (LR-18) | Fresh player: finish one bot match, back on Home press «Защитить» on the card → «Привязать VK ID» → link. Note the player tag and the profile on `<RU portal>`. Uninstall (Android: uninstall the app; desktop: remove the settings folder), install again, accept, Profile → «Войти через VK ID» with the same VK ID → «Использовать этот аккаунт после перезапуска» → restart. Then Profile → «Защитить прогресс» → «Создать коды восстановления», write one code down, uninstall again, install, «Привязать или восстановить аккаунт» → «Ввести код восстановления» → restart. | The card appears after the first match and is gone once VK is linked; Profile shows «VK ID привязан»; after each reinstall the game plays the same profile (same tag, rating, history; the same profile on the portal), never a merge; the used code shows one fewer unused code |

## 3. Decision

- Any FAIL in S1–S12 or P1–P9 blocks the announcement. This includes S9 whenever
  `reboot-check` is applicable: record its PASS and `seconds_to_ready` before sign-off.
  Fix and rerun the affected rows, or roll back (`ru_host.py rollback`,
  [README › Rollback](README.md#rollback)).
- Record N/A only with the reason and the owner's approval; for S9, explicitly record
  why this is neither a new host nor a kit change. No applicable row may be omitted.
- The owner signs off the result file in `docs/progress/`.

## Result template

```markdown
# RU release <version> (<date>)

Commit <sha>; packages dist/v<version>-ru/ (SHA256SUMS sha256 <…>); server release
<version>-ru-<sha7>; portal release <rev7>-<sha8>; tester <name>.

| # | Result | Evidence / notes |
| --- | --- | --- |
| S1 | PASS | `make check` <time> |
| S2 | | |
| S3 | | |
| S4 | | |
| S5 | | |
| S6 | | |
| S7 | | |
| S8 | | |
| S9 | | seconds_to_ready = |
| S10 | | |
| S11 | | network, platform, count |
| S12 | | |

| # | Windows | Linux | macOS | Android (device, Android version) |
| --- | --- | --- | --- | --- |
| P1 | | | | |
| P2 | | | | |
| P3 | | | | |
| P4 | | | | |
| P5 | | | | |
| P6 | | | | |
| P7 | | | | |
| P8 | | | | |
| P9 | | | | |

Blockers: <none | list>
Decision: <ship | no ship>, <owner>, <date>
```
