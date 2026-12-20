# Animated hero faces

The native client uses [Ekza Bevy SDK 0.10.0](https://github.com/ekza-space/ekza-bevy-sdk/tree/v0.10.0#animated-avatar-faces)
for every animated display. The SDK owns validation, rasterization and frame timing.
A loop changes only the local display material on a model with an `OMOBA_Face`
surface. It follows the head in Collection, the local lobby slot and the match.
Remote hero models with a face display use locally bundled expressions by
class. No player photos, animation files or choices are sent to other players.
Reduced motion holds each expression on its first frame.
The existing profile picture, uploaded photo and black finish remain available.

A profile without a saved face starts with Ember Wink. A saved choice takes
precedence. Home displays the favorite hero with the eligible saved skin
or the bundled default. The card portrait is independent. The [roster portraits](../client/assets/ui/hero-portraits/README.md)
use fixed expressions so players can recognize a hero before selection.

Open **Avatars → Face** to choose Ember Wink, Frost Giggle, Star Paws,
Love Rush, Mint Shades, Knockout or Power Nap. On desktop, **Import animation**
reads one local JSON file. A successful import replaces the previous imported
slot. The game keeps this slot and both photos in the regional preferences file.
An invalid import leaves the previous selection intact. A mobile build includes
the same bundled faces and uses the existing native photo picker.

## Hero preferences

The regional settings directory holds a versioned hero look map for the
active local profile or guest. It references stable hero IDs, eligible skin
slugs and existing face slots. It contains no image bytes. Selecting a face
in Collection changes the current hero. During a draft a face preview lasts
for the match unless the player chooses **Use for this hero**. Returning to
Home clears the temporary choice. The older regional face file remains the
fallback for heroes without a choice. Replacing a shared custom photo or
imported animation changes the content of that slot for all heroes using it.

## Creator workflow

1. Open `/creators/faces` on the Ekza-enabled player portal. Pick a starter,
   edit the frames and hold times, then download the JSON. Browser edits are
   in memory until downloaded. Preview the file in a desktop client.
2. Sign in on the player portal. Confirm rights to share the work and allow
   inclusion in OMOBA. Submit the loop and check **My submissions**.
3. The portal sends the document to the regional Account API with the existing
   session and CSRF checks. `POST /v1/me/face-submissions?permission=omoba-v1`
   revalidates the bytes using the SDK. Matching canonical files return the same
   receipt for that profile. Up to ten submissions may be pending or created
   within the last day, counted as a union. `GET /v1/me/face-submissions` gives
   the owner the last 50 statuses. The HTTP routes cannot approve or export.
4. A reviewer with database permissions uses the offline operator interface
   below. Only a reviewed export belongs in a client build. A receipt alone
   never changes the live catalog.

## Review and inclusion in a build

Use an isolated reviewer environment with the correct region's database
configured. Do not grant the public API role review rights. The review UI can
load the preview locally through **Import JSON**. Verify the content and
permission before deciding. Use the full ID and SHA-256 from the pending queue.

```sh
omoba-account-api faces pending
omoba-account-api faces preview "$ID" "$SHA256" > preview.face.json
# Choose one decision after review
omoba-account-api faces approve "$ID" "$SHA256"
# omoba-account-api faces reject "$ID" "$SHA256"

# Stage only approved content in a game checkout
python3 scripts/add_approved_face.py "$ID" "$SHA256"
cargo test --locked -p client --lib face
```

The script calls `faces export`, checks the digest and appends only SDK art
to [the built-in catalog](../client/assets/faces/defaults.json). Indexes are
saved locally. Never reorder or reuse slots. Keep the first seven copied to
the portal's `src/lib/face-defaults.json` for remixing. Check the catalog diff
and the model preview before shipping the next normal client build. To revert
a staged change before shipping, leave the new entry out of that build.

## Deployment boundary

Schema 15 adds the review table. Apply the Account API migration and the
updated role grants through the normal coordinated release procedure. The old
and new API binaries check exact schema versions. Keep the previous API and
database snapshot together for rollback. No client upgrade requires a live
review service. The portal route and submission endpoints follow the market's
Ekza flag. Local bundled playback works without a registry or an account.

## Local verification

- `make sdk-pin-check SDK_BRANCH=main`
- `cargo test --locked -p client --lib face`
- With a disposable test database, run
  `cargo test --locked -p omoba-account-api --test class_builds_postgres face_submission -- --ignored`.
- The frontend QA harness accepts `OMOBA_FACE_PICTURE_QA=1` and
  `OMOBA_FACE_LOOP_QA=1` together with `OMOBA_FRONTEND_QA_OUTPUT`.
  Use a temporary client config and a supported Set 01 avatar. The harness
  selects Ember Wink and verifies two distinct textures on the model.
