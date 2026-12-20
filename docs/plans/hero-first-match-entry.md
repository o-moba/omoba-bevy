# Hero selection and match entry

**Implementation brief · 20 December 2026 · native Bevy client and match worker · local verification**

A player should be able to point to a hero on Home, recognize that hero in the roster and enter a match with the equipment they confirmed. Changing a match pick must never change the favorite by accident. The first test of the experience is whether a new player can do this twice without help.

## Evidence and scope

Baseline 0.48.0 at `b065dc73`. The game sources match `origin/main` at `2c072af2`. The local build includes separate in-progress combat HUD changes. Evidence is from macOS, Russian, landscape, 852 × 393 and 1180 × 820 touch emulation, 1280 × 720 desktop. Practice and local UDP use synthetic UI presses. Home captures used an unavailable online endpoint to exercise offline access. They do not diagnose production availability. Physical devices, public matches, real entitlements and a live ranked lobby need separate verification.

| Priority | Observation on the original build | Cause and impact |
| --- | --- | --- |
| P0 | Warrior was labelled under Agnes. Dawnweaver could wear a tiny Agnes portrait as a face. | [ProfileCard](../../client/src/frontend/card.rs) initialized two independent fields from the default class and the first selectable asset. [FacePicture](../../client/src/face_picture/mod.rs) fell back to the card in Profile mode. This was deterministic. |
| P0 | On touch, only strips of cloaks appeared. Back consumed the header and pushed its title outside the window. | The legacy [mobile layout](../../client/src/mobile_ui.rs) recognized TeamSelectOverlay but missed PracticePickerRoot. It applied a 48 px height to 126 px [cards](../../client/src/team/practice_picker.rs) containing 88 px art. A check of the layout formula alone missed the subsequent write. |
| P0 | The phone direct picker showed classes plus one avatar. Draft opened on that same single avatar again. | [Entry](../../client/src/team.rs) and [regular draft](../../client/src/frontend/draft.rs) are different pickers. The compact default is PickerTab::Avatars. The local practice catalogue deliberately contains just the class default. |
| P1 | The screen shows a hero selection twice and can suggest an unrelated hero in the party. | The direct join path preselects before the server draft. [Party presence](../../client/src/party.rs) uses showcase or a previous avatar. [Lobby stage](../../client/src/frontend/lobby.rs) uses default classes. |
| P1 | Light text disappeared on the stage. The desktop had a phone-only hint. The Home panels start at different heights. | Home uses a fitted canvas, viewport chrome and separately anchored stacks. The [hero panel](../../client/src/frontend/home.rs) needs shared bounds with the action dock. |
| P1 | Narrow team labels truncate name, class and role together. The loading advice competes with seat status. | In the [shared draft stage](../../client/src/frontend/draft/stage.rs) text and projected 3D positions compete for width. On the 852 px [loading screen](../../client/src/frontend/loading.rs) two opponent rows were immediately visible. |
| P1 | First-match help covered the arena after admission. | The [guide](../../client/src/help_overlay.rs) is a blocking modal. Measure time to first voluntary movement separately from match admission. |
| P1 | Russian labels for recall and movement spells were clipped at the edges of round buttons on the phone. | Fit captions to the usable chord inside each button. Use distinct icons and short localized verbs. Keep the full action name accessible and hide keyboard shortcuts in touch mode. |

**Implemented in this local patch.** Standard Home model, name and default card thumbnail follow the favorite. Intentional custom card art is preserved. New local and direct selections start at the favorite. The face editor uses the favorite as its fallback model. A missing face preference starts with Ember Wink. Saved modes remain valid. All 17 bundled defaults now have [distinct roster portraits](../../client/assets/ui/hero-portraits/README.md) with fixed expressions. The practice layout owns its geometry, the stage header has a backing and one skin has no arrows. Profile hints separate the Home favorite from the card portrait. The Russian offline hint is device neutral. The first online match offers help without blocking movement. The remaining sections describe the target experience.

### Local verification on 20 December

| Surface | Observed result in the patched client |
| --- | --- |
| Home | Profile and Play share a top edge on tablet and desktop. Banners retain their own slot. Both column captions and mode text have solid contrast backing. |
| Practice | At 852 × 393 the six Russian role filters fit on one row above eight complete cards. At 1180 × 820 the grid shows five columns. At 1280 × 720 it shows six. Both larger windows expose all 17 heroes without scrolling. |
| Offline selection | Filtered to Carry, picked Ranger and joined with set01-ranger. |
| Local UDP | Home → direct selection → search → team draft → loading → match → Home → second selection → second match. Verified Warden with set01-warden and Cleric with set01-healer. The arena was visible immediately after admission. |
| Regression checks | 1,710 client library tests passed in the isolated change set. The earlier capture build included four additional combat HUD tests. The optional localization migration report was ignored. All 40 focused server prematch and match allocation tests passed. |

### Implemented behavior and repeatable checks

- Use the star on Home to preview a hero and save explicitly. The check marks the preview, the star marks the saved favorite. A fresh picker reveals the selected card after layout. Role filtering keeps the proposal. The four icons show localized skill details. The face shortcut opens the favorite model. The card portrait can still be customized independently.
- The direct and practice gallery and both draft variants use the same fixed roster art. The server still owns admission, reservation conflicts and final equipment. The compact regular draft opens with the hero grid and offers a role filter. Tap a teammate's plate for details. Compact loading shows two columns with ten visible seats at 852 × 393.
- The seven face tiles during loadout are local previews. Remember commits only the settled hero and skin, with an optional expression. The selection expires on return to Home. The personal look file stores references by class, within the current regional settings folder and local profile scope. Imported and custom photos still use the existing regional slots. Party presence uses approved hero defaults. The result screen names the local hero in the stats row, offers a favorite action and proposes the played hero on re-entry. A stale Running snapshot cannot open the first-match guide over a remake receipt. Reduced motion freezes face loops. Other heroes on the team stage use fixed bundled expressions, independent of the local player's face.
- A compatible allocated casual worker with at least two joined human players reuses the existing loadout stage for 15 seconds. Every joined human must support draft and framed snapshots and pass the protocol check. The stage preserves team-scoped reservations. Ranked keeps its own pick order and match-wide restrictions. Solo practice and direct local play have no new delay. Deployment requires verifying the supported client cohort because these checks do not negotiate a new feature bit.
- The server fixture checks the cutoff, seat invalidation, role and class freeze, a valid request at 14.9 seconds and fallback for ineligible sessions. The local UDP run uses the regular direct path. The separate hero fixture injects a fixed roster and clock to exercise the real controls. It does not establish live hosted entitlement or multiplayer behavior.

Run from the repository root with a fresh evidence directory and debug binaries. Pass the actual binary locations when using a shared Cargo target directory.

```sh
cargo build --locked -p client --bin client -p server --bin server
python3 scripts/check_hero_entry.py --client target/debug/client --server target/debug/server --language ru --output target/hero-entry-review
cargo test --locked -p client --lib
cargo test --locked -p server --bin server -- prematch::tests:: match_allocation::tests::
```

The [runner](../../scripts/check_hero_entry.py) uses temporary preferences and offscreen rendering. It selects Mage, inspects an ability, saves Star Paws, cancels a Ranger preview, previews Love Rush for one match, returns home and restarts. The Russian flow passed at all three sizes, and English passed at phone size. With a server binary it additionally verifies two real loopback admissions at phone size. A background OS-window run timed out on the second selection. The repeatable offscreen runs passed. They do not certify manual input or OS focus changes.

The English 852 × 393 offline run verified 5.13 m of movement, target selection through a portrait, damage, quick purchase, ability cooldown feedback, local chat, reaction, recall and a second entry as Wildspark. The configured endpoint was restored on exit. English and Russian Shard Causeway runs selected Ranger, loaded the four expected actions, moved more than 15 meters and returned to Home. The compact start button uses a short 3×3 label. Separate Russian presentation fixtures verified the ranked pick and final setup, a disabled reserved hero, long player names in draft and lobby, a remake and a surrender. These fixtures use injected state.

### Rollout and fallback

Deploy the client and worker only after compatibility testing. To retain the ordinary countdown on new casual workers, start them with `OMOBA_DISABLE_CASUAL_LOADOUT=1`. Allow an existing clock to expire normally. Ranked timing is independent. To roll back the native UI, use the previous client build, preserve the local settings directory and retain the versioned look map. The existing card and regional binary formats are unchanged. No assets or account records need to be removed.

### Remaining release checks and product decisions

Verify notched phones, tablet split view, keyboard navigation, scroll gestures and suspension on hardware. Exercise real regional inventories, delayed ownership changes and a mixed-version lobby before enabling the new worker behavior. The first visit highlights local practice. Later visits emphasize the last admitted mode when it is available. The regional `last-played-mode` file changes emphasis only. Desktop navigation has three equal-width buttons and one settings control in the utility row. Party play, Resume and required updates take priority. No button changes its command. A separate client rollback selector, player studies and retention instrumentation remain product work. Do not infer adoption, retention or public service availability from local captures. The detailed design below records the target and acceptance criteria.

## 1. Player model and saved data

| Concept | Owner | Rule |
| --- | --- | --- |
| Player | Account and profile | Nickname, photo, rank and history belong to the player. The card editor only affects profile presentation. |
| Favorite hero | ProfileCard.main_class | One explicit star action updates the Home hero. A match pick, filter, preview, automatic pick or rematch never writes it. |
| Hero | [HeroClass and default_avatar_slug](../../shared/src/lib.rs) | Use stable IDs from the [catalogue](../../shared/assets/catalog/heroes.json). The 17 heroes define gameplay. A role filter does not assign a lane or change a kit. |
| Look | Per-hero preference plus transient draft | Class default, admitted skin and compatible handheld. Resolve eligibility again at entry. A held item has its own rules. Preserve explicit empty hands. |
| Face | Local material | Built-in expression, imported animation, profile image, custom image or explicit black finish. Only models with OMOBA_Face can display it. |
| Locked match | Server snapshot | Track proposed, pending, accepted and rejected state separately. Render the authoritative hero and equipment on loading, spawn and result. |

Introduce a single pure resolver taking hero, mode, market feature flags, catalogue readiness, entitlement view and optional match override. Return the eligible set, selected slug, visual fallback and reason. The approved class default is always first. Never derive a slug from a localized name or index. The Cleric default, for example, is set01-healer. A compatible look never changes abilities, hitbox, team color or role. Keep the class portrait and role mark visible even with a radically different skin.

- Retain existing profile_card.json and regional avatar-face.bin. Add a small versioned per-hero preference map keyed by stable class ID, scoped to the active local profile and market. Reference face choices by mode and slot, never duplicate image bytes. No cloud migration, new authentication service or new database is required for the local phase.
- Read legacy main_class first. Preserve old showcase art as card art. An unavailable item during catalogue startup remains a preference. Use the class model temporarily and explain the fallback. Revoked ownership, denied region and missing assets are different states. Never erase the saved preference on timeout.
- Resolve face in order of match override, explicit hero choice, existing global choice, bundled default. An explicit black face is valid. Preserve the [append-only loop order](../../client/src/face_picture/loops.rs), including imported slot 252. Unsupported materials show a short explanation and keep the saved choice. An invalid file stays untouched until the user saves.
- Preview and Cancel are side-effect free. Save atomically on explicit confirmation, surface failures and retain the previous settings. Switching account or region discards pending callbacks and reloads identity before rendering. Never send personal pictures, local paths, raw face data or face selections to peers or analytics. Public portraits use approved class art. Follow [animated faces](../animated-faces.md).
- Use the resolver in Home, Collection, party, direct picker, draft, loading and HUD. A peer with no reported class gets a neutral slot until known. Do not invent a Warrior. If adding public class IDs requires a wire change, stage it with the protocol work.

## 2. Screens and actions

**Home.** One visible primary action. Top row contains player portrait and nickname on the left, connection and utilities on the right. The portrait opens the profile. Tapping the named hero opens the same gallery in favorite mode. Drag rotates only the stage. Keep the living arena, model and floor shadow. Put the name and role on a backed plate. The mode dock shows current map, team size and whether career progress is saved. Start with practice for a first visitor, then remember the last playable mode. Never silently substitute offline play for an online selection. Resume supersedes Play. A required update or outage explains the disabled online action and gives an explicit offline path when allowed. Show one prioritized notice at a time, retaining time-sensitive invites and a way to see deferred notices. Keep history, friends, account and settings reachable without duplicate gear controls.

**Gallery.** Use one shared portrait component for favorite, offline practice, Shard Causeway, direct entry and both drafts. Reuse the [ranked portrait approach](../../client/src/frontend/draft/ranked.rs), thumbnail handles and existing action IDs. Alternatives belong to the look panel. Use the complete roster, with All and five role filters, stable order, a star on the favorite, a check on the current pick and a lock plus explanation on taken heroes. Default scroll reveals the current hero. Filtering is local, preserves the pick and never sends a command. If hidden, keep the chosen hero in preview and offer Show selected. A tap previews. A distinct confirmation commits. Scrolling cannot commit a pick. Show a localized short play-style line, role and four skill icons with tap or keyboard details. The preview loads asynchronously. A late model cannot replace a newer selection. Keep portrait and controls usable without 3D. Do not render a 3D scene per tile.

**Commit.** In favorite mode, Save changes Home only. In local modes, Start now uses valid defaults immediately. Offer optional setup before starting if meaningful. In public matchmaking the pre-queue hero is a preference. After allocation, show the actual team and the preselected hero once. If the direct connection path must pick before join, retain that proposal and never imply the first choice is a reservation. Ranked must respect turn order and visibility of unrevealed opponents. A hero conflict explains who reserved the hero when allowed and offers available alternatives in the same role. Only a server timeout may auto-pick.

**Final setup.** Keep hero, role, team and clock fixed. Open with the last eligible appearance or the bundled default. If there is just one, collapse the carousel to a label. If there are several, show small preview tiles with selected, verifying and rejected states. Keep eligible equipment and local faces accessible. Do not expose sign-in, payment, external links, photo import or wallet setup inside a timed phase. No action is mandatory. A separate Save as default action persists preferences outside the timed interaction. Ready reflects the local choice only. Never promise early start without server support. At zero use the last acknowledged selection. A denial returns to that look with an inline reason and no loss of the hero.

**Loading and return.** On compact screens give five allies a stable strip of class portraits with your slot marked, bot indicators and readiness glyphs. Touch or focus opens the full name, class and role. Keep the opponent list scrollable and show its count. Separate local readiness from team readiness. Advice collapses first. A first-session control hint should be dismissible in one tap and replayable on demand. Avoid a modal while a competitive clock runs. On results show the hero played, outcome, one verifiable contribution and Play again with the same mode and proposed hero. Offer Make favorite without changing it implicitly. Respect availability, penalties, party leadership, confidentiality and offline progress rules. A fresh queue requires a new server lock.

## 3. Match rules and timing

| Mode | Existing authority | Target |
| --- | --- | --- |
| Offline practice and local 3v3 | Direct local join, no prematch snapshot | Gallery, optional look panel, immediate Start. Never add a forced wait. |
| Server practice | Regular selection, 30 s or all locked, pending admissions, 3 s countdown | Reuse gallery. Keep fast solo bot start. Offer customization before lock until coordinated support exists. |
| Ordinary casual | Simultaneous picks, current server selection and countdown | The local worker reuses the 15 s shared loadout for eligible multiplayer, then starts the ordinary countdown. |
| Ranked | 20 s per active seat, then one shared 15 s Loadout after all picks, then Loading | Reuse existing Loadout. Freeze hero and role. No additional countdown. |
| Match acceptance | Separate 15 s ready check | Accept or decline only. Never spend this time on appearance. |

Source anchors: [shared constants](../../shared/src/prematch.rs), [ready check and allocation](../../server/src/match_service.rs), [regular flow](../../server/src/prematch.rs), [ranked flow](../../server/src/prematch/ranked.rs), [reservations](../../server/src/prematch/unique.rs), [draft requests](../../client/src/frontend/draft.rs).

Casual phase extension is a separate client, shared and worker change. Add a capability-gated snapshot stage with an authoritative deadline. Gate old clients using the existing release contract or keep them in the existing flow. Preserve team-scoped uniqueness in ordinary casual and match-wide uniqueness in ranked. Frozen roles reject edits. Start one shared clock after all picks freeze. Reclaim uses the original deadline. Before admission verify compatibility and ownership. Deduplicate by match, epoch, roster generation and request ID. Prioritize the latest valid intent. Expire late admissions, restore the latest accepted loadout and ignore stale responses. At expiry retain the ordinary countdown if required by the mode. Account for seat handoff and worker grace before enabling the phase. Test 14.9 s, deadline, late response, pause, device sleep, reconnect and a replaced seat.

Preload approved assets before confirmation. An intentional fallback must be reflected by the server before readiness. Never claim ready for a missing final model. Preserve cancellation and timeout semantics, including casual replacement and ranked requeue. Reconnecting to an active match bypasses selection.

## 4. Layout contract and completion gates

Use existing Verdant tokens and real safe insets. Keep one owner of each layout. Measure final computed rectangles after mobile adaptation, localization and text wrapping. No negative free space or detached overlays. All dimensions below are proposed logical units for the three reference sizes.

| Reference | Composition | Visible roster goal |
| --- | --- | --- |
| 852 × 393 touch | Header and action dock 48–56 each, content margins 12 inside safe area, grid about 62%, preview 38%. Use a scrollable filter strip if labels need it. | Four columns where possible, at least two complete rows of three with insets. Two-line names. |
| 1180 × 820 touch | 24 outer margin, 16 gap, 60/40 grid and stage. Keep equal top and bottom anchors. | Five columns, four rows including the last two heroes. |
| 1280 × 720 desktop | 32 outer margin, 16 gap, 60/40 split. Home identity and mode panels share top and action baselines. | Five or six columns, all heroes visible. Arrow keys move focus, Enter activates, Escape cancels only a permitted action. |

Target at least 44 × 44 for touch, 8 between adjacent primary targets, 12 minimum label size and 4.5:1 contrast for normal text over a fixed backing. Never scale a whole desktop layout down to meet these. At small heights collapse explanatory copy before shrinking controls. Show the scroll affordance when content exceeds its pane. Preserve focus, selected ID and scroll after catalogue or timer changes. Limit the large model to one preview scene. Reuse textures and cache the seven local loops. Reduced motion freezes nonessential animation. No important state depends on color or motion alone.

| Work package | Verification required to close |
| --- | --- |
| P0 · client and QA | Reproduce Home mismatch and touch overrides with fresh settings. Confirm class and face on Home and practice. Check saved black, custom, profile and imported choices. Verify Back, title and Start bounds and swipe versus tap. |
| P0 · art and shared roster | Seventeen distinct authored portraits with readable silhouettes, expressions and invariant framing. Each tile maps to the right ID, including Cleric. One shared gallery across direct, ARAM, regular and ranked paths. No dead arrows. Test zero, one, multiple and revoked optional skins with Ekza enabled and disabled. |
| P0 · client and server | Lock conflicts, retry, double taps, stale replies, hidden enemy picks, timeout and reconnect preserve rules. Confirm class and accepted assets at load and spawn. No second selection gate. Ship the optional casual timing extension independently. |
| P1 · UX and QA | Compare first run, returning player, full party, offline, resume, invite, update and long labels. Check notification priority. Verify the first movement and a second match, plus readable ally and enemy identity in combat. |
| P1 · product | Run a moderated comprehension test and collect an approved baseline before a cohort rollout. Keep the prior path selectable for rollback. Never roll back a format by deleting preferences. |

**Validation tasks.** Five new players and five returning players each choose a specified hero by appearance, set a face, enter practice, choose a different hero for one match, and return. Ask which hero will appear next time and whether the portrait is public. Proposed usability gate is at least 8/10 unaided completions and zero accidental locks. Record time, mistaps, wrong predictions and first-session exits. The small study tests usability, not retention.

**Outcome measurement.** With approved aggregate instrumentation only, compare Home → first controllable spawn, join → accepted loadout, first movement, first match completion, second start within the same session and D1/D7 return. Define D1/D7 as a new playable session on local day 1 or 7 after the first playable session, over fully observed cohorts only. Split first-time and returning players, touch and desktop, offline and network modes. Keep cohorts within their region, exclude QA and bots and do not infer offline retention without data. Guard against worse p95 time to control, asset failures, disconnects, cancellations and automatic picks. Separate the effect of the gallery from the extra casual timer. No personal pictures, file paths, nicknames or raw account identifiers. No retention lift is claimed.

Use [the regression suite](../../server/src/prematch/tests.rs), the [real-button flow](../../client/src/qa/frontend_flow_qa.rs), [offline smoke](../../client/src/qa/offline_qa.rs) and the [UI screen map](../../scripts/ui_screen_map.json). Retain before/after captures, test IDs, revision, language, viewport, route and pass/fail notes. Gate the release on physical touch input, safe areas, background/resume and a real multiplayer round. A concept mockup or viewport capture cannot close those gates.
