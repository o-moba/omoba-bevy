# Asset Attribution

## IP geolocation data

[IP Geolocation by DB-IP](https://db-ip.com) is used when an Account API is
configured with the [DB-IP Country Lite database](https://db-ip.com/db/lite.php).
DB-IP distributes the database under
[Creative Commons Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/).

Assets bundled in this repository and their licenses. See [LICENSING.md](LICENSING.md)
for the source/content boundary; existing specific asset notices take precedence.

## UI typography

Inter is bundled unmodified in `client/assets/ui/Inter.ttf` under the SIL Open
Font License 1.1. Copyright 2020 The Inter Project Authors
(https://github.com/rsms/inter). The complete copyright/license notice is in
`client/assets/ui/OFL-Inter.txt`; source URL and SHA-256 are in that directory's
README. The native package includes these files alongside the font.

## Verdant Crown UI (fonts, icons, frames)

Installed from the Omoba UI design handoff into `client/assets/ui/verdant/`
(`manifest.json` there lists every file with its source and licence):

- Fonts, SIL Open Font License 1.1 (no Reserved Font Names; static
  instances/subsets keep their names): Cinzel (The Cinzel Project Authors), Inter (The
  Inter Project Authors), Barlow Condensed (The Barlow Project Authors), Noto
  Serif SC (Google Inc.; subset to the zh-Hans dictionaries). Licence texts:
  `client/assets/ui/verdant/fonts/OFL-*.txt`.
- Icons (`icons/`): game-icons.net icons by Delapouite, Lorc, Sbed and
  Zeromancer under CC BY 3.0 (Zeromancer's CC0), and Lucide icons under ISC
  (Feather-derived ones MIT). Per-icon credits and the Lucide licence text:
  `client/assets/ui/verdant/icons/LICENSES.md`. The game shows the credit
  line in Settings: "Icons made by Delapouite, Lorc, Sbed, Zeromancer from
  https://game-icons.net, CC BY 3.0."
- Frames, sprites and menu backgrounds: original Omoba UI art (backgrounds
  are in-game renders), CC-BY-4.0 like the other Verdant art.

## Original Omoba 2D assets

The portraits in `client/assets/ui/bot-profiles/` were generated for Open Moba
using OpenAI ImageGen and Higgsfield. The release assets, exact prompts and
permission scope are documented in the [bot portrait notice](client/assets/ui/bot-profiles/README.md).

The terrain/prop atlases in `client/assets/world2d/` were generated specifically
for Omoba on 2026-07-27 through the Higgsfield MCP with Recraft V4.1, then
processed deterministically into checked-in atlases. No third-party game art
or commercial-game reference was used. The project dedicates the resulting
assets to CC0-1.0. Exact prompts, job/media identifiers, costs, source hashes,
and build records are retained in
`.agent/tasks/TASK-FULL-2D-WORLD/raw/higgsfield/`; the shipped declaration is
`client/assets/world2d/LICENSE.md`.

## Avatars / 3D models

### Paco (`client/assets/downloaded/paco.glb`)

- **Avatar:** Paco (Avatar 211)
- **Collection:** 100Avatars R3
- **Author / creator:** ToxSam (100 Avatars project)
- **Source gallery:** https://www.opensourceavatars.com/en/avatar/60176f95-a780-4e09-85ca-545314182146
- **Original model file:** https://arweave.net/0i-EEnHlcq1EZ1-sMi8DTZhesqGLqtf30WuCknfTHjA (`211_Paco.vrm`)
- **Original format:** VRM 0.x (glTF 2.0 binary)
- **License:** CC0 1.0 (public domain dedication) — no attribution legally required; credited here as good practice.
- **Modification:** none to the model data. The `.vrm` was staged as `.glb`
  (byte-identical glTF 2.0 binary container) via `scripts/convert_vrm_to_glb.py`
  so Bevy's standard glTF loader selects it by file extension. The VRM-specific
  extensions (`VRM`, spring bones, blendshapes) are `extensionsUsed`-only and are
  ignored by the loader.

To re-fetch and re-stage the asset:

```sh
python3 scripts/convert_vrm_to_glb.py \
    https://arweave.net/0i-EEnHlcq1EZ1-sMi8DTZhesqGLqtf30WuCknfTHjA \
    client/assets/downloaded/paco.glb
```

## Current native candidate assets — 0.18.0-rc.2

This candidate's original roster is recorded in `client/assets/avatars/manifest.json`
(15 imported avatars) and `client/assets/bosses/manifest.json` (King Mutatio). These retain
creator, collection, source URL and declared CC0 metadata. The reviewed model
hashes and embedded-license expectations are in
`client/assets/config/asset_policy.json`; `scripts/validate_candidate_assets.py`
checks those bytes and metadata in the actual package. This inventory check
is not a substitute for resolving any newly discovered rights information.

El Bueno, Mimic Slime Classic/Water and Wendigo Hollow are **excluded** from
this candidate, including the associated previews. The old CC0 collection
labels were insufficient in light of conflicting embedded/linked permissions;
the historical evidence remains in
`docs/progress/2026-09-05-distribution-review.md`. No license metadata was
rewritten to permit their use. The earlier Paco example above describes an
optional historical import and is not part of the candidate inventory.

Both faction minions and the affected guardian now use original project-authored
geometry/materials and motion from `client/src/creatures3d.rs`.

## OMOBA Set 01 avatars

The 17 class avatars and their portraits use Wotori's original OMOBA
character designs and were made with Codex and Blender. Cherry is a separate
practice avatar built for OMOBA from the original `cherry-turnaround.png`.
Its source export credits `OMOBA local asset build` and uses a 19-bone rig.
The class avatars share a 52-bone humanoid mapping. The
`set01-*.glb` files under `client/assets/avatars/` derive from the Set 01 v2 exports. They
retain the original humanoid joints and personal-avatar face material.
Crimson Warrior has revised geometry, fabric and metal finishes, and a new roster portrait.
The [editable Warrior model](assets-src/avatars/set01-warrior.blend) uses
the same terms as the avatar and adds 12 cape joints. The
[cape tracks](client/assets/animations/warrior-cape-v1.json) use the timing
of the shared motion library. Rebuild them with
`python3 scripts/bake_warrior_cape.py` after changing those motions.
The [Forge Sword](assets-src/weapons/README.md)
remains a separately equipped prop.
The game supplies its shared motion library, so the distributed files omit
the studio animation clips. The JPG portraits come from the corresponding
512 × 512 Blender renders. `asset_policy.json` pins the distributed model
hashes and records the original author and license.

The models retain the embedded [VRM Public License 1.0](https://vrm.dev/licenses/1.0/)
URL and their original `allowModification` setting. The class avatars
specify `onlyAuthor`. Cherry leaves the optional avatar permission field
at its VRM 1.0 default of `onlyAuthor`. This
notice records the source and embedded terms for Set 01. The legacy avatar
and project code licenses apply to their respective assets.

## Original Verdant Confluence environment

`client/assets/verdant/` is derived from the project-authored Blender source in
`art/verdant-confluence/`. No external mesh or texture was used for this scene.
See `art/verdant-confluence/PROVENANCE.md` and the runtime `manifest.json` for
source hashes, derivation details, normalized walk surfaces and output hashes.
The original Verdant visual assets are licensed under CC-BY-4.0; credit Open Moba
contributors and preserve supplied individual credits. Its source scripts and
configuration remain MPL-2.0. This does not relicense imported avatars or CC0 art.
The runtime step preserves the source and is reproducible with
`python3 scripts/stage_verdant.py`.

[Calyx Lantern](client/assets/map-props/calyx-lantern.provenance.json) is
credited to **EazyHood** and licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The provenance record documents assistance from OpenAI Codex and identifies the Blender generator.

## Retargeted actor animations

Retained imported models include Quaternius Universal Animation Library clips,
credited as CC0 in `assets-src/animations/README.md`, which records source links,
clip names and retargeting. The same CC0 library supplies the engine-owned
`client/assets/animations/humanoid-motion-v1.json`, including the distinct
`Sprint_Loop` running motion. Its source hashes and adaptations are recorded in
the asset and animation README. The native package includes that attribution record.

The skill motions of that library are Open Moba edits of the same CC0 clips:
pose keys picked, retimed, mirrored, turned or lifted by
`scripts/export_humanoid_motion.py` from the rows of
`assets-src/animations/derived-motions.json`. Each exported clip names its
source clips in `source_clip`. No further animation source and no further
licence is involved.

## Starter reaction artwork — 0.19.0-rc.7

The original AI-assisted starter reaction atlas introduced in rc.7 is recorded
separately in `client/assets/reactions/PROVENANCE.md`, with a CC0 dedication of the
project's rights in `client/assets/reactions/LICENSE.md`. It contains no imported
game characters and does not relicense any third-party cosmetic pack.

## CJK interface font — 0.19.0-rc.6

`client/assets/ui/NotoSansCJKsc-Regular.otf` is the unmodified Noto Sans CJK SC
Regular font from the official Sans2.004 release, © 2014–2021 Adobe. It is
distributed under the SIL Open Font License 1.1. The complete license is in
`client/assets/ui/NotoSansCJK-OFL.txt`; version, official source links and the
SHA-256 are recorded in `client/assets/ui/NotoSansCJK-SOURCE.md`. Preserve both
notices when packaging the font. This covers CJK player names alongside the
existing Inter font for Latin and Cyrillic interface text.

## Music and sound — 0.19.0-rc.8

The CC0 audio pack in `client/assets/audio/` includes **Exploration Theme** by
Cleyton Kauffman (https://opengameart.org/content/exploration-theme), two adapted
foley clips from **Kenney RPG Audio** (https://kenney.nl/assets/rpg-audio), and
fourteen original synthesized cues. Courtesy music credit: Cleyton Kauffman —
https://soundcloud.com/cleytonkauffman . Asset licenses, unmodified source notices,
download/member/output hashes and adaptations are recorded in that directory.
The original synthesis builder and game code remain MPL-2.0; the project's rights
in the generated clips are dedicated under CC0-1.0 as described in its LICENSE.md.
