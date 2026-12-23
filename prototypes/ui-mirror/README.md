# OMOBA UI mirror

Open [index.html](index.html) from a checkout. No server, install or account is required. Choose **Screens** to search by name, route, native enum or Rust file. Use the arrow controls to step through the index. Share the fragment, for example `#favorite`, with the file or the revision. A link to HTML on the GitHub code page shows its source.

This is the working design for a landscape phone. The static HTML runs independently of the game. The target canvas is 791⅓ × 360 logical units, based on an English Android 0.49.0 beta session at 2374 × 1080 with 3× scaling. A desktop browser scales that same canvas. Its outer review tools are separate from the player interface. Use Expand in landscape. Escape closes the comparison, modal or expanded view. Reset restores the initial example, keeping loaded comparison images.

## Flow map

Choose **Flow map** in the header to explore the main journeys. Each row follows one task. Select a numbered step to replay all the preceding button actions from fresh local data. This replaces the current sample selections. Loaded comparison images stay available. Use the arrows under the frame to step through the path. Click an in-game control or the × beside the step count to explore freely.

Use a single screen link such as [Scoreboard](index.html#scoreboard) for the view in isolation. Use [Practice → Mage → Scoreboard](index.html#flow/practice-score/4) when the incoming state matters. Close the score and you should return to practice as Mage. Try [a filtered favorite](index.html#flow/favorite/3), [the party countdown](index.html#flow/party/6) or [a shop purchase](index.html#flow/shop/3). The flow map covers representative paths. **Screens** also contains isolated fixtures, native capture gaps and less common states.

To locate a screen in the checkout, follow the [HTML-first UI skill](../../.agents/skills/omoba-ui-html-first/SKILL.md) or search from the repository root. The output includes the renderer, native source, known control names and matching paths.

```sh
python3 prototypes/ui-mirror/sync.py --find '#scoreboard'
python3 prototypes/ui-mirror/sync.py --find PracticeRoster
```

## Walkthrough

| Start | Try | What to check |
| --- | --- | --- |
| [Favorite hero](index.html#favorite) | Inspect Mage, open Arc Bolt, select Support, Show all, then the star | Filtering preserves the current hero. The star saves the choice for this session. |
| [Practice](index.html#offline-hero-picker) | Switch to the overview, select the last hero, press the side Play button | All 17 portraits fit in the overview. The labelled layout shows eight complete cards. |
| [Appearance](index.html#collection) | Try the portrait, hero, Studio, weapon and face tabs | A profile portrait never changes the playable class. |
| [Home](index.html#home) | Choose a mode above Play, or open the profile, party, help and menu | Shard Causeway uses a three-hero pool. Ranked leads to a draft with taken choices. |
| [Party](index.html#party-stage-three) | Fill the party, enter the draft, lock, advance the countdown and load | The mock advances on tap so each intermediate state can be inspected. |
| [Match](index.html#offline-practice) | Tap the ribbon, skills, shop, chat and menu | Compare [5v5](index.html#scoreboard) and [3v3](index.html#shard-score). Inspect gold without hiding the last row. |
| [History](index.html#career-history) | Open a match, inspect both teams and return to profile | A result does not require a live account. |
| [First launch](index.html#boot) | Step through region, consent and home | All account, purchase and document examples are local. No credentials, service requests or real approvals are used. |

## HTML first, Bevy second

1. Find the route and native source below the frame. Review [the worklist](TODO.md). For a visual or interaction change, edit and exercise the HTML state first. Include the important failure, selected, loading, empty and return paths for the change. Use the same route when comparing revisions.
2. Use **Locate Bevy controls** where available. Buttons highlight the corresponding HTML element. Each `data-bevy` attribute references a string in the associated Rust module. These are anchors for the developer, not a generated Bevy layout.
3. Review the proposed layout, then implement it in the named Bevy module. Preserve real input, safe areas, localisation, accessibility, entitlement checks and server authority. Keep native gameplay and responsive sizing in Rust.
4. Capture the affected native state in the same language, aspect ratio and scenario. **Load Bevy capture** attaches a local screenshot to the current route. Switch HTML / Bevy / Overlay and drag the opacity slider. Images keep their aspect ratio. Match the fixtures manually before judging alignment. Attachments stay in the current tab. Never commit private screenshots.
5. Check the corresponding TODO acceptance criteria. Record a native comparison in `PARITY` in [sync.py](sync.py) with build, viewport, evidence reference and remaining differences. Refresh generated data. Include the HTML fragment and any accepted deviation in the pull request. Keep the task open until the client has been verified.

## Coverage and checks

[The native map](../../scripts/ui_screen_map.json) owns the harness IDs and capture metadata. **Mapped** means the harness lists the frame. **Gap** means native evidence is missing from that harness. **Additional** marks a design state outside the map. Multiple routes can intentionally return to the same surface, for example after closing help. A mapped route alone says nothing about pixel parity. An Android screenshot from a different build may also exist for a harness gap.

The initial inventory contains 64 mapped frames, 13 named gaps and 43 additional states. The prototype tracks all 10 `AppScreen` variants. It also checks `ModalId`, `SettingsTab`, `CareerModal`, `CollectionFilter` and the draft `PickerTab`. New UI outside those enums and the map must be added explicitly. This inventory covers screen families and selected transitions. It cannot enumerate every live combination of text, assets, timers, connection faults, devices or permissions.

Run from the repository root after each update.

```sh
python3 scripts/capture_ui_audit.py --check
python3 prototypes/ui-mirror/sync.py
python3 scripts/test_ui_mirror.py
```

Edit [flows.json](flows.json) when a navigation path changes. Keep the flow ID stable. The first step contains only its entry route. Each subsequent step starts with the expected route followed by the `data-do` actions to reach that state from the previous step. For instance, `["scoreboard", "go/scoreboard"]` opens the score, and `["offline-practice", "closeScore"]` checks its return path. The same route may occur more than once. Use one-based `labels` to name meaningful changes within it. Refresh the generated browser data after edits.

When the native map or hero/item catalogue changes, update `GROUPS`, `EXTRAS`, `ENUMS`, `CONTROLS` and the relevant renderer as needed. Review `copy.json` for short English taglines and sample avatars. Run `python3 prototypes/ui-mirror/sync.py --write` and inspect the changes to `screens.js` and `catalog.js`. The normal Python tooling tests check for stale files and missing native modules, node names and artwork. They do not perform visual approval.

Optional browser verification uses an existing Playwright installation and Chromium. Set `CHROMIUM_PATH` only when the executable is outside Playwright's default location. The browser test visits every screen, checks geometry and targets, replays each flow through enabled controls and verifies the expected route after each step. It accepts a standalone HTML file as its last argument.

```sh
node prototypes/ui-mirror/verify.cjs
python3 prototypes/ui-mirror/export.py /tmp/omoba-ui.html
node prototypes/ui-mirror/verify.cjs /tmp/omoba-ui.html
```

The exporter can include private comparison images with `--captures /path/to/local/screenshots`. Name each file after the route, such as `favorite.webp` or `scoreboard.png`. Anyone receiving that HTML can extract the embedded images. Omit the flag for public distribution.

## What is simulated

The reference uses stills, a schematic battlefield, short copy and sample account and match data. Movement, combat, server matchmaking, networking, authentication, billing and the 3D preview are represented by UI states. Party rotation is a pose example. Weapon, clip and face choices change the selection display. They do not generate a new model. Settings demonstrate control state. The English copy remains in place when previewing language selection. Design controls such as Advance queue and Show result are for inspection only.

The target branch initially contains an older hero picker than the Android reference. The separate favorite action and larger preview are intentional design targets. When porting, reconcile the newer picker with the integration branch before changing any native behavior.

## Files and credits

- `concept.js` and `ui.css` contain the picker, profile portraits, home and score. `panels.js` covers shell and account screens. `match.js` covers party, draft, loading, HUD and results. `flow-map.js` handles replay. `mirror.js` and `mirror.css` provide the navigator, comparison tools and additional styles.
- `art/` contains stills of the [bundled OMOBA Set 01 models](../../client/assets/avatars/manifest.json) by Wotori under VRM Public License 1.0, rendered with the bundled expressions and a Quaternius CC0 idle pose. The portraits are from [the game's hero picker](https://github.com/o-moba/omoba-bevy/tree/32997d0685ae34ffc7ceaa7b1f8844c078a57f53/client/assets/ui/hero-portraits). Eight reduced profile thumbnails are from Polygonal-Mind's 100Avatars R3, CC0.
- The four reduced 512-pixel ability atlases retain the [source artwork and generation record](../../client/assets/ui/skills/manifest.json). Verdant art and ability illustrations by Open Moba contributors are used under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Shared backgrounds, icons and fonts load from the existing client assets. See [licence notices](licenses.txt) and [project licensing](../../LICENSING.md).
- Interaction references include [compact role filters at 0:50](https://www.youtube.com/watch?v=YR_6FNmgMk4&t=50s) and [hero staging at 2:11](https://www.youtube.com/watch?v=YR_6FNmgMk4&t=131s). The artwork in this prototype comes from the game and the credited libraries.
