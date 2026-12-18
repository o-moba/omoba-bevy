# Small-host OMOBA beta

See [RU and Global deployment rules](DEPLOYMENT.md) for the release sequence and the address-free status report.

Target: `ssh vds-eternal`, 77.246.105.57, Linux x86_64. Native clients enter UDP4000; the lobby assigns UDP41000–41001. This is the OMOBA lobby, separate from Ekza Space TCP3001 and Studio HTTPS. Initial cap: two matches, ten slots per match; solo bot play also consumes a room. This cap is an operating limit, not a load SLA.

Build the Linux `server` and `omoba-account-api` with pinned Rust 1.97.1 and `--release --locked`. Run the latter with `migrate` for schema upgrades. The lobby has no renderer and does not need avatar model files on disk: shipped manifests are embedded, approved hosted assets are checked through the Registry.

Deployment layout:
- `/opt/omoba/releases/<source>/`: immutable binaries and source identity.
- `/opt/omoba/current`: symlink to active release.
- `/opt/omoba/database.env`: root-only runtime connection; systemd reads it before dropping to user `omoba`. Never commit or print it.
- `/var/lib/omoba/matches` and `lobby-outbox`: persistent owner-only manifests/receipts/outboxes.
- PostgreSQL database `omoba` in the existing PostgreSQL16 instance, accessed through localhost2003. `omoba_owner` owns schema, `omoba_game` is restricted runtime, `omoba_portal` is a reserved NOLOGIN role. Existing databases and credentials are preserved.

Before starting, run `omoba-account-api migrate` using a temporary owner credential, apply `account-api/ops/grants.sql` with `game_role=omoba_game` and `portal_role=omoba_portal`, revoke PUBLIC access/CREATE and disable owner LOGIN. Keep migrations separate from normal runtime. Install this unit, `systemctl daemon-reload`, then `systemctl enable --now omoba-lobby`. The entire lobby/worker group is capped at700MiB and150% CPU; normal service restarts stop the workers and use durable interrupted-match recovery. Existing application-level recovery can adopt surviving workers after a lobby-only crash, but this unit intentionally treats a service restart as a group restart.

Checks: `systemctl status omoba-lobby`, `journalctl -u omoba-lobby`, `systemctl show omoba-lobby -p MemoryCurrent -p CPUUsageNSec`, and a real authenticated remote client allocation. An open UDP socket alone does not prove gameplay. Watch simulation/snapshot delays and Studio availability while testing concurrent rooms. Only open UDP4000/41000–41001 if the host/provider firewall requires it; preserve unrelated rules.

Rollback: stop `omoba-lobby`, point `current` at the previous compatible release, start again. Never delete live match directories or drop the database. First deployment has no prior OMOBA service: rollback means stopping/disabling this service and leaving durable state for inspection. Studio/API are unaffected. Back up the dedicated database and match/outbox state before schema changes; current deployment creates a fresh database only.

Client: production builds connect to the compiled lobby (77.246.105.57:4000 unless a release passes `--server`) and have no server picker; a desktop `GAME_SERVER_ADDR` overrides it for developers. Dev-contour builds (the OMOBA Dev app) choose Dev, Local or Custom in their Connection panel ([docs/connection-profiles.md](../../docs/connection-profiles.md)). Market builds compile their own lobby ([docs/markets.md](../../docs/markets.md)). Temporary worker endpoints never replace the lobby.

## International Account API

Build the international lobby and Account API with `python3 scripts/release.py build server --market global`.
The archive and checksum land under `dist/v<version>/server/`. The RU bundle is a separate
`python3 scripts/release.py build server --market ru` build.

1. Stage the two binaries from the international archive under `/opt/omoba/releases/<revision>/`.
   Install `omoba-server` as `server`, the filename the existing lobby unit uses.
2. Back up the international database. Run `omoba-account-api migrate` from the staged release
   with the migration role. Apply the database grants in the
   [Account API runbook](../../account-api/README.md#regional-sign-in-portal-schema-12).
   The lobby and the Account API use their respective runtime roles on that same database.
3. Use [account-api.env.example](account-api.env.example) for the Account API's root-only
   `/opt/omoba/account-api.env`. Set the international database URL, independently generated
   secrets, the Country GeoIP database path and the approved Google and SMTP credentials.
   Create the unprivileged `omoba-account` service user and group and install
   [omoba-account-api.service](omoba-account-api.service). The database and GeoIP files stay
   on the server. Switch `/opt/omoba/current` to the staged release and start the services.
4. Point `account.omoba.io` to the international host's TLS ingress and import
   [Caddyfile.account-global](Caddyfile.account-global). Set `OMOBA_ACCOUNT_INGRESS_KEY` from a
   root-only systemd environment file on the Caddy service and set the same value in the
   international portal. Validate the Caddy configuration with that environment before
   reloading. The key authenticates the portal's forwarded client address to the ingress.
5. Check `/health/ready` returns `X-Omoba-Account-Region: global` before enabling accounts on
   `app.omoba.io`. After both regional portals are deployed, run `scripts/check_regional_sign_in.py`
   from Russian and international networks. Complete the live provider and device tests in the
   Account API runbook before announcing the client.

### Repeatable international rollout

On the provisioned European VPS, [global/deploy.py](global/deploy.py) checks the
same-host database, runs a pre-migration dump, applies schema and grants and
switches the two services to the checked bundle. Use a maintenance window when
no game is running. It expects the existing production layout above, a root-owned
`/opt/omoba/host.json` containing
`{"market":"global","portal":"https://app.omoba.io"}`, a root-only
`/var/backups/omoba` directory and the temporary `omoba_owner` PostgreSQL URL in
root-only `/opt/omoba/migration-url`. Revoke the temporary login and remove the
private URL file after the release. Apply only from the source checkout matching
the release grants. Caddy, DNS, GeoIP, SMTP and provider settings are provisioned
once before running it.

```sh
python3 ops/vps/global/deploy.py check --package <archive> --sha256 <digest> --revision <git-sha>
python3 ops/vps/global/deploy.py apply --package <archive> --sha256 <digest> --revision <git-sha>
```

When the public API is ready, stage the matching portal commit with
`node scripts/deploy-global.mjs stage <portal-sha>` in omoba-web. It checks the
production project and builds in Frankfurt without assigning the domain. Promote
the verified deployment with
`node scripts/deploy-global.mjs promote <deployment-id> <portal-sha>`. Rerun
the public provider checks and an actual account/device round trip after promotion.

## DEV contour (separate VPS)

The dev lobby never runs on this host. It runs on a dedicated dev VPS (ssh alias `vds-dev`, address from `DEV_IP`) as `omoba-lobby-dev.service`. That unit uses user `omoba-dev`, UDP 4100 + 41100, `registry.dev.ekza.io`, a closed loopback passport (no dev passport yet; `avatar.ekza.io` is production) and its own career database `omoba_dev` in the dev Supabase Postgres on that host. A public lobby does not start without a database, and it matches only signed accounts, so a guest-only lobby is not possible. Install and update it only with `ops/vps/dev/lobby_dev.py`, which refuses this host, its address, every production unit, user and path, and any production or hosted-Supabase database URL. Dev tester clients (`release.py build … --contour dev`) connect to `lobby.dev.omoba.io:4100`, keep their state in `omoba-bevy-dev` and refuse this lobby at run time. Runbook: [dev/README.md](dev/README.md).
