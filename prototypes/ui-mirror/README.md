# OMOBA UI mirror

Open [index.html](index.html) from a checkout. No server, install or account is required. Choose **Screens** to search by name, route, native enum or Rust file. Use the arrow controls to step through the index. Share the fragment, for example `#favorite`, with the file or the revision. A link to HTML on the GitHub code page shows its source.

This is the working design for a landscape phone. The static HTML runs independently of the game. The target canvas is 791⅓ × 360 logical units, based on an English Android 0.49.0 beta session at 2374 × 1080 with 3× scaling. A desktop browser scales that same canvas. Its outer review tools are separate from the player interface. Use Expand in landscape. Escape closes the comparison, modal or expanded view. Reset restores the initial example, keeping loaded comparison images.

## Terrace review

Open **Screens** and choose **With Bevy frame** in an export with captures. **Before** displays a prior reference, **HTML** runs the clickable design, **Bevy** shows the recorded native frame and **Overlay** blends it with the design. The indicator under each screen describes the sample, including offline and simulated data. The review keeps screen IDs stable even when the native platform shows a different set of controls.

All 123 routes have at least one control, surface or visual anchor in the client. The index checks the native name and module. The browser check opens every route, resolves its selectors and exercises the flows. These checks catch renamed controls and layout drift. Use a matching capture to assess alignment, real input and conditional actions.

The palette lives in [terrace.json](../../client/ui/tokens/terrace.json). The client build overlays those colors on the original kit. The mirror generates [palette.css](palette.css) from the same values. Keep the kit handoff unchanged. Edit [terrace.css](terrace.css) for panel and action states, then check the resulting layout in HTML. To refresh the shell without rebuilding portraits and combat art, run the following from the repository root.

```sh
python3 prototypes/ui-mirror/sync.py --write
node prototypes/ui-mirror/verify.cjs
node prototypes/ui-mirror/bake-skin.cjs --shell
```

The shared frames are 2× nine-slices. Labels remain live in Bevy. Changes to the other art layers use the full bake command below. Verify the native client and add comparison notes to the affected routes.

## Art direction review

Open [Home](index.html#home), [Heroes](index.html#favorite) or [HUD](index.html#hud). The three tabs use the existing actions and route IDs. These views have native counterparts in the 0.50.0 art preview. The mirror shows the landscape phone design. Bevy also lays out the controls for wider windows and taller tablets.

- On Home, choose **Heroes**, select Mage and tap the small star. The profile portrait, favorite hero and appearance are separate choices. Try **Play** to carry the hero into practice.
- **Game models** switches the illustration and model still in place, keeping the current screen mounted. The toggle is available for Warrior and Mage. The other fifteen heroes use their existing poses. It never changes the selection, wields a weapon or equips a skin.
- In Heroes, check both grid densities, a role filter and the last row. Inspect a spell, switch roles, then return to your pick. The roster uses the same models in both illustration modes.
- The HUD opens on a staged lane encounter. Tap the joystick, targets, spells, shop, score and menu. Dash and Haste show brief local feedback. Spell costs use the first rank from the shared catalogue. The scene, aiming, health, ranks and timing are illustrative. No simulation is running.

### Updating the shared art

Change and click through the HTML first. After review, regenerate the art layers from the repository root with the same Playwright and Chromium used for verification.

```sh
node prototypes/ui-mirror/bake-skin.cjs
```

Set `CHROMIUM_PATH` if using a system browser. Commit the corresponding changes under `client/assets/ui/terrace`. The exporter copies the three stage illustrations and isolates individual CSS and SVG elements. Images contain no labels, hit areas or live data. The order of heroes and glyphs must agree with `client/src/ui/terrace.rs`. The frame and figure use separate layers so a short row can fill the width without stretching the character.

- Home and Heroes use the Warrior and Mage illustrations in the default appearance. Inspecting them reveals the live model. The other heroes and customized appearances use live models. See `frontend/stage_art.rs` and `team/practice_picker.rs` in `client/src`.
- The Warrior still in `art/m_warrior.webp` comes from the live Bevy preview, with its stage lighting already applied. For a refresh, use a local QA client on Home with the default Warrior. At 1352 × 878, send the following commands to the [creator loop](../../client/src/qa/creator_loop_qa.rs) after the model loads. Wait for a captured result and check the yaw is near π. Trim transparent padding and encode as WebP. Keep the menu and account out of the art. The HTML is a still comparison. Check the full turn in Bevy.

  ```jsonl
  {"op":"preview_drag","x":676,"y":411,"dx":18}
  {"op":"preview_drag","x":676,"y":411,"dx":-18}
  {"op":"preview_shot","file":"warrior.png"}
  ```

- The touch HUD uses the current terrain, actors, scores, cooldowns and camera. Desktop retains its own input controls. The HTML lane is a composition guide.
- Run the existing gallery harness at 791 × 360 for the full interaction path. Add `OMOBA_GALLERY_ART=1` for focused Home, Heroes, practice and score captures. Use `OMOBA_TOUCH_CONTROLS=1` for phone or tablet and `0` for desktop. The focused harness walks to the middle lane in its isolated practice match. It uses the game clock for the field capture. A simulated viewport cannot verify physical touch, gesture areas or controller focus.

An export can include **Before** stills from a previous HTML or Bevy revision, independently of **Bevy** and **Overlay**. Use separate directories of files named by route, for example `home.png`, `favorite.png` and `hud.png`. Select **HTML** to resume. The bundled screenshots can show a different player, build or match time.

```sh
python3 prototypes/ui-mirror/export.py /tmp/omoba-review.html --before "$OLD_HTML_FRAMES" --captures "$NATIVE_FRAMES"
```

## Flow map

Choose **Flow map** in the header to explore the main journeys. Each row follows one task. Select a numbered step to replay all the preceding button actions from fresh local data. This replaces the current sample selections. Loaded comparison images stay available. Use the arrows under the frame to step through the path. Click an in-game control or the × beside the step count to explore freely.

Use a single screen link such as [Scoreboard](index.html#scoreboard) for the view in isolation. Use [Practice → Mage → Scoreboard](index.html#flow/practice-score/4) when the incoming state matters. Close the score and you should return to practice as Mage. Try [a filtered favorite](index.html#flow/favorite/3), [the party countdown](index.html#flow/party/6) or [a shop purchase](index.html#flow/shop/3). The flow map covers representative paths. **Screens** also contains isolated fixtures, native capture gaps and less common states.

Use [History → Refresh → Friends → Profile](index.html#flow/career-tabs/2) to check the transition between panels. Keep the scenery and the tab positions steady. In Bevy, check both the initial tap and the server response. Record a phone run and step through consecutive frames at the left and right edges of the panel. A screenshot taken after the response can miss a single dark frame. With reduced motion the exposed scenery should stay identical. With motion on, particles and drift should continue without a jump.

Try [Home → Settings → Back → Settings → Close](index.html#flow/home-settings/1).
Back opens the short game menu. Close goes straight to Home or the current
match, depending on where the player opened Settings.

On [Home](index.html#home), open the mode picker, then dismiss it or choose
a mode. Focus returns to the same picker. The stage and shortcuts stay
mounted. In [Party](index.html#party-lobby), scroll down before inviting a
player. The local example fills a seat with that player and keeps the list
position. The Bevy tests replay presence changes, reordering and leadership
changes because the browser has no live party server.

At [Friends lookup](index.html#flow/career-tabs/6), keep the field, **Find player** and **Refresh** fully visible before scrolling. Try the sample tag `Zephyr#4052`, change it to an unknown tag and refresh. The typed value should survive. The HTML uses local sample replies. See the [Bevy screen update rules](../../docs/ui-kit.md#updating-a-screen) for layout and state checks.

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
| [Home](index.html#home) | Choose a mode above Play, or open the profile, party, help and menu | Shard Causeway uses the full hero roster for a 3v3 match. Ranked leads to a draft with taken choices. |
| [Invitation](index.html#flow/invite-accept/1) | Accept the invitation and continue to the draft | The invitation sits above a two-column navigation grid. The four shortcuts remain usable. |
| [Required update](index.html#flow/required-update-practice/1) | Choose Offline practice, select a hero and play | The online queue is unavailable. Local play remains accessible beside the update prompt. |
| [Party](index.html#party-stage-three) | Fill the party, enter the draft, lock, advance the countdown and load | The mock advances on tap so each intermediate state can be inspected. |
| [Match](index.html#offline-practice) | Tap the ribbon, skills, shop, chat and menu | Compare [5v5](index.html#scoreboard) and [3v3](index.html#shard-score). Inspect gold without hiding the last row. |
| [History](index.html#career-history) | Open a match, inspect both teams and return to profile | A result does not require a live account. |
| [First launch](index.html#boot) | Step through region, consent and home | All account, purchase and document examples are local. No credentials, service requests or real approvals are used. |

## HTML first, Bevy second

1. Find the route and native source below the frame. Review [the worklist](TODO.md). For a visual or interaction change, edit and exercise the HTML state first. Include the important failure, selected, loading, empty and return paths for the change. Use the same route when comparing revisions.
2. Use **Locate Bevy controls** on any route. Buttons highlight the corresponding HTML element. Each `data-bevy` attribute references a string in the associated Rust module. These are anchors for the developer, not a generated Bevy layout.
3. Review the proposed layout, then implement it in the named Bevy module. Preserve real input, safe areas, localisation, accessibility, entitlement checks and server authority. Keep native gameplay and responsive sizing in Rust.
4. Capture the affected native state in the same language, aspect ratio and scenario. **Load Bevy capture** attaches a local screenshot to the current route. Switch HTML / Bevy / Overlay and drag the opacity slider. Images keep their aspect ratio. Match the fixtures manually before judging alignment. Attachments stay in the current tab. Never commit private screenshots.
5. Check the corresponding TODO acceptance criteria. Record a native comparison in `PARITY` in [sync.py](sync.py) with build, viewport, evidence reference and remaining differences. Refresh generated data. Include the HTML fragment and any accepted deviation in the pull request. Keep the task open until the client has been verified.

## Coverage and checks

[The native map](../../scripts/ui_screen_map.json) owns the harness IDs and capture metadata. **Mapped** means the harness lists the frame. **Gap** means native evidence is missing from that harness. **Additional** marks a design state outside the map. Multiple routes can intentionally return to the same surface, for example after closing help. A mapped route alone says nothing about pixel parity. An Android screenshot from a different build may also exist for a harness gap.

The inventory contains 64 mapped frames, 13 named gaps and 46 additional states. The prototype tracks all 10 `AppScreen` variants. It also checks `ModalId`, `SettingsTab`, `CareerModal`, `CollectionFilter` and the draft `PickerTab`. New UI outside those enums and the map must be added explicitly. This inventory covers screen families and selected transitions. It cannot enumerate every live combination of text, assets, timers, connection faults, devices or permissions.

Run from the repository root after each update.

```sh
python3 scripts/capture_ui_audit.py --check
python3 prototypes/ui-mirror/sync.py
python3 scripts/test_ui_mirror.py
```

The browser verifier measures Home with each notice visible. Run `cargo test -p client phone_notices` for the matching native layout checks at 791 × 360. The tests replace and dismiss notices in the same Bevy app to check the return to the standard menu.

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

## Reproduce the Bevy review

The gallery shares one picker across favorites, local 5v5, Shard Causeway and standard direct 3D entry. The paired avatar library, sandbox and sprite picker keep their own controls. Home has one mode sheet. The client checks availability before Play and keeps mandatory updates, resume and party invitations ahead of ordinary actions.

For a hands-on comparison, open the [phone canvas](index.html#home) and start a desktop debug client at the same logical size. This uses a separate local profile. It leaves input and screen transitions under your control. With no lobby at the loopback address, choose Offline practice on Home.

```sh
out="$(mktemp -d)"
OMOBA_CLIENT_CONFIG_DIR="$out/config" GAME_SERVER_ADDR=127.0.0.1:49999 \
OMOBA_LANGUAGE=en OMOBA_TOUCH_CONTROLS=1 OMOBA_QA_WIDTH=791 OMOBA_QA_HEIGHT=360 \
cargo run --locked -p client
```

Both dimensions are optional as a pair. They set the initial window size only for the desktop debug client with the `qa` feature and touch preview enabled. The OS display scale remains in effect. The automated checks below use an independent offscreen surface.

Run this from the repository root with a desktop client built with the default `qa` feature. The smoke test writes a favorite to its own temporary profile. Use a new directory on every run. The region fixture models a returning player. The client connects only to a loopback game address.

```sh
out="$(mktemp -d)"
PYTHONPATH=scripts python3 -c 'import sys, qa_account_fixture as qa; assert qa.prepare_capture_account(sys.argv[1])' "$out"
OMOBA_CLIENT_CONFIG_DIR="$out/config" OMOBA_FRONTEND_QA_OUTPUT="$out" \
OMOBA_ASSET_DIR="$PWD/client/assets" GAME_SERVER_ADDR=127.0.0.1:49999 \
OMOBA_LANGUAGE=en OMOBA_TOUCH_CONTROLS=1 OMOBA_QA_OFFSCREEN=1 \
OMOBA_QA_WIDTH=791 OMOBA_QA_HEIGHT=360 OMOBA_QA_CLEAN_FRAME=1 \
OMOBA_GALLERY_QA=1 OMOBA_GALLERY_SHARD=0 cargo run --locked -p client
test -f "$out/passed.txt" && printf 'Review %s\n' "$out"
```

To compare the actual Bevy and HTML controls on Profile, History and Friends, run the career fixture with a fresh test account and the same phone viewport. The sample account has a saved result, so the header includes **Last match**. The fixture is local.

```sh
out="$(mktemp -d)"
PYTHONPATH=scripts python3 -c 'import sys, qa_account_fixture as qa; assert qa.prepare_capture_account(sys.argv[1])' "$out"
OMOBA_CLIENT_CONFIG_DIR="$out/config" OMOBA_CAREER_QA_OUTPUT="$out" \
OMOBA_ASSET_DIR="$PWD/client/assets" GAME_SERVER_ADDR=127.0.0.1:49999 \
OMOBA_LANGUAGE=en OMOBA_TOUCH_CONTROLS=1 OMOBA_QA_OFFSCREEN=1 \
OMOBA_QA_WIDTH=791 OMOBA_QA_HEIGHT=360 OMOBA_QA_CLEAN_FRAME=1 cargo run --locked -p client
OMOBA_CAREER_QA_OUTPUT="$out" node prototypes/ui-mirror/verify.cjs
```

The browser check reads `qa-summary.json` and matches buttons and inputs by their native control IDs. It checks the native touch area against the panel or scrolling body. It compares the four edges relative to the panel, allowing eight logical pixels horizontally for font metrics and two vertically for rounding. A mismatch names the route and control. A normal browser run without the fixture checks only the mirror. Use the recording check above for animation continuity.

For the wardrobe and communication tour, add `OMOBA_GALLERY_TERRACE=1` to the gallery command in a fresh directory. It opens the available appearance tabs, enters local practice, opens chat, hides the keyboard, visits Language and resumes play. The tour sends no messages.

For the 3v3 shop and scoreboard, use a fresh directory with `OMOBA_GALLERY_SHARD=1`. The script uses node IDs to locate painted centers, then sends touch down and up on separate frames. It cancels and saves a favorite, reaches the last roster row, opens the collection, chooses a mode, enters a real offline match and checks both score columns. It visits Info, the shop, the menu, optional practice tools and two Settings tabs before returning to the field. The test fails on overlapping Home targets, clipped navigation labels, missing score rows and unreachable footers. Overview is omitted when three 44-unit rows cannot fit.

For separate presentation fixtures keep the same viewport, language, isolated config and offscreen settings. Use a fresh directory per run. Replace the gallery flags with `OMOBA_SHELL_QA=1 OMOBA_READY_CHECK_QA=1` to inspect the ready prompt. For career panels replace `OMOBA_FRONTEND_QA_OUTPUT` with `OMOBA_CAREER_QA_OUTPUT` and omit gallery flags. For party, drafts, votes and results use the [fair play harness](../../client/src/qa/fair_play_qa.rs). Inspect the summary and the rendered frame. These fixtures cannot demonstrate live matchmaking, account writes or server timing.

For [draft](index.html#draft), [countdown](index.html#prematch-countdown), [loading](index.html#loading-teams) and [first match](index.html#in-match-first) use a local practice server. Start it with `SERVER_ADDR=127.0.0.1:45101 OMOBA_MATCH_MODE=practice` on an unused UDP port. Keep the isolated profile, offscreen target and fresh output folder from the gallery run above. Use `GAME_SERVER_ADDR=127.0.0.1:45101 OMOBA_FRONTEND_QA_FLOW=1 OMOBA_FRONTEND_QA_CLASS_DEFAULTS=1` in place of the gallery flags. Stop only the server you started after the run.

The flow sends synthetic button presses to the client. It verifies the server's hero choice, leaves, then rejoins with another class. For a full phone match, check `qa-flow.json` for `fully_visible_phone_roster_rows` with [5, 5] at both countdown and loading. These counts come from the actual layout after the server snapshot. Review the two frames and check that the last row on each side stays above the status strip. Direct thumb input still requires device testing.

The 0.50.0 review maps English Bevy frames to stable screen IDs in `sync.py`. Native captures are optional local inputs. A reviewed frame documents a particular state and size. The art preview was also exercised on a physical Android phone at 2374 × 1080 in English, including gallery swipes, joystick, a spell cast and the score detail toggle. Other display cutouts, simultaneous thumb input and a physical tablet remain to be checked.

Attach `favorite.png` to [Favorite](index.html#favorite), `practice.png` to [Practice](index.html#offline-hero-picker) or [Shard](index.html#shard-picker) and `score.png` to [5v5](index.html#scoreboard) or [3v3](index.html#shard-score). For a portable export copy the files into a separate folder named by route, for example `scoreboard.png`. Short English descriptions are drafted in `copy.json`. Port changes that differ from the game catalogue into `team.gallery.summary.<id>` in the three client dictionaries.

## Files and credits

- `art-direction.css` handles the shared terrace, gallery, lane and HUD. `insignia.js` holds the glyphs, pose switch and ambient details. The four concept illustrations in `art/` are `terrace.webp`, `lane.webp`, `lead-warrior.webp` and `lead-mage.webp`. The last two are based on Wotori’s Warrior and Mage.
- `concept.js` and `ui.css` contain the picker, profile portraits, home and score. `panels.js` covers shell and account screens. `match.js` covers party, draft, loading, HUD and results. `flow-map.js` handles replay. `mirror.js` and `mirror.css` provide the navigator, comparison tools and additional styles.
- `art/` contains stills of the [bundled OMOBA Set 01 models](../../client/assets/avatars/manifest.json) by Wotori under VRM Public License 1.0, rendered with the bundled expressions and a Quaternius CC0 idle pose. The portraits are from [the game's hero picker](https://github.com/o-moba/omoba-bevy/tree/32997d0685ae34ffc7ceaa7b1f8844c078a57f53/client/assets/ui/hero-portraits). Eight reduced profile thumbnails are from Polygonal-Mind's 100Avatars R3, CC0.
- The four reduced 512-pixel ability atlases retain the [source artwork and generation record](../../client/assets/ui/skills/manifest.json). Verdant art and ability illustrations by Open Moba contributors are used under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Shared backgrounds, icons and fonts load from the existing client assets. See [licence notices](licenses.txt) and [project licensing](../../LICENSING.md).
- Interaction references include [compact role filters at 0:50](https://www.youtube.com/watch?v=YR_6FNmgMk4&t=50s) and [hero staging at 2:11](https://www.youtube.com/watch?v=YR_6FNmgMk4&t=131s).
