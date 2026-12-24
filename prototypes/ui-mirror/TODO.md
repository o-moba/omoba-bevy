# Mobile UI worklist for the Bevy client

Start with the [English HTML mirror](index.html). For each task, change the example, review the interaction, port it to the linked Rust code and compare a matching phone capture before closing it. See the [workflow and coverage rules](README.md). The estimates below are planning ranges for one developer. They exclude release certification and changes to the renderer.

The audit began with Android 0.49.0 beta (490009), 2374 × 1080, English. This pass targets 0.50.0 on the 0.49.1 mainline. The initial review used the macOS client with touch input at 791 × 360 in English.

## Terrace follow-up

- [x] Align the Warrior illustration and turntable on [Home](index.html#home) and [Heroes](index.html#favorite). Checked the sword and moving cape at 15° intervals on both screens in Bevy 0.50.0, macOS 1352 × 878 EN. Confirm lighting, frame pacing and edge clearance on a physical phone in the next device pass.
- [x] Share colors, title styles, panels, stage art and button states across start, account, social, selection, queue, match, settings and results. Keep match colors and danger actions distinct.
- [x] Link all 123 examples to Rust controls or visual anchors and check 19 interactive paths. Mark states without a separate comparison in the index.
- [x] Keep Home mounted under the mode picker and retain the Party scroll position when inviting a player. Test reordered presence and leadership changes in Bevy.
- [x] Match [Home → Settings → Back → Settings → Close](index.html#flow/home-settings/1) in both clients. Check that resizing or changing panels has a single layout owner.
- [x] Keep the backdrop steady across [career tabs and refresh](index.html#flow/career-tabs/2), aura previews and draft changes. Checked both edges of 642 career frames, 557 aura frames and 643 Heroes frames on Android at 2374 × 1080. Draft coverage includes Bevy tests and the HTML walkthrough.
- [x] Fit the [Friends lookup](index.html#flow/career-tabs/6) actions above the fold on short phones. Checked the clipped touch targets in Bevy at 791 × 360 and verified both buttons on Android at 2374 × 1080 in English.
- [x] Keep the identity panel next to account controls when space permits. Scroll the card editor under its header and keep appearance tabs in native order.
- [x] Check short phone layouts for game settings, both scoreboards, voting, the ready check, draft, ten-player loading, results, history and replay.
- [x] Protect the sending area from coaching hints and the FPS readout. Check both keyboard states in a local match.
- [x] Let the longest shop description and purchase reason size each row. Check the final price bounds for all 16 products.

Visual evidence for this pass uses English at 791 × 360 in the Mac touch renderer and 2374 × 1080 on Android. The local review pairs the available states with native frames and keeps comparison data outside the repository. Uncaptured routes, real account services, other languages, tablet hardware and controller behavior require separate verification.

## Art direction · HTML and native preview

The focused English Bevy route covers Home, Heroes, the practice picker, score, Info and a live lane. Viewports on macOS are 791 × 360 and 1024 × 768 with touch controls and 1280 × 720 with desktop controls. The tablet is simulated.

- [x] [Home](index.html#home) · Keep the platform clear. Group the four destinations, preserve profile and appearance actions, and reserve a separate slot for notices.
- [x] [Heroes](index.html#favorite) · Fit eight named cards or seventeen portraits. Keep the favorite star outside the ability rail and compare Warrior and Mage with the in-game poses.
- [x] [HUD](index.html#hud) · Separate information from combat inputs, keep base costs tied to the roster and check notices against the touch bounds.
- [x] Show illustrated Warrior and Mage in the default appearance. Keep the interactive model for inspection and custom looks.
- [x] Port the stage, action glyphs, control styles and HUD to Bevy. Preserve live terrain, targeting and match data. Check the short row, role filters and all 17 named heroes on larger layouts.
- [x] Run the local debug APK on an Android phone at 2374 × 1080. Verify the gesture bar clearance, both roster densities, a swipe to Adventurer, favorite save and restore, starting practice, joystick, spell cooldown, all ten players with Info open and closed, and return to Home.
- [ ] Check a physical tablet, controller navigation, concurrent thumb input and a full network match before release.

## Earlier native implementation and review

- [x] **01** Share measured portrait layout across Heroes and Avatars. Eight labelled portraits fit. Overview fits 17. Filtered and partial rows span the roster.
- [x] **02** Show two team columns, five or three rows each. Open Info and return to the field.
- [x] **03–04** Share the live stage, four skills, role filters, overview and compact favorite control. Cancel leaves the saved choice alone. Saving preserves custom profile art.
- [x] **05** Place four navigation actions on the left, hero actions below the model, mode and Play at the right. Test the visible labels, painted hit areas, mode sheet and collection. Keep all four shortcuts usable when an invitation, update, recovery prompt, maintenance message or news appears. Check Retry after scaling and enter practice during a required update.
- [x] **06** Keep first-match tips nonblocking in local phone play. The full guide remains reachable.
- [x] **07** Separate shop inventory from the product list. Keep damage numbers below the shop. Pin the exit and resume row. Keep the career shortcuts inside the menu.
- [x] **08** Keep the active Settings tab visible. Scope camera reset and return to the originating menu.
- [x] **09** Retain lane intent, full-width portrait rows, ready decisions, loading failure controls and long-name fallbacks. Measure both teams above the status strip through countdown and loading. The loopback client entered a practice match as Warden and returned as Cleric. Long names and ranked visuals used fixtures.
- [x] **10** Pin the result actions, highlight history outcomes and account status, and identify locked aura previews. Results and account frames use sample data.
- [x] **11** Protect modal order and legal text. Give voting actions their own row. Tested with unit checks and a simulated vote.
- [x] **12** Keep Back outside the tools list. Add touch scrolling to Combat Test. Hide debug controls and block hotkeys under modals.

## Outstanding acceptance

- [ ] On Android, check other cutouts and safe areas, long names, the software keyboard and controller focus. Include Home with a real news banner, update and resume.
- [x] Check invitations, readiness, draft departure, replacement players, distinct picks and restart recovery in an isolated local lobby with test accounts. These protocol checks run separately from the Bevy client.
- [ ] Confirm the corresponding player screens with a second device, including delayed reconnect and saved versus pending results. Check the real account flow in an authorized test environment.
- [ ] Finish the workspace release checks, review packaging and approve the candidate before distribution. A prototype route alone cannot satisfy these checks.

The sections below preserve the original design criteria and measurements for future regression checks.

## Design review

- [x] Map the native screen inventory, outstanding capture gaps and additional states to named HTML routes.
- [x] Provide a searchable index, local screenshot overlay and links to the implementing Rust modules. Add checked anchors for frequently changed controls.
- [x] Prototype the eight-card labelled grid, the all-hero overview, side favorite star and full-height 5v5 score table. Check browser geometry, taps, role filters and all ability descriptions.
- [ ] Complete hardware acceptance and live network scenarios listed above.

| Priority | Open in the mirror | Native starting points |
| --- | --- | --- |
| 01 | [Practice roster](index.html#offline-hero-picker) · [Appearance](index.html#collection) | `PracticeRoster` · `CollectionGrid` |
| 02 | [5v5](index.html#scoreboard) · [3v3](index.html#shard-score) · [Phone overlay](index.html#phone-target-scoreboard) | `ScoreboardGreenRows` · `ScoreboardBlueRows` · `ScoreboardCloseButton` |
| 03–04 | [Favorite](index.html#favorite) · [Join](index.html#hero-select) | `PracticeStage` · `PracticePreview` · `FindMatchButton` |
| 05 | [Home](index.html#home) · [Updates](index.html#flow/required-update-practice/1) · [Invitation](index.html#flow/invite-accept/1) · [Card](index.html#profile-card) · [Face](index.html#face) · [Weapons](index.html#weapons) | `HomePlay` · `HomeCollection` · `AvatarDetailPanel` |
| 06–07 | [Guide](index.html#hud-help) · [HUD](index.html#offline-practice) · [Shop](index.html#shop) | `HelpDismissButton` · `MatchScoreButton` · `GoldShopButton` |

## P0 · Geometry and legibility · 1–2 developer days

- **01. Fit the roster to its container.** In client/src/team/practice_picker.rs replace the compact 102 × 92 assumption in PracticeLayout, spawn_roster and spawn_card with one measured row plan. The phone panel is 1286 physical pixels wide. Two edges of 3 plus two insets of 24 leave 1232. Three cards of 306 with two gaps of 24 use 966. The spare strip is 266, about 22% of the inner width. Four cards of 290 with three gaps of 24 fit exactly.
  - Calculate after safe areas, preview, border and padding. With usable logical width W, gap g = 8 and a proposed minimum labelled width of 92, capacity = max(1, floor((W + g) / (92 + g))). Respect wider localized names using a two-line fallback or fewer columns. In a row with n cards, each width is (W − (n − 1) × g) / n. Use fractional grid tracks or rounded cumulative pixel boundaries. Avoid rounding each width upwards independently.
  - For k > 0 heroes, take R = ceil(k / capacity). Spread them in order over R rows, giving one extra item to each of the first k mod R rows. At this width the 17 entries form 4, 4, 3, 3, 3. A three-hero filter fills a single row. Render an empty state before dividing when k = 0.
  - The old panel height is 178 logical units. Two rows of 92, a gap of 8 and 18 of insets require 210. Width changes alone cannot recover the second row. The study uses a single 44-unit heading, 44-unit role strip, two 88-unit rows with an 8-unit gap and a 44-unit navigation strip. Portrait 63, label 25, aspect-preserving cover. Use ComputedNode and keep scroll and reveal_pick in sync. Reflow only when width, available height, locale or filter changes.
  - Accept when eight complete names fit at the reference width, edges align within one physical pixel, the last hero is reachable, the currently viewed class survives filtering and a swipe cannot accidentally pick a hero. Revise the fixed-width assertions in `touch_layout_preserves_the_full_hero_cards_and_back_button` when porting the newer picker. Keep `compact_layout_keeps_roster_preview_and_start_inside_landscape_safe_area` on the older branch. Keep the intent of roster_filter_repaints_cards_without_changing_the_hero.
- **02. Fit both teams without scrolling.** In client/src/edge_hud.rs reconcile layout, spawn_score_row and spawn_live_score_row. The current 220-unit row area cannot hold five fixed 48-unit rows. At window heights up to 340 the area drops to 135. The 29-unit header and both team names also consume space. The two lists scroll separately.
  - Use the two team columns in [the phone table](index.html#scoreboard). Put the team name, K/D/A and earned gold on one line. Keep five 44-unit rows and four gaps of 2 per team (228). The prototype panel totals 320 with 47 title, 27 column header, 2 gap and 16 padding/borders. Close and info each have a 44-unit hit area. Keep class as the secondary line when it fits. Prefer class icons or a single identity line under width or height pressure.
  - Derive the body from the safe height. Move the explanatory copy behind info. Preserve access to active team buffs. Use 3 rows for 3v3. For cramped layouts condense the non-interactive headers first. Keep bounded, visibly scrollable overflow as a last resort and for >5 players. Retain public data, ordering, local highlight, disconnected state, waiting and empty states.
  - Accept when the first and fifth rows of both teams are fully within the panel and above Android navigation, no scrolling is needed in normal 5v5, long names cannot displace K/D/A or five-digit gold, and Close, backdrop and Back work. Keep overflow coverage in open_scoreboard_rows_scroll_by_hovered_wheel_and_touch_drag with an intentionally oversized fixture.

## P1 · Hero presentation · 2–3 more days

- **03. Give the stage back to the hero.** In practice_picker.rs and client/src/frontend/preview.rs use the existing model target and one platform. Reuse the home behavior that hides PreviewPedestal over the illustrated stage. Keep the ground anchor and reserve room for hats, wide capes and weapons. In this study the model box is 219 × 251. The previous 197-unit preview lost nearly a quarter of its potential height to a wide button. Four abilities have 44-unit targets. A divider separates them from the 38-unit star with a 44 × 44 hit box. Use a filled star for the saved class, check for the current pick and Play for practice. Do not map the star onto online confirmation.
  - Keep `HeroSelectAction` in `client/src/team.rs` and retain the newer picker’s `save_favorite` error handling when integrating it. Prevent double submission. Stay on the screen after errors. Retain skin navigation, preview interaction, controller focus and accessible labels. Do not add another active camera.
- **04. Clarify filtering and offer the compact layout.** Keep hero and role visible, show the playstyle without a help tap, and dismiss inspect when changing role. If the class falls outside the filter, name it and provide Show all. Reproduce with Mage → Arc Bolt → Support → Show all. No choice is saved by changing filters. Offer an optional 6, 6, 5 portrait view only while 44-unit targets and full faces fit. Keep the labelled view as the default. Test recognition before making this preference persistent.

## P1 · Home and collection · 2–4 more days

- **05. Separate class, appearance and play.** In client/src/frontend/home.rs and client/src/frontend/collection.rs provide a direct Heroes entry. Use one active mode, Play and a mode sheet. Preserve the last valid mode, explicit offline status, update and resume priority, invitations and regional notices. Keep profile portrait, combat skin, face and equipment as separate actions. Reuse the roster sizing rule for CollectionAvatarTile. Remove nested ornaments on compact screens. Confirm changing the profile portrait cannot change class or equipment. At 791⅓ × 360, all eight sample portraits fit without clipping. Test both filtered and full collections, including a partial final row.

## Remaining design criteria

- **06. First match.** In client/src/help_overlay.rs assess a short local preflight or contextual coaching. The offline first-match panel covered play while the clock advanced. Keep the full guide reachable and preserve the live-match toast path.
- **07. Shop, menu and HUD.** In client/src/shop.rs separate the scrolling products from the inventory and show purchase instructions once. In client/src/pause_menu.rs keep resume and exit visible. Move the FPS counter clear of close controls. Preserve existing control positions until a moving combat test confirms a need to change them.

- **08. Settings and focus.** Compare [HUD layout](index.html#settings-hud), [camera](index.html#settings-camera) and [controller navigation](index.html#gamepad) against `client/src/pause_menu.rs` and `client/src/gamepad/legend.rs`. Keep tabs accessible and reset controls scoped to the current group. Back must return to the originating menu. Verify that the focus ring, FPS counter and touch controls never cover Close.
- **09. Party, queue and draft.** Follow [three members](index.html#party-stage-three) → [team draft](index.html#party-stage-draft) → [locked](index.html#draft-locked) → [loading](index.html#party-stage-loading). In `client/src/frontend/lobby.rs`, `draft.rs` and `loading.rs` keep invitations, lane intent, taken heroes and ready counts visible. Test a [roster change](index.html#draft-error) and [load failure](index.html#loading-failed). Never advance on a local timer in the client.
- **10. Results and account.** Match [victory](index.html#result), [defeat](index.html#defeat), [history](index.html#career-history) and [protection](index.html#career-protect) in `client/src/frontend/postmatch.rs` and `client/src/career*.rs`. Keep the return path and replay action stable. Preserve saved, pending, interrupted and local result distinctions. Verify that [aura previews](index.html#supporter-verdant) cannot imply an entitlement.
- **11. First use and interruptions.** Review [region](index.html#region), [consent](index.html#legal), [update](index.html#update-required), [resume](index.html#resume-match), [connection loss](index.html#reconnect) and [votes](index.html#vote-surrender) in the modules below each example. Preserve release-specific legal copy, account isolation, network state, mandatory updates and the actual voting deadline. Check the highest-priority prompt owns input.
- **12. Diagnostics.** Verify [debug tools](index.html#debug-tools), [console](index.html#debug-console), [debug HUD](index.html#debug-hud) and [Combat Test](index.html#combat-test) in `client/src/debug/` and `client/src/sandbox/ui.rs`. Keep developer entry points behind the existing build and permission gates. Keep sample metrics and preview shortcuts out of the player build.

## Native evidence still needed

Filter **Screens → Gaps**. The 13 gap entries group some related states together. The dedicated touch checks supplement this inventory. Prioritize physical phone targets, real party invitations, queue, results and reconnect. Record a focused comparison for the touched state. Keep unrelated states pending. When a gap becomes a harness frame, retain the stable ID, update the native map and refresh the mirror.

## Acceptance pass

Use the same English Android build profile for comparisons. Exercise both picker entry points, thumb drag, 17th hero, longest labels and all four skills, empty/missing art fallbacks, favorite cancellation, save failure, 3v3 and a populated 5v5 with two-digit levels and long names. Check the native design against the safe area, including the Android gesture bar. Keep online draft rules untouched. The current mock uses sample data and fixed screen proportions. Reassess low-height fallbacks, other locales and native frame cost during integration.
