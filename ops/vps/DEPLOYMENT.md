# Deploy OMOBA to RU and Global

The workspace version in [Cargo.toml](../../Cargo.toml) determines the release version. The [Release workflow](../../.github/workflows/release.yml) builds player packages and creates a draft. [Regional VPS deployment](../../.github/workflows/regional-deploy.yml) updates both game servers, both Account APIs and the RU portal. The Global portal has a separate deployment process in Vercel.

## Check the running versions

From the root of the reviewed checkout, use Python 3.12 and the `compatibility.json` files built with the server packages.

```sh
python3 scripts/deployment_status.py --dist dist
```

The command checks both regions by default. Use `--market ru` or `--market global` to check one. It reads public endpoints and queries the lobby contract without SSH. It reports versions, protocol numbers and failed checks. Exit code 0 means all requested checks passed. Exit code 1 means at least one failed.

| Field | Interpretation |
|---|---|
| `lobby_release` | The lobby must report the exact release version, even if its protocol is compatible. A null value means the version could not be verified. |
| `lobby_udp` | The lobby is unreachable or its protocol, catalog, geometry or gameplay revision differs from the expected contract. |
| `stale_contract` | The contract belongs to another version. Check the source revision and package. |
| `regional_sign_in` | The optional sign-in check failed. Inspect detailed diagnostics on the trusted operator machine. |

A version mismatch is expected before an upgrade. Verify the application and portal commit SHAs separately against the deployment record.

## Prepare the release

1. Record the game and portal commits, review results and test outcomes. In the release PR, check that [portal-revision.txt](portal-revision.txt) contains the full reviewed commit SHA from `o-moba/omoba-web`. Verify the allowed countries, region discovery origin, legal document versions and sign-in providers for each market.
2. Confirm the SSH host keys, host markers and database regions. Before adding a marker to a legacy database, independently verify its region. Check the active HTTPS proxy, GeoIP, email delivery and sign-in configuration. Keep the existing proxy ports available to the service that owns them.
3. Verify a recent protected backup in each region. Restore it into an isolated instance in the same region. Record the outcome and duration. Check match state and confirm that identity secrets are preserved.
4. Confirm that the Global portal is ready in Vercel. Coordinate the server switch with the [client release](../../docs/RELEASING.md). Verify client compatibility, confirm the maintenance window and check that no matches are active before pausing writes.

Provision hosts, DNS and providers separately before the first rollout. The workflow does not publish a release, promote Vercel deployments or install a persistent agent.

## Deploy through GitHub Actions

1. After merging, wait for push CI to pass on the latest `main` commit. Set the public Actions variable `OMOBA_VKID_CLIENT_ID`. Keep operator tokens, SSH keys and host configuration on the trusted operator machine. Repository readers can access build logs and artifacts.
2. Publish a stable GitHub release tagged `vX.Y.Z` at that commit. This triggers builds of both server packages, compatibility contracts and the RU portal. Drafts, prereleases, pushes and pull requests cannot switch services. To retry, start a new `workflow_dispatch` run on the same eligible tag. The operator rejects reruns of an existing run.
3. When GitHub requests approval, use a clean checkout of the same reviewed commit on one trusted machine. Install Python 3.12, OpenSSH and the GitHub CLI. Authenticate `gh` as the approving owner with permission to read Actions and write commit statuses. Configure local SSH aliases and set `RU_HOST`, `RU_IP`, `GLOBAL_HOST` and `GLOBAL_IP` outside Git. Specify the actual network region of the machine.

   ```sh
   python3.12 scripts/regional_deploy.py watch --network-region global
   ```

4. Compare the SHA printed in the terminal with the one in Actions. Under **Review deployments**, approve `production-vps` for both regions. The environment allows only `v*` tags, requires owner approval and disables administrator bypass. The operator waits up to 45 minutes for a single approved run. Keep the machine online and the checkout unchanged. Run only one operator at a time.
5. The operator verifies the tag against `main`, the latest stable release, CI, the owner’s approval and the Actions artifact SHA-256. Both regions must pass `check` before either can run `apply`. The operator deploys RU first and then Global, checking authorization before each switch and public endpoints afterward.
6. Actions waits up to 55 minutes for the operator to report the commit status `vps/<run_id>`. A timeout fails the job. Cancelling a workflow cannot interrupt a migration already in progress. Check both regions before retrying. A failure can leave only one region updated. Keep writes paused until you verify both schemas and services.

## Run the deployment tools manually

Build from a clean checkout. Retain the version, SHA-256 and compatibility contract alongside each archive. Build the [RU portal bundle](ru/README.md#portal-bundle) separately.

```sh
python3 scripts/release.py build server --market ru
python3 scripts/release.py build server --market global
```

### RU

Set the local environment variables on the operator machine. The [paired rollout](ru/README.md#server-bundle) checks the server, portal and existing Caddy installation. If Nginx is still serving traffic, agree on a transition that preserves routes and TLS before switching proxies.

```sh
python3 ops/vps/ru/deploy.py check --host "$RU_HOST" --ip "$RU_IP" \
  --server "$RU_SERVER" --portal "$RU_PORTAL" --revision "$GAME_SHA" \
  --contract "$RU_CONTRACT" --network-region "$NETWORK_REGION"
```

### Global

Run the [international rollout check](README.md#repeatable-international-rollout) on the provisioned VPS from the matching source revision. On a shared PostgreSQL instance, restrict operations to the game database. Obtain separate approval to stage the portal in Vercel and to switch the domain after API verification.

```sh
python3 ops/vps/global/deploy.py check --package "$GLOBAL_SERVER" \
  --sha256 "$GLOBAL_SERVER_SHA256" --revision "$GAME_SHA"
```

Both checks must pass. Once the region is approved, use the same arguments with `apply`. The deployment tools back up the database, run migrations and apply grants. Running migrations again by hand can interfere with recovery.

## Verify the rollout

Confirm the running SHA, lobby version, API region, database schema and portal availability. Use the same public `OMOBA_RELEASE_DISCOVERY_ORIGIN` and `OMOBA_RELEASE_GLOBAL_LEGAL_VERSION` values used to build the client. Set `NETWORK_REGION` to the actual network region for each check.

```sh
python3 scripts/deployment_status.py --dist dist --network-region "$NETWORK_REGION" --client-config
```

A successful workflow covers one network. Check both markets from Russia, the EU and another supported country. Test sign-in, email delivery and profile persistence on a real device in each location.

## Rollback and reporting

On failure, pause writes and preserve changes made since the backup. Check schema compatibility before reverting binaries. The previous API rejects schema 14. Restoring a binary symlink leaves the database unchanged. If database recovery is necessary, restore into a separate database, reconcile new records and coordinate the switch. Preserve regional secrets and match state. Database recovery is manual.

In the public report, record UTC time, region, versions before and after, source commits, package checksums, restore results, checks and the release decision. Keep host addresses, SSH aliases, environment details and full logs in private operations records. Keep secrets, database URLs, cookies, codes, dumps and player data out of Git and chat.
