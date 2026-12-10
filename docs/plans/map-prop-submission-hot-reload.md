# Map prop submissions and hot reload pilot

EazyHood's [Calyx Lantern contribution (#168)](https://github.com/o-moba/omoba-bevy/pull/168) inspired this pilot. It gives us a real map prop and an existing instance on Verdant Confluence to verify the workflow end to end.

## What already exists

- The [OMOBA creator catalogue](https://app.omoba.io/creators) provides model references, revision-pinned briefs and links into Ekza Hub (the Studio publishing UI). The production Registry already serves OMOBA-approved avatar and weapon renditions.
- The dev [Community Sculptures page](https://app.dev.omoba.io/sponsor) links into Hub with `kind=map_prop`, `project=omoba` and `requirement=community.map.sculpture`. The existing flow validates a GLB, publishes its immutable revision after curator review and sends the prepared `map-prop-glb-v1` rendition to the game owner for approval. A separate placement review activates it for 24 hours at `opposite-dragon`.
- The [game runtime](https://github.com/o-moba/omoba-bevy/blob/dev/docs/community-sculptures.md) already polls approved placements every 30 seconds, downloads and verifies the exact rendition, and refreshes or removes the decoration without a restart or a bundled GLB. The existing map visual configuration can also target individual authored instances, as #168 demonstrates.

## Verification on 2026-12-10

- The dev portal showed the approved Jade Fortune sculpture and the contribution link. The dev Registry listed the model and the available `opposite-dragon` slot. The downloaded GLB matched its approved size and SHA-256. There were no active placements during the check.
- The dev Hub returned a TLS handshake error on the contribution link, so a fresh hosted upload and browser review remain unverified. In production, the public catalogue loaded, the Studio status endpoint alternated between HTTP 200 and 503, and the production Registry rejected `map_prop` as an unsupported kind.
- The exact Calyx Lantern GLB from #168 passed the dev Registry's `map_prop` validator. The Registry's disposable PostgreSQL and HTTP test also passed with that file, covering request, approval, activation, expiry and revocation for the existing sculpture slot. The local test uses fixture identities and storage metadata.

## Creator map

The portal's `/creators/map` page shows the Verdant Confluence lanes, Calyx Lantern, all 18 towers and both Nexuses. Select a point to see its reference GLB and the name, credit and license of the published community model. The Ekza Hub link opens its submission brief. The purple marker opens the existing 24-hour sculpture workflow.

The map also shows 19 asset groups across 941 authored placements. The five tree groups cover 113 trees. Click a group placement or choose a group from the list to highlight all its positions and open its brief. Each group uses one approved GLB, including when the shipped map has multiple cosmetic variants of its archetype. Calyx has its own instance brief.

Ekza Registry registers a `verdant.map.*` requirement for each selectable object. The author's self-contained GLB passes the existing `map-prop-glb-v1` checks. A Studio curator publishes the revision. An OMOBA project owner reviews and approves the exact rendition for its target, making it eligible for the model library. The project owner then selects **Use on the shared map** under **Games → Approved**. The project membership that grants these last two actions is managed through the Registry operator CLI.

The shared map configuration names the authored base (`geometryId: verdant-confluence-compact-v2`, `baseProfile: verdant_default`) and carries a revision number and selected overrides. `GET /v1/projects/omoba/map-visuals` returns the complete effective configuration. The backend checks the project owner's session, target compatibility, publication, exact approval and expected configuration revision before changing a selection. An owner can restore any target's built-in model. The revision changes on selection edits. Approval of a newer rendition leaves the selected, still-published rendition available. Revoked or unpublished models are filtered from each read, and a new approval after withdrawal needs a new explicit selection.

The 3D client assembles a presentation from the bundled authored base and the selected overrides. It refreshes the configuration every 30 seconds for matching Verdant sessions. It downloads immutable renditions from the active connection profile's Registry and verifies their length, SHA-256 and GLB structure. The game keys each selected model to the original instance and checks the footprint and pivot of solid structures before displaying it. Simulation owns collision, positions and combat parameters. The renderer uses built-in geometry when an override is absent or unusable. It restores built-in visuals after 90 seconds without a valid Registry response. The 2D game uses its existing sprites.

For group models the loader checks the brief's triangle budget, with up to 12 primitives and 24 nodes per model. The renderer fits a compatible model to each instance's original local bounds, keeps artist materials and reuses the loaded scene across the group. Terrain and the traversable bridge remain authored map geometry.

## Approved models and personal map drafts

The portal opens a model library for the selected point or asset group. The shared map model appears first. Earlier approved models remain available for the same target while their exact release is public and the OMOBA approval is in force. Each card shows its name, credit and license and can open the same 3D preview used by the market.

A creator can pick one model per target and keep those choices in a browser draft. The map highlights the selected targets. The JSON export uses `schemaVersion`, the game's `geometryId`, and a list of `requirementId` and `sha256` pairs. Each choice pins the exact model and a group choice covers all its authored placements.

The next step for custom matches is to import that document into a private lobby. Validate the map revision, target compatibility and current approval of every pinned model before the server selects the match's presentation preset. Give all clients the same preset and fall back to authored visuals for unavailable models. Save and share presets once the private lobby can preview the exact revisions. Positions, collisions and combat parameters stay with the authored map.

## Updating the map

Tower and Nexus positions and IDs come from `shared::map_creator::targets()`. The exporter finds asset groups declared in `shared::map_creator::GROUPS` in the shipped environment and foliage GLBs. It reads placement coordinates from the scene roots and marks solid props using the navigation data. After changing the map or its groups, run the exporter from this repository and commit the regenerated snapshot in the portal. Add matching Registry requirements when introducing target IDs.

```sh
cargo run -q -p shared --example export_verdant_creator_map > ../omoba-web/src/lib/verdant-creator-map.json
```

Roll out the Registry migration and Hub, then the portal and 3D client on the same contour. Verify a fresh hosted submission and both approvals in that contour before announcing the feature.
