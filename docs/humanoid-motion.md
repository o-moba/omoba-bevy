# Shared humanoid motion and VRM compatibility

Status: implemented engine-side skeletal capability in 0.21.0-rc.5. External Studio profile migration is a separate rollout.

## Decision

A skin supplies geometry, skinning, humanoid bone indices and a rest pose. The engine supplies movement and action motions. One shared CC0 library contains Idle, Walk, Run, Attack, Cast and Death. Normal hero movement selects Run, sourced from Quaternius `Sprint_Loop`; Walk is retained for a future explicit debuff policy. Movement speed, navigation and server combat rules are unchanged.

The Dawnweaver / Wildspark pilot extends that library with six named skill
motions. `config/skills.skillfx` selects them by skill ID in the accepted
recipe; Q/W/E/R are input slots. Runtime retargeting caches every named motion
and instances play independently. Dawn Ray preparation/release follows its
replicated warning/beam, with cancellation and death priority. See
[combat cosmetics](combat-cosmetics.md#class-visual-identity-presentation-v2-0440-candidate)
for the current contract; the pilot itself is described
[further down that page](combat-cosmetics.md#skill-presentation-pilot).

## Skill motion vocabulary

The library holds 57 motions: the six base states, seven further full-rate
clips, four dagger edits and 40 pose-key motions for the class skill kits
(blade, fist, leap, two-handed, gun and caster families plus five windup
holds). The 40 come from one exporter table,
`assets-src/animations/derived-motions.json`: each key names a source clip and
a phase of the checked-in CC0 library, and a row may mirror keys, bake one
whole-body turn, lift the hips or close a decimated loop. No pose is drawn by
hand and no new source asset or licence is involved. Every derived clip keeps
hips X/Z at zero, so a leap, roll or lunge plays in place while the server
alone moves the hero.

A top-level `contacts` map gives, for every action clip, the seconds from the
clip start to its contact pose (the strike fully extended, the gesture fully
formed). `SharedHumanoidMotion::contact` exposes it; the client parses the
library once per process. Presentation code uses the value to keep a strike on
screen within a short time of the authoritative event; no gameplay waits for
it.

The source library has no kick, bow draw, shield raise, whip or chain swing
and no two-handed great-weapon swing. `flying_knee`, `aim_loose_r` and
`two_hand_push` are stand-ins for a kick, a bow release and a shield bash and
must be described as such. Rows marked `approx` join poses that were never
authored as one movement; a skill may use them only after a look on two rigs.
The table, its fields and the full clip list are in
[the animation source README](../assets-src/animations/README.md).

Which clip a skill plays, at what `rate`, from which `start`, with which windup
pose and with which clip on a recast is data of its row in
`config/skills.skillfx`; basic attacks read the 17 basic rows, and no motion
table is left in code. A windup is held while the hero's own telegraph exists
(four phases: `instant`, `warn_fire`, `fuse`, `parry`). For a clip released on
the cast edge the shipped data keeps `(contact - start * duration) / rate` at
or below 0.15 s, so the strike is on screen within that time of the accepted
cast. Nothing in the game waits for a clip: the server has already resolved
the action when the clip starts. `interact`, `pistol_reload` and `roll` were
retired from the library with this pass; the derived clips that sample those
sources are unaffected. `pistol_aim` is kept and unused.

```mermaid
flowchart LR
    A[Verified VRM skin] --> B[Validated humanoid rig]
    C[Shared motion library] --> D[Rest-pose retargeting]
    B --> D
    D --> E[Cached runtime clips]
    E --> F[Instance animation player]
    G[Local movement or remote snapshots] --> F
```

`passport::humanoid` parses VRM0/VRM1 metadata into one typed rig. The client retains source metadata during normal glTF loading. `HumanoidRuntimeLibrary` generates clips in memory and caches them by actual model asset identity. Original model files, approved hashes and download bytes are not rewritten. Target bone entities are resolved using skin node indices and inverse-bind asset identity, not names. An instance-specific `AnimatedBy` link prevents another hero from receiving its animation.

Motion consists of semantic bone world-rotation deltas relative to the source T-pose, plus hips displacement. The engine converts those deltas through each target's rest hierarchy, accounting for facing, proportions, rotated intermediary nodes and uniform ancestor scale. Limb translations are preserved. Locomotion remains in place: animation never drives the authoritative player root. Missing optional bones are handled through world-pose recovery.

VRM models with no embedded animation receive a runtime animation player and bone targets. Existing embedded GLB models without supported VRM metadata retain their legacy path. Such uninstalled legacy models cannot be certified as running until inspected; the procedural Cube remains an explicit non-humanoid debug fallback. The 2D roster already selects its separate Run sprite sequences.

## Supported skeletal input

- Self-contained glTF 2 binary container, staged as `.glb`; VRM0 `VRM` or VRM1 `VRMC_vrm` humanoid metadata.
- At most 50 MiB, 4 MiB JSON and 4096 nodes; valid acyclic single-parent hierarchy and unique humanoid assignments.
- Required anatomical bones present with valid references and supported parent relations. VRM1 optional chest/neck and versioned thumb naming are normalized by the adapter.
- Required extensions are limited to the verified `KHR_materials_unlit` and `KHR_texture_transform` subset. Required VRM/MToon/spring/constraint/compression extensions are rejected explicitly; optional VRM metadata is supported. The engine never strips a required-extension declaration.
- TRS transforms, finite normalized rotations and positive scales. Humanoid bones and all their ancestors need uniform scale (within 1e-5), because the retargeter composes one scale per node along those chains. Other nodes (hair, accessories, helper leaves) are never retargeted and keep their authored transform, so exporter roundoff such as `[0.99975, 1, 0.99968]` on a bag strap is accepted. Matrix nodes, zero/negative scales anywhere and non-uniform scales on that load-bearing chain are rejected with an explicit compatibility error.
- The renderer uses Scene0. Every mapped humanoid bone must occur in skins instantiated by that scene. Unweighted humanoid-only nodes, separate rigid attachments and ambiguous repeated skin instances require a future node-index loader adapter.

This is a defined skinned-humanoid subset, not a promise that every file with a `.vrm` suffix works. Full MToon rendering, facial expressions, spring bones, look-at and VRM constraints are separate capabilities. Hair, tails and wings outside the humanoid map keep their existing pose. Same-handle editor hot reload is not an asset revision mechanism: replace immutable model handles for new revisions.

## Local model validation and import

Validate the unchanged input before staging:

```sh
cargo run --offline -p omoba-passport --bin validate-runtime-vrm -- /path/to/skin.vrm
python3 scripts/convert_vrm_to_glb.py /path/to/skin.vrm /path/to/local/assets/avatars/my-skin.glb
```

The validator reports version and rig size or a concrete compatibility error. The conversion tool copies a valid VRM 0.x GLB container to a `.glb` path without baking animation; a VRM 1.0 model is turned to rest facing -Z first. Add that local model to an operator-controlled avatar manifest using the existing `OMOBA_AVATAR_MANIFEST` flow for both client and server. Runtime compatibility alone never grants project approval, ownership or a paid-avatar ticket. A file-picker or arbitrary untrusted URL import is not part of this change.

The opt-in native audit accepts a separate asset directory containing `clipless-vrm0.glb` and `clipless-vrm1.glb`. It loads actual meshes through Bevy and the same player animation systems; these fixtures are not Studio ownership evidence.

## Classic identity boundary

Humanoid runtime compatibility is independent of the game-owned
[Classic hero design policy](hero-designs.md). Classic skins must retain the
canonical hero's approved base and binding. The companion authoring exporter
explicitly blocks unassigned classes; it does not implement new native admission
or revoke existing avatar approvals. Engine retargeting is not art approval.

## Studio/SDK contract

The published `humanoid-glb-v1` contract still requires its existing five embedded clips. The hosted rendition builder (`scripts/ekza_build_rendition.py` → `retarget_animations.retarget_avatar`) bakes them from VRM 0.x and VRM 1.0 sources. For VRM 1.0 it reads the `VRMC_vrm` humanBones object, drives `thumbMetacarpal/thumbProximal/thumbDistal` from the same source bones as the VRM 0.x `thumbProximal/thumbIntermediate/thumbDistal` (as `retarget.rs::source_semantic` does), and turns the scene roots 180° about Y so the rendition rests facing -Z like every VRM 0.x avatar the game renders (shared helper `retarget_animations.normalize_vrm1_rest_facing`, recorded as `asset.extras.omoba_rest_yaw180`; a re-bake does not turn it again). In the derived GLB, the five game names are reserved for baked clips. A colliding source name such as `walk` becomes `authored_walk`, with suffixes `_2`, `_3` as needed. Indices and source animation tracks stay intact. The uploaded VRM retains the original names. The local import (`convert_vrm_to_glb.py`) applies the same turn to VRM 1.0 and copies VRM 0.x byte for byte. If the runtime rig rejects a VRM-tagged model, the match client uses its embedded clips (the legacy path), as the avatar preview and party stage already did, instead of leaving it static. `validate_humanoid_profile`, checksum validation, immutable rendition identity and server admission remain intact. Approved SDK avatars with VRM metadata gain runtime Run after their normal verified load.

The [game contract](game-contract.md) publishes, per hero, every slot where the game plays a library motion, its default and the rules a creator's own clip for that slot must pass; character packages that carry those clips (`asset.extras.ekza_package_v1`) are played by the engine from work package C3 on.

To deliver clipless VRM directly through Studio, publish a versioned runtime-humanoid profile, align registry validation/rendition output, opt the SDK selector and server approval checks into that profile, and run a real cross-application rehearsal. Do not silently broaden an existing approval or rename a raw skin into a supposedly approved rendition. No registry, SDK dependency, deployment or external catalogue was changed here.

## Reproducible motion data and evidence

`python3 scripts/export_humanoid_motion.py --check` verifies the committed shared asset against existing CC0 inputs and the derived-motion table. The source and buffer hashes, attribution and clip mapping are recorded in the JSON and animation README. `Sprint_Loop` has a 0.667-second cycle; Walk is a different 1.333-second motion. Loop endpoints are closed and net locomotion root drift removed.

The task evidence includes deterministic conversion tests, numeric audits of all 15 shipped rigs, real ECS instance isolation and replacement tests, parser rejection cases, and a native audit that records changing leg rotations/hips translations alongside screenshots. Native scripted scenes are labeled fixtures, not a multiplayer or physical-device playtest.

## Specification references

- [VRM1 humanoid bone requirements](https://github.com/vrm-c/vrm-specification/blob/master/specification/VRMC_vrm-1.0/humanoid.md)
- [VRM rest-pose conversion guidance](https://github.com/vrm-c/vrm-specification/blob/master/specification/VRMC_vrm_animation-1.0/how_to_transform_human_pose.md)
- [VRM Animation specification](https://github.com/vrm-c/vrm-specification/tree/master/specification/VRMC_vrm_animation-1.0)

The engine's versioned shared JSON is an internal motion asset; it does not claim `.vrma` import support. A future VRMA adapter can feed the same normalized rig and motion layers.
