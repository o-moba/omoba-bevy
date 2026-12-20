# Hero code map

Start with the class row. The class link opens its role, base stats, growth, and
default Q/W/E/R order. The runtime links point to the branches that apply those
abilities. The tests column gives focused examples to start with.

## Shared entry points

- **Class IDs and roles** come from [`HeroClass`](../shared/src/lib.rs#L195) and the [hero catalog](../shared/assets/catalog/heroes.json). The class order in this guide follows the catalog.
- **Online and offline casts** pass through the [server packet dispatch](../server/src/runtime/dispatch.rs#L434) and [offline practice](../common/src/offline.rs#L187) into [shared combat commands](../common/src/command.rs#L78). The five legacy kits use [`handle_cast_request`](../common/src/sim/cast.rs#L87). Equipped kits use [`skills::cast`](../common/src/skills/mod.rs#L926), which resolves the skill equipped in the requested slot.
- **Equipped kits** use the [frozen core presets](../shared/src/loadout.rs#L325) and [skill catalog](../shared/assets/catalog/skills.json). The [hero catalog loader](../shared/src/catalog.rs#L295) checks each default kit against its preset. For a Workshop recipe, trace the equipped skill's [`SkillEffect`](../shared/src/loadout.rs#L599) or [`Technique`](../shared/src/loadout.rs#L554) to the handler. Follow [the effect tick](../common/src/skills/mod.rs#L1241) and [advanced ticking](../common/src/skills/advanced.rs#L1889) for effects that arm, move, or expire after a cast.
- **Basic attacks** use the [class attack definitions](../shared/src/lib.rs#L136), [attack admission](../common/src/basic_attack.rs), and [shared hit hooks](../common/src/skills/mod.rs#L744).
- **Shard Causeway** uses the full playable roster for the local player. The [join and rematch test](../common/src/offline/tests/aram_role_tests.rs) checks each class's default avatar, equipment, and kit on the bridge.

## Legacy classes

Q/W/E/R are authored inline in each hero record. Unit-target casts share
visibility and target admission. Warrior uses the timed [melee contact path](../common/src/aram.rs) in Classic
and ARAM. Ranger uses the timed arrow release path in ARAM. Self and ally utility
effects use the utility branch of the cast handler.

| Class | Draft role | Mechanics in the simulation | Focused tests |
| --- | --- | --- | --- |
| [Warrior / Воин](../shared/assets/catalog/heroes.json#L5) | Solo | Basic and Q/E/R use [timed melee contact](../common/src/aram.rs) in Classic and ARAM within 4 units plus target radius. Q is Guard Bash. W restores HP and emits a receipt for actual healing. | [Contact, whiffs and siege](../common/src/offline/tests/aram_role_tests.rs), [cooldowns and healing](../server/src/tests/cast.rs) |
| [Mage / Маг](../shared/assets/catalog/heroes.json#L82) | Mid | Q/E/R [targeted spells](../common/src/sim/cast.rs#L202), W [mana restore](../common/src/sim/cast.rs#L168). | [Class kit values](../server/src/tests/cast.rs#L152), [Mage bot mana use](../common/src/bots.rs#L3238) |
| [Ranger / Следопыт](../shared/assets/catalog/heroes.json#L159) | Carry | Basic and Q/E/R [release arrows after a visible draw](../client/src/held_weapons/aram_bow.rs) in ARAM. W restores HP. | [ARAM release and arrival](../common/src/offline/tests/aram_role_tests.rs), [Field Dressing while moving](../client/src/combat/tests.rs#L2250) |
| [Cleric / Жрец](../shared/assets/catalog/heroes.json#L236) | Support | Dawn Scepter by default in ARAM. Q deals holy damage, W [confirms the actual recipient of Renew](../common/src/sim/cast.rs), E restores mana, and R shields the caster and nearby allies. | [ARAM recipient, shield absorption and expiry](../common/src/offline/tests/aram_role_tests.rs) |
| [Warden / Хранитель](../shared/assets/catalog/heroes.json#L313) | Jungle | Q/E/R [targeted strikes](../common/src/sim/cast.rs#L202), W [self-heal](../common/src/sim/cast.rs#L164), Forest Tracker [increases neutral damage](../common/src/sim/neutrals.rs#L47) and [camp gold with standard XP](../shared/src/jungle.rs#L50). | [Forest Tracker rewards](../common/src/neutrals/tests.rs#L535), [side-swapped jungle opening](../common/src/bots/jungle_opening_test.rs#L123) |

### Contact and bow timing

[Shared combat timings](../shared/src/aram.rs) give Warrior a 4-unit contact
band across basic attacks and Q/E/R in both modes, with the target radius
added. Basic/Q/E/R windups are 140/130/220/380 ms. The three abilities retain
Magic mitigation in Classic and Physical mitigation on the bridge. In ARAM,
Ranger retains the catalogue's
24/34/40-unit rank-one Q/E/R reaches with 160/320/520 ms draws, compared
with 220 ms for a basic attack. The heavier E arrow flies at 38 units/s,
the quicker Q arrow at 48, and the long-range R at 57. These timings keep the
sword swing, bow draw, projectile arrival and hit receipts legible without
changing mana costs, damage values or cooldowns. Cleric uses the existing
shield display, which reads authoritative remaining strength and time.

## Equipped classes

The Q/W/E/R data link opens the first of the four default skill records.
Several techniques span cast-time setup, ticking, hit hooks, or an ally action.

| Class | Draft role | Q/W/E/R data | Mechanics in the simulation | Focused tests |
| --- | --- | --- | --- | --- |
| [Dawnweaver / Ткач рассвета](../shared/assets/catalog/heroes.json#L390) | Mid | [Gleaming Snare through Horizon Ray](../shared/assets/catalog/skills.json#L6) | Q [bolt](../common/src/skills/mod.rs#L1278), W [returning shield](../common/src/skills/mod.rs#L1349), E [field](../common/src/skills/mod.rs#L1402) and [recast](../common/src/skills/mod.rs#L980), R [beam](../common/src/skills/mod.rs#L1414), [Radiance](../common/src/skills/mod.rs#L696). | [Dawnweaver regressions](../common/src/skills/dawnweaver_tests.rs) |
| [Wildspark / Дикая искра](../shared/assets/catalog/heroes.json#L431) | Carry | [Switchfire through Last Spark](../shared/assets/catalog/skills.json#L86) | Q [weapon switch](../common/src/skills/mod.rs#L1088), W [bolt](../common/src/skills/mod.rs#L1278), E [trap line](../common/src/skills/mod.rs#L1424), R [warning before launch](../common/src/skills/mod.rs#L1675) and [flight and impact](../common/src/skills/mod.rs#L1503), [Momentum](../common/src/skills/mod.rs#L1773). | [Last Spark warning and dodge](../common/src/skills/wildspark_tests.rs#L71), [direct-hit damage](../common/src/skills/wildspark_tests.rs#L23) |
| [Cinderforge / Горнило](../shared/assets/catalog/heroes.json#L472) | Solo | [Fault Line through Mountain Echo](../shared/assets/catalog/skills.json#L178) | Q [temporary terrain](../common/src/skills/advanced.rs#L667), W [cone warning and blast](../common/src/skills/advanced.rs#L1224), E [charge](../common/src/skills/advanced.rs#L701), R [returning colossus](../common/src/skills/advanced.rs#L1443), [Tempered](../common/src/skills/advanced.rs#L2276). | [Pillar and charge](../common/src/skills/roster_tests.rs#L765), [Furnace Breath](../common/src/skills/roster_tests.rs#L812) |
| [Edgeweaver / Клинок граней](../shared/assets/catalog/heroes.json#L513) | Solo | [Edge Lunge through Fourfold Duel](../shared/assets/catalog/skills.json#L258) | Q [lunge](../common/src/skills/advanced.rs#L753), W [parry](../common/src/skills/advanced.rs#L769), E [paired strikes](../common/src/skills/advanced.rs#L1730), R [duel and vital points](../common/src/skills/advanced.rs#L2061), [Vitals](../common/src/skills/advanced.rs#L1738). | [Parry](../common/src/skills/roster_tests.rs#L358), [four-sided duel](../common/src/skills/roster_tests.rs#L400) |
| [Stormfist / Грозовой кулак](../shared/assets/catalog/heroes.json#L554) | Jungle | [Echo Strike through Thunder Kick](../shared/assets/catalog/skills.json#L338) | Q [projectile and follow-up](../common/src/skills/advanced.rs#L1401), W [guard leap and anchor](../common/src/skills/advanced.rs#L789), E [reveal pulse](../common/src/skills/advanced.rs#L841), R [chain kick](../common/src/skills/advanced.rs#L876), [Flow](../common/src/skills/advanced.rs#L1698). | [Echo follow-up and Flow](../common/src/skills/roster_tests.rs#L463), [Anchor Step](../common/src/skills/roster_tests.rs#L528) |
| [Veilstalker / Сумрачный ловец](../shared/assets/catalog/heroes.json#L595) | Jungle | [Thorn Volley through Nightfall](../shared/assets/catalog/skills.json#L421) | Q [volley and recast](../common/src/skills/advanced.rs#L1373), W [curse](../common/src/skills/advanced.rs#L890), E [lash](../common/src/skills/advanced.rs#L900), R [execute and retreat](../common/src/skills/advanced.rs#L919), [Shroud](../common/src/skills/advanced.rs#L1968). | [Shroud](../common/src/skills/roster_tests.rs#L719), [prepared curse](../common/src/skills/roster_tests.rs#L752) |
| [Emberveil / Огненная вуаль](../shared/assets/catalog/heroes.json#L636) | Mid | [Wandering Ember through Flame Dance](../shared/assets/catalog/skills.json#L501) | Q [returning orb](../common/src/skills/advanced.rs#L1345), W/R [wisps and dash](../common/src/skills/advanced.rs#L942), E [charm on hit](../common/src/skills/advanced.rs#L1482), [Essence](../common/src/skills/advanced.rs#L2172). | [Return orb](../common/src/skills/roster_tests.rs#L432), [charm](../common/src/skills/roster_tests.rs#L442) |
| [Orbitwright / Мастер орбиты](../shared/assets/catalog/heroes.json#L677) | Mid | [Orbital Command through Orbital Collapse](../shared/assets/catalog/skills.json#L581) | Q/E [orb movement and attachment](../common/src/skills/advanced.rs#L991), W/R [field and collapse at orb position](../common/src/skills/advanced.rs#L1017), [orb travel and leash](../common/src/skills/advanced.rs#L1980), [Clockwork](../common/src/skills/advanced.rs#L1711). | [Orb travel, guard and field](../common/src/skills/roster_tests.rs#L580), [Clockwork](../common/src/skills/roster_tests.rs#L1477) |
| [Riftshot / Разломный стрелок](../shared/assets/catalog/heroes.json#L718) | Carry | [Rift Needle through Horizon Wave](../shared/assets/catalog/skills.json#L661) | Q [on-hit bolt](../common/src/skills/advanced.rs#L1326), W [seal application](../common/src/skills/advanced.rs#L1316) and [detonation](../common/src/skills/advanced.rs#L1566), E [blink and shot](../common/src/skills/advanced.rs#L942) only against [visible targets with the caster’s Seal](../common/src/skills/advanced.rs#L197), R [piercing wave](../common/src/skills/advanced.rs#L1357), [Resonance](../common/src/skills/advanced.rs#L1687). | [Seal and structures](../common/src/skills/roster_tests.rs#L81), [Rift Step landing and shot](../common/src/skills/roster_tests.rs#L1310), [invalid Seals](../common/src/skills/roster_tests.rs#L1336) |
| [Chainkeeper / Хранитель цепей](../shared/assets/catalog/heroes.json#L759) | Support | [Iron Hook through Iron Boundary](../shared/assets/catalog/skills.json#L741) | Q [hook cast](../common/src/skills/advanced.rs#L619) and [pull](../common/src/skills/advanced.rs#L1401), W [lantern placement](../common/src/skills/advanced.rs#L1043) and [ally interaction](../common/src/skills/advanced.rs#L2231), E [sweep](../common/src/skills/advanced.rs#L1058), R [cage](../common/src/skills/advanced.rs#L1069), [Souls](../common/src/skills/advanced.rs#L2153). | [Lantern interaction](../common/src/skills/roster_tests.rs#L704), [hook pull](../common/src/skills/roster_tests.rs#L1278) |
| [Frostguard / Ледяной бастион](../shared/assets/catalog/heroes.json#L800) | Support | [Winter Shard through Winter Divide](../shared/assets/catalog/skills.json#L821) | Q [concussive bolt](../common/src/skills/advanced.rs#L1397), W [ally leap and shield](../common/src/skills/advanced.rs#L789), E [wall interception](../common/src/skills/advanced.rs#L1833), R [fissure resolution](../common/src/skills/advanced.rs#L1260), [Concussion](../common/src/skills/advanced.rs#L1514). | [Interception](../common/src/skills/roster_tests.rs#L174), [Sheltering Leap](../common/src/skills/roster_tests.rs#L291) |
| [Adventurer / Авантюрист](../shared/assets/catalog/heroes.json#L841) | Jungle | [Deadly Blow through Lethal Blow](../shared/assets/catalog/skills.json#L901) | Q/W/E/R [dagger dispatch](../common/src/skills/dagger.rs#L51), W [stuns while preserving target facing](../common/src/skills/dagger.rs#L141), E/R [rear damage multipliers](../common/src/skills/dagger.rs#L168), [rear basic bonus](../common/src/skills/dagger.rs#L37). | [Bluff and facing](../common/src/skills/dagger/tests.rs#L69), [flank and Backstab](../common/src/skills/dagger/tests.rs#L174) |

## Related files

| What you are changing | Start here |
| --- | --- |
| Cast visuals, weapon flash, audio and animation profile | [Skill presentation registry](../client/assets/config/skills.skillfx), [presentation loader](../client/src/skill_presentation.rs#L532), [cosmetics guide](combat-cosmetics.md) |
| Class names and ability tooltips | [Russian class names](../client/i18n/ru/hero.json), ability translations in [English](../client/i18n/en/ability.json), [Russian](../client/i18n/ru/ability.json), and [Simplified Chinese](../client/i18n/zh-Hans/ability.json) |
| Default Set 01 character models and thumbnails | [Class-to-avatar mapping](../shared/src/lib.rs#L281), [avatar manifest](../client/assets/avatars/manifest.json#L143), [hero portraits](../client/assets/ui/hero-portraits/README.md), [thumbnail selection](../client/src/passport.rs#L276) |
| Animated face display and creator submissions | [SDK face workflow](animated-faces.md), [bundled faces](../client/assets/faces/defaults.json), [face controls](../client/src/frontend/collection/face.rs), [local material binding](../client/src/world/face.rs) |
| Character, skin, and handheld authoring requirements | [Hero design source](../shared/assets/catalog/hero-designs.source.json), [hero design policy](hero-designs.md) and [game contract](../shared/assets/catalog/game-contract.json) |
| Balance probes and how to run them | [Balance tuning](balance-tuning.md), [launch roster playtest](launch-roster.md), and the [forty-eight-slot execution test](../common/src/skills/roster_tests.rs#L1408) |

If a link has moved, search for the ability ID in the catalog and the effect or
technique name in `common/src/skills`. Update the affected row when moving a
handler or adding a class.
