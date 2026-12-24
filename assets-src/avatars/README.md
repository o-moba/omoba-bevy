# Crimson Warrior

Open `set01-warrior.blend` with Blender 5.0. Select the armature in the
Action Editor to inspect Idle, Walk, Run, Attack, Cast and Death. The source
keeps editable quad loops on the limbs and fingers. The game uses a
triangulated skin with a separate face material and a separately equipped
[Forge Sword](../weapons/README.md).

## Editing the mesh

Keep both material slots, UVMap, the integer `pattern` face attribute and
the rest armature. The pattern IDs index `meshes[0].extras.parts` in the
game model. Each vertex uses at most four bones. Only the three trailing
cape panels use the accessory chains. Both layers of each fold share the
same weights. Keep the hood opening stitched to the face perimeter.

Run the exporter from the repository root. It reads the unposed mesh
directly, triangulates it and splits vertices at UV and normal seams. It
reuses the current GLB's rig, textures, VRM terms and part names. Changes
to the rig or texture images require a separate asset update.

```sh
blender -b assets-src/avatars/set01-warrior.blend --python-exit-code 1 \
  -P scripts/export_warrior_model.py -- /tmp/warrior.glb
```

Review the candidate from the front, sides and back, including a run and
a sword swing. Replace `client/assets/avatars/set01-warrior.glb` with the
reviewed file and update its SHA-256 in `client/assets/config/asset_policy.json`.
Check that the edited source reproduces the game asset.

```sh
blender -b assets-src/avatars/set01-warrior.blend --python-exit-code 1 \
  -P scripts/export_warrior_model.py -- --check
python3 scripts/test_warrior_mesh.py
python3 scripts/validate_avatar_assets.py
python3 scripts/validate_candidate_assets.py
```

The native client binds the same skin for preview and match playback. The
Blender actions are for inspection. Both game clients read the compiled
[cape tracks](../animations/README.md#warrior-cape) alongside the shared
motion library.
