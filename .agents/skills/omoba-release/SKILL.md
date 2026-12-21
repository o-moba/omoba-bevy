---
name: omoba-release
description: Prepare, verify and publish an OMOBA GitHub playtest from main. Use for version bumps, release tags, missing packages, player instructions and final download checks.
---

# Publish a playable OMOBA release

Use [0.47.0 RC1](https://github.com/o-moba/omoba-bevy/releases/tag/v0.47.0-rc.1) as the minimum for player guidance and downloads. Verify facts for the new build. Follow the [release guide](../../../docs/RELEASING.md) and the repository's human attribution rules. This procedure covers the public GitHub playtest. Server deployments, store submissions and dev builds have separate approvals.

## Freeze the source

1. Fetch the latest main and tags. Inspect drafts as well as the last public version. Compare source trees and merged changes since both. If history changed, find the equivalent tree on main before listing commits. Leave published tags in place.
2. On a clean topic branch, update the workspace version, workspace entries in Cargo.lock, README, feature inventory and dated CHANGELOG section. Include only changes that shipped. Check `python3 scripts/release.py notes` for a stale or fallback section.
3. Run `make check` and `make sdk-pin-check SDK_BRANCH=main`. Review identities, messages and diff. Merge through a reviewed PR with required checks green. Fetch main again and verify the merge SHA and tree. Check for concurrent changes before tagging the reviewed commit.
4. Push only the new annotated version tag. Confirm the Release run uses that tag and SHA. Require successful macOS, Windows, Linux, Android and draft jobs. The draft job can succeed with a partial artifact set. Inspect each job and asset. Repair a partial draft only from the same source. Never recycle an older binary.

## Build the download set

- Download the draft packages to a fresh directory. Check the workflow's SHA256SUMS.txt before adding anything. Test archive integrity, executable architecture, APK signature and version. Smoke-test each platform where available and disclose any missing runtime tests.
- Check the Android profile and certificate independently. The current direct CI task can produce a Debug APK with a temporary signer. For distribution run `python3 mobile/android/build.py --release --contour prod --market global --channel direct` on the reviewed checkout and sign the aligned unsigned output with the existing playtest key. Verify the final version, signature and upgrade path. On an arm64 device, confirm the Release label and enter an offline match past the hero picker. Never distribute a Debug build as Release or uninstall an existing profile to work around a signing mismatch. Record the actual Android source commit, build method and signer certificate fingerprint in SOURCES.txt.
- Generate compatibility.json from the tagged source with `cargo run --locked -q -p shared --example compatibility -- manifest`. Check both regional lobbies and available workers using the [compatibility guide](../../../docs/release-compatibility.md). A successful probe confirms the contract only. Run `make product-release-check` and review the [regional results](../../../docs/product-integration.md). Hold back unsupported online claims and document any unavailable services in the playtest guide. Report actual match tests separately.
- Include desktop launchers for supported play modes with instructions, readable scripts and separate profile directories. Preserve existing profiles. Never bundle credentials or accept terms. Verify endpoints, launch behavior and platform commands before promising multiplayer.
- Write SOURCES.txt with the tag, full source SHA, workflow run URL, toolchain, platforms, signing limitations and origin of any separately packaged files. Include the new launchers and both metadata files in the final SHA256SUMS.txt. Hash every asset except the checksum list itself.

## Write and publish

Use an English title describing the update. Include these sections in the GitHub body.

- **What's new** with player-visible changes since the last public build, fixes, links to the relevant PRs and any server or entitlement requirements.
- **Downloads** with direct links for Apple silicon, Windows x64, Linux x64, Android arm64 and launchers. Explain signing, installation and upgrade constraints. State iOS availability separately.
- **Play online** with regional availability, profile and account limitations, party steps and the actual scope of testing. If blocked, explain why and lead with offline play.
- **Offline practice** with copyable commands for macOS, PowerShell and Linux, working directories and the path from Home into a match.
- **Verify your download** with links to all metadata, the tagged changelog, exact commit and build. Use absolute links and the current tag.

Preview the final title, body, links and remote asset inventory. Download the finished draft again, save its body outside the asset directory and run the following from the tagged checkout.

```sh
python3 .agents/skills/omoba-release/scripts/verify_downloads.py "$ASSETS" "$BODY"
```

Stop on missing assets, broken links, failed checks, unreviewed text or stale versions. Publish only with authorization. Keep 0.x playtests marked as pre-releases. Confirm the public URL and every download without authentication, repeat the checksum check and report the URL, source, build and remaining limitations. Never report a draft as published.
