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

## Scope of this pilot

Reuse the existing submission, review, hosted GLB and download paths. Pin an approved rendition to the authored `environment.glb:lantern / 0001` instance on Verdant Confluence. The existing 24-hour sculpture slot serves a separate purpose; this pilot needs a binding and an update lifecycle for a fixed map decoration.

## Pilot checks

- [ ] Repeat a fresh upload and both reviews in the dev Hub, preserving Calyx Lantern's credit, license and provenance.
- [ ] Apply the approved rendition to the authored lantern instance in a running local match.
- [ ] Approve a second revision and verify that the client applies it without a restart or a new GLB commit.
- [ ] Verify the authored fallback when a revision cannot load or is withdrawn. Confirm that collision and gameplay match the baseline.
