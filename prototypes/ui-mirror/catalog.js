// Updated by sync.py --write. Edit the source data first.
const catalog = {
  "heroes": {
    "warrior": {
      "mana": [
        10.0,
        18.0,
        22.0,
        40.0
      ],
      "role": "solo",
      "name": "Warrior",
      "summary": "Hits hard up close and restores his own health.",
      "atlas": 0,
      "row": 0,
      "rows": 5,
      "skills": [
        [
          "Guard Bash",
          "Bashes the selected enemy from a guarded stance at close range."
        ],
        [
          "Battle Rally",
          "Steels yourself, restoring health."
        ],
        [
          "Heroic Strike",
          "A crushing blow with very short reach."
        ],
        [
          "Rampage",
          "Devastating close-range finisher."
        ]
      ]
    },
    "mage": {
      "mana": [
        22.0,
        0.0,
        28.0,
        50.0
      ],
      "role": "mid",
      "name": "Mage",
      "summary": "Bursts down enemies from range and restores mana.",
      "atlas": 0,
      "row": 1,
      "rows": 5,
      "skills": [
        [
          "Arc Bolt",
          "Homing bolt toward a selected enemy."
        ],
        [
          "Mana Surge",
          "Restores mana instantly; no target required."
        ],
        [
          "Frost Lance",
          "Ice shard with strong impact damage."
        ],
        [
          "Pyroblast",
          "Massive fireball with the longest reach in the mage kit."
        ]
      ]
    },
    "ranger": {
      "mana": [
        14.0,
        16.0,
        24.0,
        36.0
      ],
      "role": "carry",
      "name": "Ranger",
      "summary": "Fires rapid shots from the edge of a fight.",
      "atlas": 0,
      "row": 2,
      "rows": 5,
      "skills": [
        [
          "Quick Shot",
          "Very fast arrow with modest damage."
        ],
        [
          "Field Dressing",
          "Patches wounds on the move."
        ],
        [
          "Piercing Arrow",
          "Heavy arrow with extended reach."
        ],
        [
          "Longshot",
          "Sniper shot with the longest reach in the ranger kit."
        ]
      ]
    },
    "cleric": {
      "mana": [
        12.0,
        20.0,
        0.0,
        40.0
      ],
      "role": "support",
      "name": "Cleric",
      "summary": "Heals wounded allies and shields the group",
      "atlas": 0,
      "row": 3,
      "rows": 5,
      "skills": [
        [
          "Smite",
          "Radiant bolt against a selected enemy."
        ],
        [
          "Renew",
          "Heals the ally with the lowest health percentage within 8 units."
        ],
        [
          "Divine Favor",
          "Channels faith into mana."
        ],
        [
          "Guardian's Blessing",
          "Shields you and up to four allies within 8 units for 3 seconds."
        ]
      ]
    },
    "warden": {
      "mana": [
        12.0,
        16.0,
        22.0,
        40.0
      ],
      "role": "jungle",
      "name": "Warden",
      "summary": "Clears jungle camps fast and earns extra gold.",
      "atlas": 0,
      "row": 4,
      "rows": 5,
      "skills": [
        [
          "Feral Swipe",
          "Rakes the selected enemy at close range."
        ],
        [
          "Barkskin",
          "Restores the caster's health."
        ],
        [
          "Hunter's Mark",
          "Throws a spear that damages the selected enemy at medium range."
        ],
        [
          "Primal Maul",
          "Savage finisher for monsters and heroes caught out of lane."
        ]
      ]
    },
    "dawnweaver": {
      "mana": [
        15,
        18,
        24,
        40
      ],
      "role": "mid",
      "name": "Dawnweaver",
      "summary": "Binds enemies, shields allies and fires a beam of light.",
      "atlas": 1,
      "row": 0,
      "rows": 2,
      "skills": [
        [
          "Gleaming Snare",
          "Aimed light binds the first two enemies it hits."
        ],
        [
          "Returning Aegis",
          "A returning light shields you and the allies it passes, out and back."
        ],
        [
          "Luminous Field",
          "Place a slowing field; cast again, or wait, to detonate it."
        ],
        [
          "Horizon Ray",
          "A warned beam that burns hardest along its centre; detonates Radiance marks and applies them again."
        ]
      ]
    },
    "wildspark": {
      "mana": [
        0,
        20,
        24,
        40
      ],
      "role": "carry",
      "name": "Wildspark",
      "summary": "Switches weapons, sets traps and speeds up after takedowns.",
      "atlas": 1,
      "row": 1,
      "rows": 2,
      "skills": [
        [
          "Switchfire",
          "Toggle rapid repeater fire and longer-range rockets that spend Mana."
        ],
        [
          "Shockline",
          "Aimed shot slows and reveals the first enemy hit."
        ],
        [
          "Snapline",
          "Place three traps that arm, then root enemy heroes."
        ],
        [
          "Last Spark",
          "Briefly aim, then launch an accelerating rocket that explodes on the first enemy hero. The blast grows with distance. The hero hit directly takes extra damage based on their missing health."
        ]
      ]
    },
    "cinderforge": {
      "mana": [
        18,
        24,
        24,
        45
      ],
      "role": "solo",
      "name": "Cinderforge",
      "summary": "Forge defenses, raise terrain and lead the charge",
      "atlas": 2,
      "row": 0,
      "rows": 9,
      "skills": [
        [
          "Fault Line",
          "Fracture the ground; a delayed solid pillar rises at the endpoint."
        ],
        [
          "Furnace Breath",
          "Breathe fire while resisting displacement; the final blast applies Brittle."
        ],
        [
          "Anvil Charge",
          "Charge forward; terrain impact knocks up nearby enemies."
        ],
        [
          "Mountain Echo",
          "Call an incoming colossus; recast nearby to redirect it and knock enemies up."
        ]
      ]
    },
    "edgeweaver": {
      "mana": [
        16,
        20,
        18,
        40
      ],
      "role": "solo",
      "name": "Edgeweaver",
      "summary": "Strike directional vitals and parry decisive blows",
      "atlas": 2,
      "row": 1,
      "rows": 9,
      "skills": [
        [
          "Edge Lunge",
          "Lunge and strike the nearest enemy; a hit refunds part of the cooldown."
        ],
        [
          "Mirror Guard",
          "Parry damage and control, then counterattack; blocked immobilization empowers the counter."
        ],
        [
          "Twin Tempo",
          "Empower two attacks: the first slows, the second deals critical damage."
        ],
        [
          "Fourfold Duel",
          "Expose four directional vitals; complete the challenge to create an allied healing field."
        ]
      ]
    },
    "stormfist": {
      "mana": [
        50,
        50,
        50,
        0
      ],
      "role": "jungle",
      "name": "Stormfist",
      "summary": "Energy fighter with linked dashes and a chain kick",
      "atlas": 2,
      "row": 2,
      "rows": 9,
      "skills": [
        [
          "Echo Strike",
          "Mark the first enemy hit; recast to dash to that exact target."
        ],
        [
          "Anchor Step",
          "Leap to an ally or place a short-lived anchor; recast for lifesteal."
        ],
        [
          "Thunder Pulse",
          "Damage and reveal nearby enemies; recast to slow those victims."
        ],
        [
          "Thunder Kick",
          "Kick an enemy away, damaging and lifting other enemies along its path."
        ]
      ]
    },
    "veilstalker": {
      "mana": [
        18,
        18,
        20,
        45
      ],
      "role": "jungle",
      "name": "Veilstalker",
      "summary": "Hidden hunter with prepared curses and a retreating finisher",
      "atlas": 2,
      "row": 3,
      "rows": 9,
      "skills": [
        [
          "Thorn Volley",
          "Launch a marking spike followed by up to three priority-target recasts."
        ],
        [
          "Patient Curse",
          "Curse a visible target; let the mark mature before hitting to charm and weaken it."
        ],
        [
          "Shadow Lash",
          "Whip a nearby target and gain speed; shroud empowers the approach."
        ],
        [
          "Nightfall",
          "Strike a frontal area, execute wounded enemies and retreat while briefly untargetable."
        ]
      ]
    },
    "emberveil": {
      "mana": [
        20,
        18,
        24,
        40
      ],
      "role": "mid",
      "name": "Emberveil",
      "summary": "Returning orb, charm and a sequence of fiery dashes",
      "atlas": 2,
      "row": 4,
      "rows": 9,
      "skills": [
        [
          "Wandering Ember",
          "Send an orb out and back to your moving position; the return deals true damage."
        ],
        [
          "Kindled Wisps",
          "Gain speed and launch three guided flames at nearby enemies."
        ],
        [
          "Heart Tether",
          "The first enemy hit walks helplessly toward you."
        ],
        [
          "Flame Dance",
          "Dash and fire guided bolts; up to three casts, with a bounded takedown refund."
        ]
      ]
    },
    "orbitwright": {
      "mana": [
        16,
        24,
        20,
        45
      ],
      "role": "mid",
      "name": "Orbitwright",
      "summary": "Control the battlefield through one persistent orb",
      "atlas": 2,
      "row": 5,
      "rows": 9,
      "skills": [
        [
          "Orbital Command",
          "Move your persistent orb, damaging enemies along its path."
        ],
        [
          "Orbital Field",
          "At the orb, burst damage and create a field that hastens allies and slows enemies."
        ],
        [
          "Orbital Guard",
          "Send the orb to an ally, damaging the path and granting a shield and defensive aura."
        ],
        [
          "Orbital Collapse",
          "After a visible delay, the orb damages and pulls nearby enemies inward."
        ]
      ]
    },
    "riftshot": {
      "mana": [
        14,
        18,
        25,
        45
      ],
      "role": "carry",
      "name": "Riftshot",
      "summary": "Accurate shots, detonation marks and a blink",
      "atlas": 2,
      "row": 6,
      "rows": 9,
      "skills": [
        [
          "Rift Needle",
          "First-hit shot applies attack effects and reduces your active cooldowns on hit."
        ],
        [
          "Rift Seal",
          "Mark the first hero or structure; only your own attack or spell can detonate it."
        ],
        [
          "Rift Step",
          "Blink to a legal location. Fire only at a nearby visible enemy hero carrying your Rift Seal."
        ],
        [
          "Horizon Wave",
          "Wind up a piercing arena-range wave; non-heroes take reduced damage."
        ]
      ]
    },
    "chainkeeper": {
      "mana": [
        22,
        24,
        20,
        45
      ],
      "role": "support",
      "name": "Chainkeeper",
      "summary": "Hook enemies, rescue allies and collect souls",
      "atlas": 2,
      "row": 7,
      "rows": 9,
      "skills": [
        [
          "Iron Hook",
          "Catch and hold the first enemy, then recast to approach the hooked target."
        ],
        [
          "Guiding Lantern",
          "Place a shielding lantern; a nearby ally can explicitly interact to travel to you."
        ],
        [
          "Chain Sweep",
          "Sweep enemies in your aimed direction; attacks charge while you wait."
        ],
        [
          "Iron Boundary",
          "Raise five boundary segments; each breaks on enemy contact and slows its victim."
        ]
      ]
    },
    "frostguard": {
      "mana": [
        18,
        20,
        24,
        45
      ],
      "role": "support",
      "name": "Frostguard",
      "summary": "Protect allies and intercept incoming projectiles",
      "atlas": 2,
      "row": 8,
      "rows": 9,
      "skills": [
        [
          "Winter Shard",
          "Slow the first enemy and apply Concussion; allied attacks complete the stun."
        ],
        [
          "Sheltering Leap",
          "Leap to an allied hero or minion; protect yourself and the ally."
        ],
        [
          "Northwall",
          "Intercept incoming frontal projectiles: negate the first and reduce later hits."
        ],
        [
          "Winter Divide",
          "Raise a fissure that knocks up enemies and leaves a slowing trail."
        ]
      ]
    },
    "adventurer": {
      "mana": [
        12,
        20,
        18,
        28
      ],
      "role": "jungle",
      "name": "Adventurer",
      "summary": "Stuns an enemy and strikes from behind.",
      "atlas": 3,
      "row": 0,
      "rows": 1,
      "skills": [
        [
          "Deadly Blow",
          "A quick close-range dagger strike."
        ],
        [
          "Bluff",
          "Stun a nearby enemy hero for 1 second. They keep their facing."
        ],
        [
          "Backstab",
          "Strike for 2.5x damage from behind an enemy hero."
        ],
        [
          "Lethal Blow",
          "A heavy close-range dagger strike; 1.5x damage from behind an enemy hero."
        ]
      ]
    }
  },
  "looks": [
    {
      "slug": "agnes",
      "name": "Agnes",
      "author": "Polygonal-Mind",
      "license": "CC0"
    },
    {
      "slug": "anna",
      "name": "Anna",
      "author": "Polygonal-Mind",
      "license": "CC0"
    },
    {
      "slug": "megan-the-fox",
      "name": "MeganTheFox",
      "author": "Polygonal-Mind",
      "license": "CC0"
    },
    {
      "slug": "lady-koi",
      "name": "LadyKoi",
      "author": "Polygonal-Mind",
      "license": "CC0"
    },
    {
      "slug": "good-knight",
      "name": "GoodKnight",
      "author": "Polygonal-Mind",
      "license": "CC0"
    },
    {
      "slug": "crowley",
      "name": "Crowley",
      "author": "Polygonal-Mind",
      "license": "CC0"
    },
    {
      "slug": "cyberpal",
      "name": "Cyberpal",
      "author": "Polygonal-Mind",
      "license": "CC0"
    },
    {
      "slug": "sport-mecha",
      "name": "SportMecha",
      "author": "Polygonal-Mind",
      "license": "CC0"
    }
  ],
  "items": [
    {
      "id": "ember_blade",
      "name": "Ember Blade",
      "cost": 80,
      "description": "+12% damage"
    },
    {
      "id": "swift_grip",
      "name": "Swift Grip",
      "cost": 80,
      "description": "+12% basic attack and Q rate"
    },
    {
      "id": "trail_boots",
      "name": "Trail Boots",
      "cost": 80,
      "description": "+8% movement speed"
    },
    {
      "id": "vitality_gem",
      "name": "Vitality Gem",
      "cost": 80,
      "description": "+30 maximum HP"
    },
    {
      "id": "focus_charm",
      "name": "Focus Charm",
      "cost": 100,
      "description": "+20 mana / +10% W E R haste"
    },
    {
      "id": "guardian_crest",
      "name": "Guardian Crest",
      "cost": 120,
      "description": "+15 maximum HP / +6% damage"
    },
    {
      "id": "crit_shard",
      "name": "Crit Shard",
      "cost": 150,
      "description": "+10% critical chance"
    },
    {
      "id": "siphon_stone",
      "name": "Siphon Stone",
      "cost": 150,
      "description": "+6% basic lifesteal"
    },
    {
      "id": "windrunner_boots",
      "name": "Windrunner Boots",
      "cost": 600,
      "description": "+16% movement / +22% attack speed"
    },
    {
      "id": "duelist_edge",
      "name": "Duelist Edge",
      "cost": 700,
      "description": "+24% damage / +20% critical chance"
    },
    {
      "id": "vampiric_fang",
      "name": "Vampiric Fang",
      "cost": 700,
      "description": "+22% damage / +14% basic lifesteal"
    },
    {
      "id": "arcane_focus",
      "name": "Arcane Focus",
      "cost": 650,
      "description": "+60 HP / +60 mana / +25% spell haste"
    },
    {
      "id": "bulwark",
      "name": "Bulwark",
      "cost": 650,
      "description": "+120 HP / +10% damage"
    },
    {
      "id": "tempest_blade",
      "name": "Tempest Blade",
      "cost": 1400,
      "description": "+40% damage / +35% attack speed / +30% critical chance"
    },
    {
      "id": "bloodreaver",
      "name": "Bloodreaver",
      "cost": 1500,
      "description": "+90 HP / +38% damage / +22% basic lifesteal"
    },
    {
      "id": "aether_crown",
      "name": "Aether Crown",
      "cost": 1400,
      "description": "+100 HP / +100 mana / +30% damage / +35% spell haste"
    }
  ]
};
