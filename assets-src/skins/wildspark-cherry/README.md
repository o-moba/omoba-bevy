# Cherry for Wildspark

Cherry v2 is an optional Ekza avatar skin for Wildspark. The default remains
`set01-wildspark`. This skin does not equip a weapon, change firing modes or
grant a new class. The [weapon sets](../wildspark-sets/README.md) are separate.

## Studio submission

Use the original Set 01 `cherry-v2.vrm` and `cherry-portrait-v2.png` as the
source and cover. Keep the original attribution and embedded terms described
in [ATTRIBUTION.md](../../../ATTRIBUTION.md#omoba-set-01-avatars). The packaged
`set01-cherry.glb` is a separate practice export and does not authorize a skin.
The source and cover digests are pinned in
[prepare_cherry_skin.py](../../../scripts/prepare_cherry_skin.py).

Follow the [Studio process](../../../docs/ekza-production-avatars.md) for this
single submission. Verify the OMOBA desktop/humanoid-glb-v1 rendition against
[rendition.sha256](rendition.sha256) before game approval. The binding is
based on the reviewed GLB bytes across registries. A different export requires
review and a binding update before approval, since unbound Studio avatars are
general-purpose cosmetics. No Studio ID is assigned in this repository.

In a market with Ekza enabled, connect the avatar library, select Wildspark,
then choose Cherry in the Studio collection or the match loadout. The client
checks the current catalogue and access, and the server independently admits
the registry slug. Neither character names nor a local copy confer access.

## Local SDK rehearsal

With the source folder in `CHERRY_DIR` and a fresh output path in `PACK`:

```sh
python3 scripts/prepare_cherry_skin.py "$CHERRY_DIR/cherry-v2.vrm" \
  "$CHERRY_DIR/cherry-portrait-v2.png" "$PACK"
python3 scripts/sdk_avatar_pack.py launch --pack "$PACK" \
  --client-bin "$CARGO_TARGET_DIR/debug/client" \
  --server-bin "$CARGO_TARGET_DIR/debug/server"
```

The pack contains a loopback-only fixture identity. Never upload its catalogue
or derived GLB as a Studio source. The native SDK QA harness accepts the pack's
`pack.json` via `OMOBA_SDK_PACK_QA_MANIFEST` with `OMOBA_SDK_PACK_QA_OUTPUT`
set to a capture directory and both processes using the same local registry.
The Cherry test uses Wildspark and the stock repeater. Verify the installed
model URL, class, attachment and motion in `qa-summary.json`. The QA join is
scripted and does not verify a signed-in Studio account.
