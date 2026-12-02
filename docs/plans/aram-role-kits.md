# Make the three ARAM roles play and read differently

**Status:** proposed for implementation. **Baseline:** dev at `10c8f283`.

## Player problem

In the reported Mac playtest, selecting Tank produced what looked like a thrown
hat or plate. The three available heroes appeared to reuse the same actions and
animations. A player should be able to recognise and play each role from the
default equipment, the distance at which it fights, the effect of each ability,
and the motion and feedback on screen.

## Baseline to reproduce

Start on desktop with bundled avatars. Open the mode from Home. The baseline
button is **ARAM 3×3**, and the current button is **Shard Causeway 3×3**. Select
a role and join. Repeat with Tank, Marksman and Support. Record the selected class,
the class and equipment on the join packet and first accepted snapshot, and
the model, held item, ability IDs and attack/cast receipts on that local actor.
Exercise a basic attack and Q/W/E/R on eligible targets. Check a direct
role switch on the selection screen and a rematch with the chosen role.

- The picker and join path carry three distinct class IDs. ARAM uses legacy
  Warrior, Ranger and Cleric. A disallowed class falls back to Ranger. The
  current native ARAM smoke chooses Ranger and checks geometry, movement and
  utilities. The user's reported animation similarity still needs a live
  three-role reproduction. [Picker](../../client/src/team.rs#L1749), [join](../../common/src/offline.rs#L130), [snapshot application](../../client/src/net/apply.rs#L399), [native smoke](../../client/src/qa/offline_qa.rs#L189).
- Warrior has a basic attack range of 4 units, but the contact branch requires
  an equipped Melee profile. Legacy Warrior reaches the homing Crescent
  projectile branch. Legacy Q/E/R also emit homing projectiles. Shield Bash
  has a flying disc visual, a concrete candidate for the reported object.
  [Legacy loadouts](../../shared/src/loadout.rs#L527), [basic attack](../../common/src/basic_attack.rs#L162), [legacy casts](../../common/src/sim/cast.rs#L233), [visual definitions](../../client/assets/config/combat_visuals.json#L19).
- Ranger has an Arrow basic attack, three damage skills and a self-heal.
  The three damage skills share a targeted homing delivery path, with
  different range, damage and timing values. Cleric's Renew already heals a
  nearby wounded ally, Guardian's Blessing already applies shields, and
  Divine Favor restores the caster's mana. Verify these effects on actual
  recipients in ARAM. [Hero catalog](../../shared/assets/catalog/heroes.json#L159), [heal and shield authority](../../common/src/sim/cast.rs#L145).
- Set 01 maps the roles to distinct shipped avatars. Warrior defaults to
  Forge Sword and Ranger to Verdant Bow. Cleric has no default handheld;
  Dawn Scepter is already approved for Cleric. Shipped avatars use a shared
  motion library with authored action profiles and a generic cast fallback.
  Ranger's current profiles include mirrored magic and pistol-derived
  stand-ins. Check which clips the renderer actually plays in the match,
  including attachment and retargeting.
  [Avatar mapping](../../shared/src/lib.rs#L281), [handhelds](../../shared/src/handheld.rs#L79), [default equipment](../../shared/src/handheld.rs#L124), [retargeting](../../client/src/player/animation.rs#L502), [motion provenance](../../assets-src/animations/README.md#L105), [Ranger motion profiles](../../client/assets/config/skills.skillfx#L730).

## Target behavior

Keep the three existing role labels and class IDs. A fresh ARAM join gives each
role its bundled avatar and class-appropriate equipment. The picker, combat
authority, HUD, animation, weapon and hit feedback identify the same kit.
Display the current button bindings, costs, cooldowns and targeting correctly.

| Role and action | Authoritative behavior | What the player sees |
| --- | --- | --- |
| Tank · Warrior basic | Sword contact inside the configured melee reach, using the expected 4-unit base range plus target radius. | Held sword, swing toward the target and impact at contact. |
| Tank · Q Shield Bash | Fast close-range hit. Share a readable melee range band with E and R. | Short bash gesture and contact cue. |
| Tank · W Battle Rally | Keep the self-sustain action and its resource cost. | Brief self-heal gesture and visible health gain when wounded. |
| Tank · E Heroic Strike | Close-range heavy hit with its own damage, cost and cooldown. | Committed sword strike and heavier contact reaction. |
| Tank · R Rampage | Strong close-range finisher using its existing slot and cooldown role. | Stronger windup and a distinct finishing strike. |
| Marksman · Ranger basic | Ranged arrow with flight and damage on arrival. | Bow held in the correct hand, draw and release, visible arrow from the bow. |
| Marksman · Q Quick Shot | Fast poke with a shorter commitment than E or R. Keep its current damage role. | Quick bow release and readable arrow flight. |
| Marksman · W Field Dressing | Self-heal with the current movement-friendly behavior. | A clear self-heal cue separate from a shot. |
| Marksman · E Piercing Arrow | Heavy shot with more reach than Q. Keep the current single-target contract. | Heavier draw and distinct arrow and impact. |
| Marksman · R Longshot | Longest-range, high-commitment shot with its own timing and cooldown. | A distinguishable draw, release and long-range arrow. |
| Support · Cleric basic and Q Smite | Magic ranged chip and an offensive spell. | Staff or scepter cast and holy projectile cues distinct from archery. |
| Support · W Renew | Heal the living, injured ally with the lowest health percentage within the configured radius. An empty cast leaves mana and cooldown available. | Healing on the actual recipient and a readable HP change. |
| Support · E Divine Favor | Restore the Cleric's mana. | Self-channel cue and visible mana gain. |
| Support · R Guardian's Blessing | Apply a timed shield to the caster and eligible nearby teammates. The shield absorbs real incoming damage until exhausted or expired. | Distinct protective cue on each actual recipient and readable effect timing. |

Use the existing approved Dawn Scepter as the first Cleric equipment candidate
for ARAM. Validate sword and bow grip through the whole action cycle. Shared
locomotion can use the existing retargeted library. Combat motion should follow
weapon and skill, including windup, release or contact, recovery and interrupt
cleanup. Expose the recipient of heals and shields at gameplay zoom. Cast
feedback follows the accepted action, and impacts follow the confirmed hit or
effect application. Reuse the replicated shield cue. Base Renew's recipient
feedback on its authoritative application so it remains identifiable when
another heal or damage event happens in the same frame.

## Implementation sequence

1. **Trace class identity and weapon choice.** Reproduce all three roles from
   the shipped picker and pin the selected class through join, snapshots, local
   and remote actors and rematch. Log the actual avatar, handheld and action
   profile so a fallback is visible during debugging. Keep valid class-approved
   cosmetics compatible with their action profile.
2. **Fix and verify combat authority.** Use the shared local simulation path.
   Route the ARAM Warrior's basic attacks and Q/E/R through contact resolution
   with a shared, tested reach policy. Retain ordinary target, visibility,
   resource and cooldown checks. Use the same reach for input previews and for
   bot approach. Exercise hostile hero, minion and structure cases where the
   action supports them. Validate Ranger arrow timing and Cleric ally effects.
   Make range or timing adjustments under the ARAM profile and document the
   proposed tuning against the fixed role scenarios.
3. **Match presentation and bot intent.** Resolve art, motion, attachments,
   sounds and cues from the accepted class and action. Let Warrior bots close
   to contact, Ranger bots use ranged openings, and Cleric bots use Renew and
   Blessing when allies can benefit. Reuse the existing bots and action
   dispatch. Update the [class navigator](../hero-code-map.md) if
   implementation moves an affected path or changes kit mechanics.

## Acceptance and evidence

| ID | Pass criteria |
| --- | --- |
| AC1 · Identity | Three native Home-to-match runs verify role, class ID, compatible default equipment, correct 3D actor and matching Q/W/E/R HUD. Changing class before join and restarting or rematching never carries another role's weapon, skills or motion. |
| AC2 · Tank contact | At accepted melee range Warrior basic, Q, E and R reduce an eligible target's authoritative HP and produce contact feedback without spawning a travelling damage projectile. Outside their allowed reach they deal no damage before closing the gap. W restores the wounded Warrior's HP. |
| AC3 · Ranger archery | Basic and damage skills visibly fire arrows from the held bow. Record accepted Q/E/R arrivals, damage and configured range order. Demonstrate one rejected out-of-range attack and a wounded Ranger recovering HP with W. |
| AC4 · Support impact | With both teammates wounded, W heals the eligible ally with the lowest HP percentage. With no eligible injured ally it leaves mana and cooldown available. R grants a timed shield to eligible teammates, the shield absorbs a test hit, and the cue ends on expiry or depletion. E restores the caster's mana. |
| AC5 · Readable combat | At normal desktop match zoom, three short clips or labeled frame strips distinguish sword contact, bow draw/release with arrow flight, and a scepter or staff cast with HP/shield feedback. Record the class, animated action, slot and damage/effect recipient alongside the footage. |
| AC6 · Playable opening | In three brief native ARAM openings, the Warrior trades at melee range, Ranger attacks from behind the wave, and Cleric keeps a wounded teammate in the fight. Use the actual bot-filled bridge match and show at least one correct use of each role's defining action by a bot in a controlled test. |
| AC7 · Regression scope | Verify deterministic ARAM authority cases in a real local practice session, plus existing siege, rematch, input utilities and Verdant combat regressions. Keep packaging and account systems outside this task's implementation scope. |

Build the deterministic authority cases on [the ARAM practice session](../../common/src/offline.rs#L540) and the [existing Cleric bot test](../../common/src/bots.rs#L3313).
Exercise the client through [the native ARAM smoke harness](../../client/src/qa/offline_qa.rs#L151)
or its verified extension. Use one English desktop viewport on Mac and record
the revision and viewport once. Pair real match footage with the checked
snapshot/receipt results. Server tests, isolated animation previews and
ordinary offline-practice tests provide supporting evidence.

## Reproduce the desktop evidence

From the revision under review, build and run the checks on the Mac desktop
with a logged-in graphical session. Use a new directory outside the checkout
for the captures.

```sh
cargo test --locked -p common -p shared --lib
cargo build --locked -p client
python3 scripts/smoke_aram_roles.py --client target/debug/client --evidence /tmp/aram-role-evidence
```

The script uses an isolated client configuration. It runs all three roles
in the same English 1280×720 viewport and checks the four HUD ability IDs at
join and after rematch. Open `frames.html` for the labeled captures and
`evidence.json` for the revision, platform, client hash and receipts.
