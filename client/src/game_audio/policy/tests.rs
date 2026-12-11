use super::*;
use shared::combat::CombatEntity;

fn local() -> LocalState {
    LocalState {
        id: 7,
        position: Vec3::ZERO,
        alive: true,
        level: 1,
        team: Team::Green,
    }
}

fn event(id: u64, style: ProjectileStyle) -> CombatEvent {
    CombatEvent {
        id,
        source: CombatEntity {
            kind: CombatEntityKind::Player,
            id: 7,
        },
        target: CombatEntity {
            kind: CombatEntityKind::Player,
            id: 8,
        },
        amount: 10.0,
        style,
        ..Default::default()
    }
}

fn has(cues: &[Candidate], cue: AudioCue) -> bool {
    cues.iter().any(|candidate| candidate.cue == cue)
}

#[test]
fn vital_break_cue_is_confirmed_once_and_never_a_kill_cue() {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    let mut receipt = event(1, ProjectileStyle::Standard);
    receipt.near_lethal = true;
    let cues = cursor
        .accept(
            (1, 1),
            &GameState::Running,
            Some(local()),
            &[receipt.clone()],
        )
        .1;
    assert!(has(&cues, AudioCue::VitalBreak));
    assert!(!has(&cues, AudioCue::Kill));
    assert!(
        cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                &[receipt.clone()]
            )
            .1
            .is_empty()
    );
    receipt.id = 2;
    receipt.amount = 0.0;
    assert!(!has(
        &cursor
            .accept((1, 1), &GameState::Running, Some(local()), &[receipt])
            .1,
        AudioCue::VitalBreak
    ));
}

#[test]
fn packaged_manifest_has_every_safe_stable_cue() {
    let catalog = CueCatalog::parse(include_str!("../../../assets/audio/manifest.json")).unwrap();
    assert_eq!(catalog.cues.len(), AudioCue::ALL.len());
    for cue in AudioCue::ALL {
        assert!(catalog.cues.contains_key(cue.id()));
    }
    assert_eq!(catalog.music.path, "audio/music/arena.ogg");
}

#[test]
fn catalog_rejects_paths_outside_the_packaged_audio_namespace() {
    for path in [
        "audio/sfx/../secret.ogg",
        "audio/sfx/a/b.ogg",
        "https://host/test.ogg",
        "/audio/sfx/a.ogg",
        "audio/sfx/a.ogg?url=x",
        "audio/sfx/a.wav",
        "audio/sfx/.ogg",
        "audio/sfx/a\\b.ogg",
    ] {
        assert!(
            validate_asset(
                &CueAsset {
                    path: path.into(),
                    gain: 1.0
                },
                "audio/sfx/"
            )
            .is_err(),
            "{path}"
        );
    }
    for gain in [f32::NAN, f32::INFINITY, -1.0, 1.1] {
        assert!(
            validate_asset(
                &CueAsset {
                    path: "audio/sfx/test.ogg".into(),
                    gain
                },
                "audio/sfx/"
            )
            .is_err()
        );
    }
}

#[test]
fn catalog_rejects_unknown_versions_and_incomplete_or_unknown_cues() {
    let mut json: serde_json::Value =
        serde_json::from_str(include_str!("../../../assets/audio/manifest.json")).unwrap();
    json["version"] = 2.into();
    assert!(CueCatalog::parse(&json.to_string()).is_err());
    json["version"] = 1.into();
    let value = json["cues"]
        .as_object_mut()
        .unwrap()
        .remove("melee")
        .unwrap();
    assert!(CueCatalog::parse(&json.to_string()).is_err());
    json["cues"]["future_cue"] = value;
    assert!(CueCatalog::parse(&json.to_string()).is_err());
}

#[test]
fn repeated_snapshots_and_duplicate_receipts_play_once_and_baseline_reconnects() {
    let mut cursor = EventCursor::default();
    let first = event(1, ProjectileStyle::Arrow);
    assert!(
        cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                std::slice::from_ref(&first)
            )
            .1
            .is_empty()
    );
    let second = event(2, ProjectileStyle::Arrow);
    let cues = cursor
        .accept(
            (1, 1),
            &GameState::Running,
            Some(local()),
            &[first, second.clone(), second.clone()],
        )
        .1;
    assert_eq!(cues.len(), 1);
    assert!(has(&cues, AudioCue::Arrow));
    assert!(
        cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                std::slice::from_ref(&second)
            )
            .1
            .is_empty()
    );
    cursor.accept((1, 1), &GameState::Running, None, &[]);
    assert!(
        cursor
            .accept((1, 1), &GameState::Running, Some(local()), &[second])
            .1
            .is_empty()
    );
    let mut replacement = local();
    replacement.id = 99;
    assert!(
        cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(replacement),
                &[event(3, ProjectileStyle::Arcane)]
            )
            .1
            .is_empty()
    );
}

#[test]
fn every_authoritative_style_selects_its_palette_cue() {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    for (index, (style, expected)) in [
        (ProjectileStyle::Standard, AudioCue::Melee),
        (ProjectileStyle::Crescent, AudioCue::Melee),
        (ProjectileStyle::Arrow, AudioCue::Arrow),
        (ProjectileStyle::Arcane, AudioCue::Arcane),
        (ProjectileStyle::Holy, AudioCue::Holy),
        (ProjectileStyle::CasterBolt, AudioCue::Caster),
        (ProjectileStyle::TowerBolt, AudioCue::Tower),
    ]
    .into_iter()
    .enumerate()
    {
        let cues = cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                &[event(index as u64 + 1, style)],
            )
            .1;
        assert_eq!(cues.len(), 1);
        assert!(has(&cues, expected));
    }
}

#[test]
fn invalid_damage_and_far_away_hits_are_consumed_without_late_replay() {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    // Another hero's hit far away. The local hero's own hits are heard wherever they land.
    let mut hit = event(1, ProjectileStyle::Arrow);
    hit.source.id = 9;
    hit.x = 100.0;
    assert!(
        cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                std::slice::from_ref(&hit)
            )
            .1
            .is_empty()
    );
    hit.x = 0.0;
    assert!(
        cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                std::slice::from_ref(&hit)
            )
            .1
            .is_empty()
    );
    for (index, amount) in [0.0, -1.0, f32::NAN, f32::INFINITY].into_iter().enumerate() {
        hit.id = index as u64 + 2;
        hit.amount = amount;
        assert!(
            cursor
                .accept(
                    (1, 1),
                    &GameState::Running,
                    Some(local()),
                    std::slice::from_ref(&hit)
                )
                .1
                .is_empty()
        );
    }
    hit.id = 99;
    hit.amount = 10.0;
    hit.target.kind = CombatEntityKind::Unknown;
    assert!(
        cursor
            .accept((1, 1), &GameState::Running, Some(local()), &[hit])
            .1
            .is_empty()
    );
}

#[test]
fn damage_position_uses_simulation_ground_plane_in_both_visual_modes() {
    assert_eq!(distance_gain(Vec3::ZERO, Vec3::new(0.0, 100.0, 0.0)), 1.0);
    assert_eq!(distance_gain(Vec3::ZERO, Vec3::new(36.0, 0.0, 0.0)), 0.0);
    assert_eq!(distance_gain(Vec3::ZERO, Vec3::new(0.0, 0.0, 36.0)), 0.0);
    assert!((distance_gain(Vec3::ZERO, Vec3::new(21.0, 0.0, 0.0)) - 0.25).abs() < 0.001);
    assert_eq!(distance_gain(Vec3::splat(f32::NAN), Vec3::ZERO), 0.0);
}

#[test]
fn death_receipt_and_health_transition_coalesce_then_respawn_and_level_emit_once() {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    let mut killed = event(1, ProjectileStyle::CasterBolt);
    killed.source = CombatEntity {
        kind: CombatEntityKind::Minion,
        id: 7,
    };
    killed.target.id = 7;
    killed.killed = true;
    let dead = LocalState {
        alive: false,
        ..local()
    };
    let cues = cursor
        .accept(
            (1, 1),
            &GameState::Running,
            Some(dead),
            std::slice::from_ref(&killed),
        )
        .1;
    assert_eq!(
        cues.iter().filter(|cue| cue.cue == AudioCue::Death).count(),
        1
    );
    assert!(!has(&cues, AudioCue::Kill));
    assert!(
        cursor
            .accept((1, 1), &GameState::Running, Some(dead), &[killed])
            .1
            .is_empty()
    );
    let leveled = LocalState {
        level: 3,
        ..local()
    };
    let cues = cursor
        .accept((1, 1), &GameState::Running, Some(leveled), &[])
        .1;
    assert!(has(&cues, AudioCue::Respawn));
    assert!(has(&cues, AudioCue::LevelUp));
    assert!(
        cursor
            .accept((1, 1), &GameState::Running, Some(leveled), &[])
            .1
            .is_empty()
    );
}

#[test]
fn kill_confirmation_requires_typed_local_player_and_player_victim() {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    let mut killed = event(1, ProjectileStyle::Arcane);
    killed.killed = true;
    assert!(has(
        &cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                std::slice::from_ref(&killed)
            )
            .1,
        AudioCue::Kill
    ));
    killed.id = 2;
    killed.source.kind = CombatEntityKind::Minion;
    assert!(!has(
        &cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                std::slice::from_ref(&killed)
            )
            .1,
        AudioCue::Kill
    ));
    killed.id = 3;
    killed.source.kind = CombatEntityKind::Player;
    killed.target.kind = CombatEntityKind::Neutral;
    assert!(!has(
        &cursor
            .accept((1, 1), &GameState::Running, Some(local()), &[killed])
            .1,
        AudioCue::Kill
    ));
}

#[test]
fn match_transitions_announce_once_without_new_epoch_or_round_history_replay() {
    let mut cursor = EventCursor::default();
    cursor.accept(
        (1, 1),
        &GameState::Starting { countdown_ms: 100 },
        None,
        &[],
    );
    assert!(has(
        &cursor
            .accept((1, 1), &GameState::Running, Some(local()), &[])
            .1,
        AudioCue::MatchStart
    ));
    let victory = GameState::Victory {
        winner: Team::Green.into(),
    };
    assert!(has(
        &cursor.accept((1, 1), &victory, Some(local()), &[]).1,
        AudioCue::Victory
    ));
    assert!(
        cursor
            .accept((1, 1), &victory, Some(local()), &[])
            .1
            .is_empty()
    );
    let cues = cursor
        .accept(
            (1, 2),
            &GameState::Running,
            Some(local()),
            &[event(1, ProjectileStyle::Arrow)],
        )
        .1;
    assert_eq!(cues.len(), 1);
    assert!(has(&cues, AudioCue::MatchStart));
    assert!(
        cursor
            .accept(
                (2, 1),
                &GameState::Running,
                Some(local()),
                &[event(1, ProjectileStyle::Arrow)]
            )
            .1
            .is_empty()
    );
    assert!(has(
        &cursor
            .accept(
                (2, 1),
                &GameState::Victory {
                    winner: Team::Blue.into()
                },
                Some(local()),
                &[]
            )
            .1,
        AudioCue::Defeat
    ));
}

#[test]
fn rate_budget_bounds_bursts_per_cue_per_frame_and_total_voices() {
    let mut budget = RateBudget::default();
    assert!(budget.allow(AudioCue::Arrow, 1.0, 0, 0));
    assert!(!budget.allow(AudioCue::Arrow, 1.01, 1, 1));
    for (frame, cue) in [AudioCue::Arcane, AudioCue::Holy, AudioCue::Melee]
        .into_iter()
        .enumerate()
    {
        assert!(budget.allow(cue, 1.01, frame + 1, frame + 1));
    }
    assert!(!budget.allow(AudioCue::Tower, 1.02, 4, 0));
    assert!(!budget.allow(AudioCue::Tower, 2.0, 0, MAX_FRAME_CUES));
    assert!(!budget.allow(AudioCue::Tower, 2.0, MAX_VOICES, 0));
    assert!(budget.allow(AudioCue::Tower, 2.0, 0, 0));
    assert!(budget.allow(AudioCue::Arrow, 2.0, 1, 1));
}

#[test]
fn pending_sources_without_device_have_short_deadline_and_effects_absolute_limit() {
    assert!(!expired(0.29, false));
    assert!(expired(0.3, false));
    assert!(!expired(0.3, true));
    assert!(!expired(3.99, true));
    assert!(expired(4.0, true));
}

#[test]
fn trap_receipt_plays_once_only_after_confirmed_trigger() {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    let mut trigger = event(1, ProjectileStyle::Arcane);
    trigger.trap_triggered = true;
    assert!(has(
        &cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                &[trigger.clone()]
            )
            .1,
        AudioCue::TrapTrigger
    ));
    assert!(!has(
        &cursor
            .accept((1, 1), &GameState::Running, Some(local()), &[trigger])
            .1,
        AudioCue::TrapTrigger
    ));
    assert!(!has(
        &cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                &[event(2, ProjectileStyle::Arcane)]
            )
            .1,
        AudioCue::TrapTrigger
    ));
}

#[test]
fn a_receipt_with_a_withheld_source_is_heard_by_its_victim_and_confirms_no_kill() {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    // The server withholds a hero the viewer cannot see: the source is Unknown / 0.
    let mut hit = event(1, ProjectileStyle::Arcane);
    hit.source = CombatEntity::default();
    hit.target.id = local().id;
    hit.trap_triggered = true;
    let cues = cursor
        .accept((1, 1), &GameState::Running, Some(local()), &[hit.clone()])
        .1;
    assert!(has(&cues, AudioCue::TrapTrigger));
    assert!(has(&cues, AudioCue::Hit));
    assert!(cues.iter().any(|candidate| {
        candidate.cue == AudioCue::for_style(ProjectileStyle::Arcane)
            && candidate.origin
                == Origin::Receipt {
                    id: 1,
                    source: CombatEntity::default(),
                    slot: None,
                    style: ProjectileStyle::Arcane,
                }
    }));
    assert!(!has(&cues, AudioCue::Kill));
    assert!(
        cursor
            .accept((1, 1), &GameState::Running, Some(local()), &[hit.clone()])
            .1
            .is_empty()
    );
    // The same receipt is delivered again with the hero named once the victim's team
    // sees it: it was heard, and is not played a second time.
    let mut named = hit.clone();
    named.source = CombatEntity {
        kind: CombatEntityKind::Player,
        id: ENEMY,
    };
    assert!(
        cursor
            .accept((1, 1), &GameState::Running, Some(local()), &[named])
            .1
            .is_empty()
    );

    // A lethal one is the local death and never a kill confirmation.
    hit.id = 2;
    hit.trap_triggered = false;
    hit.killed = true;
    let cues = cursor
        .accept((1, 1), &GameState::Running, Some(local()), &[hit])
        .1;
    assert!(has(&cues, AudioCue::Death));
    assert!(!has(&cues, AudioCue::Kill) && !has(&cues, AudioCue::Hit));
}

#[test]
fn shielded_trap_is_audible_once_without_inventing_damage_or_remote_hits() {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    let mut trigger = event(1, ProjectileStyle::Arcane);
    trigger.trap_triggered = true;
    trigger.amount = 0.0;
    let cues = cursor
        .accept(
            (1, 1),
            &GameState::Running,
            Some(local()),
            &[trigger.clone()],
        )
        .1;
    assert_eq!(cues.len(), 1);
    assert_eq!(cues[0].cue, AudioCue::TrapTrigger);
    assert!(
        cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                &[trigger.clone()]
            )
            .1
            .is_empty()
    );
    trigger.id = 2;
    trigger.trap_triggered = false;
    assert!(
        cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                &[trigger.clone()]
            )
            .1
            .is_empty()
    );
    trigger.id = 3;
    trigger.trap_triggered = true;
    trigger.source.id = 9;
    trigger.x = 100.0;
    assert!(
        cursor
            .accept(
                (1, 1),
                &GameState::Running,
                Some(local()),
                &[trigger.clone()]
            )
            .1
            .is_empty()
    );
    trigger.id = 4;
    trigger.x = 0.0;
    trigger.amount = -1.0;
    assert!(
        cursor
            .accept((1, 1), &GameState::Running, Some(local()), &[trigger])
            .1
            .is_empty()
    );
}

#[test]
fn confirmed_enemy_attacks_sound_without_hp_receipts_and_never_replay() {
    let mut cursor = AttackCursor::default();
    let mut enemy = AttackObservation {
        id: 8,
        sequence: 5,
        attacking: true,
        visible: true,
        alive: true,
        team: Team::Blue,
        position: Vec3::X,
        style: ProjectileStyle::Crescent,
    };
    assert!(
        cursor
            .accept((1, 2), true, Some(local()), [enemy])
            .is_empty()
    );
    enemy.sequence += 1;
    assert!(has(
        &cursor.accept((1, 2), true, Some(local()), [enemy]),
        AudioCue::Melee
    ));
    assert!(
        cursor
            .accept((1, 2), true, Some(local()), [enemy])
            .is_empty()
    );
    enemy.visible = false;
    enemy.sequence += 1;
    assert!(
        cursor
            .accept((1, 2), true, Some(local()), [enemy])
            .is_empty()
    );
    enemy.visible = true;
    assert!(
        cursor
            .accept((1, 2), true, Some(local()), [enemy])
            .is_empty()
    );
    enemy.sequence += 1;
    assert!(
        cursor
            .accept((1, 3), true, Some(local()), [enemy])
            .is_empty()
    );
    enemy.sequence += 1;
    assert!(
        cursor
            .accept((1, 3), false, Some(local()), [enemy])
            .is_empty()
    );
}

// Voices from the rows of the skill registry.

use crate::skill_presentation::stage::OwnerSeen;
use shared::loadout::{EffectVisualKind, SkillEffectState, SkillId};

const ENEMY: u64 = 8;
const BASIC: u8 = shared::BASIC_ATTACK_ACTION_SLOT;

fn target() -> SkillPresentation {
    SkillPresentation::target()
}

/// The slot the default kit of `class` binds the row `id` to.
fn slot_of(class: HeroClass, id: &str) -> u8 {
    (0..4)
        .find(|slot| CastKey::of(class, None, *slot).is_some_and(|key| row_id(key) == id))
        .unwrap_or_else(|| panic!("{id} is not in the kit of {}", class.id()))
}

fn heard_hero(id: u64, class: HeroClass, slot: u8) -> HeroHeard<'static> {
    HeroHeard {
        id,
        visible: true,
        class,
        loadout: None,
        slot,
    }
}

/// An accepted action of `actor` on `slot`, observed where the listener stands.
fn observed(actor: u64, class: HeroClass, slot: u8, sequence: u64) -> SkillCastObserved {
    SkillCastObserved {
        actor_id: actor,
        key: CastKey::of(class, None, slot).unwrap(),
        slot,
        sequence,
        recast: false,
        origin: Vec3::ZERO,
        position: Vec3::ZERO,
        yaw: None,
        forward: Vec3::NEG_Z,
        local: actor == local().id,
    }
}

/// A receipt of damage dealt by hero `source` with the action on `slot`.
fn dealt(id: u64, source: u64, slot: Option<u8>) -> CombatEvent {
    CombatEvent {
        source: CombatEntity {
            kind: CombatEntityKind::Player,
            id: source,
        },
        action_slot: slot,
        ..event(id, ProjectileStyle::Crescent)
    }
}

/// The candidates the receipt cursor gives for `events` after its baseline.
fn receipts(events: &[CombatEvent]) -> Vec<Candidate> {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    cursor
        .accept((1, 1), &GameState::Running, Some(local()), events)
        .1
}

fn voiced(
    registry: &SkillPresentation,
    heroes: &[HeroHeard],
    casts: &[SkillCastObserved],
    stages: &[StageEvent],
    mut candidates: Vec<Candidate>,
) -> Vec<Candidate> {
    voice_rows(
        &Heard {
            registry,
            listener: local(),
            heroes,
            casts,
            stages,
            telegraphs: &[],
        },
        &mut candidates,
    );
    candidates
}

/// The voices of telegraphs that appeared, heard by the local hero at the origin.
fn telegraphed(registry: &SkillPresentation, telegraphs: &[TelegraphSeen]) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    voice_rows(
        &Heard {
            registry,
            listener: local(),
            heroes: &[],
            casts: &[],
            stages: &[],
            telegraphs,
        },
        &mut candidates,
    );
    candidates
}

/// The row and the moment a candidate was voiced for.
fn row_of(candidate: &Candidate) -> Option<(Moment, &'static str)> {
    match candidate.origin {
        Origin::Row { moment, row, .. } => Some((moment, row)),
        _ => None,
    }
}

fn played(cue: AudioCue, speed: f32, slice: AudioSlice) -> Variant {
    Variant {
        cue,
        step: (speed * 20.0).round() as u8,
        slice,
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

#[test]
fn a_resolved_receipt_replaces_the_style_cue_and_an_unresolved_one_keeps_it() {
    let registry = target();
    let me = local().id;
    let bash = slot_of(HeroClass::Warrior, "shield_bash");
    let warrior = [heard_hero(me, HeroClass::Warrior, bash)];
    let styled = receipts(&[dealt(1, me, Some(bash))]);
    assert_eq!(styled.len(), 1);
    assert_eq!(styled[0].variant(), Variant::from(AudioCue::Melee));
    assert!(matches!(styled[0].origin, Origin::Receipt { id: 1, .. }));

    // The row of the action that dealt the receipt gives the hit its voice.
    let hit = voiced(&registry, &warrior, &[], &[], styled.clone());
    assert_eq!(hit.len(), 1);
    assert_eq!(
        hit[0].variant(),
        played(AudioCue::GuardHit, 1.15, AudioSlice::Full)
    );
    assert!(close(hit[0].gain, 0.78));
    assert_eq!(
        hit[0].origin,
        Origin::Row {
            moment: Moment::Impact,
            row: "shield_bash",
            actor: me,
            id: 1
        }
    );
    // A basic attack is voiced by the cue of its class row, on the confirmed hit.
    let basic = voiced(
        &registry,
        &warrior,
        &[],
        &[],
        receipts(&[dealt(2, me, Some(BASIC))]),
    );
    assert_eq!(basic.len(), 1);
    assert_eq!(
        basic[0].variant(),
        played(AudioCue::BladeHit, 1.05, AudioSlice::Full)
    );
    assert!(close(basic[0].gain, 0.70));
    assert_eq!(row_of(&basic[0]), Some((Moment::Impact, "warrior")));
    // Another hero's hit is heard as far away as its receipt is, at the gain of its row.
    let ally = [heard_hero(9, HeroClass::Warrior, bash)];
    let mut far = dealt(3, 9, Some(BASIC));
    far.x = 21.0;
    let heard = voiced(
        &registry,
        &ally,
        &[],
        &[],
        receipts(std::slice::from_ref(&far)),
    );
    assert_eq!(row_of(&heard[0]), Some((Moment::Impact, "warrior")));
    assert!(close(heard[0].gain, 0.25 * 0.70));
    // The local hero's own hit is confirmed in full however far it landed, even beyond
    // earshot.
    far.source.id = me;
    for x in [21.0, 40.0] {
        far.x = x;
        let own = voiced(
            &registry,
            &warrior,
            &[],
            &[],
            receipts(std::slice::from_ref(&far)),
        );
        assert_eq!(row_of(&own[0]), Some((Moment::Impact, "warrior")), "{x}");
        assert!(close(own[0].gain, 0.70), "{x}");
    }

    // Whatever no row answers for keeps the cue of the wire style, untouched.
    let kept = |registry: &SkillPresentation, heroes: &[HeroHeard], receipt: CombatEvent| {
        let styled = receipts(&[receipt]);
        let after = voiced(registry, heroes, &[], &[], styled.clone());
        assert_eq!(after.len(), 1);
        after[0].variant() == styled[0].variant()
            && after[0].gain == styled[0].gain
            && after[0].origin == styled[0].origin
            && after[0].notes == [None; MAX_NOTES]
            && after[0].detune() == 1.0
    };
    let empty = SkillPresentation::default();
    assert!(kept(&empty, &warrior, dealt(4, me, Some(bash))), "no row");
    assert!(kept(&empty, &warrior, dealt(4, me, Some(BASIC))), "no row");
    let hidden = [HeroHeard {
        visible: false,
        ..warrior[0]
    }];
    assert!(kept(&registry, &hidden, dealt(5, me, Some(bash))), "hidden");
    assert!(kept(&registry, &[], dealt(6, me, Some(bash))), "unknown");
    let mut minion = dealt(7, me, Some(bash));
    minion.source.kind = CombatEntityKind::Minion;
    assert!(kept(&registry, &warrior, minion), "not a hero");
    assert!(kept(&registry, &warrior, dealt(8, me, None)), "no slot");
    assert!(kept(&registry, &warrior, dealt(9, me, Some(9))), "bad slot");
    // Battle Rally cannot deal damage, so its row has no hit voice.
    let rally = slot_of(HeroClass::Warrior, "battle_rally");
    assert!(
        kept(&registry, &warrior, dealt(10, me, Some(rally))),
        "no cue"
    );
    // The other cues of a receipt are never revoiced.
    let mut lethal = dealt(11, me, Some(bash));
    lethal.near_lethal = true;
    lethal.killed = false;
    let cues = voiced(&registry, &warrior, &[], &[], receipts(&[lethal]));
    assert!(has(&cues, AudioCue::VitalBreak));
    assert_eq!(cues.iter().filter(|cue| row_of(cue).is_some()).count(), 1);
}

#[test]
fn rally_cast_and_confirmed_heal_have_distinct_voices() {
    let registry = target();
    let me = local().id;
    let rally = slot_of(HeroClass::Warrior, "battle_rally");
    let warrior = [heard_hero(me, HeroClass::Warrior, rally)];
    let cast = observed(me, HeroClass::Warrior, rally, 3);
    let full_hp = voiced(
        &registry,
        &warrior,
        std::slice::from_ref(&cast),
        &[],
        Vec::new(),
    );
    assert_eq!(full_hp.len(), 1);
    assert_eq!(row_of(&full_hp[0]), Some((Moment::Cast, "battle_rally")));
    assert_eq!(
        full_hp[0].variant(),
        played(AudioCue::RallyCast, 1.0, AudioSlice::Full)
    );

    let mut restored = dealt(1, me, Some(rally));
    restored.target = restored.source;
    restored.amount = 0.0;
    restored.healing = Some(14.0);
    let heard = voiced(
        &registry,
        &warrior,
        &[cast],
        &[],
        receipts(&[restored.clone(), restored.clone()]),
    );
    assert_eq!(heard.len(), 2);
    assert_eq!(row_of(&heard[0]), Some((Moment::Heal, "battle_rally")));
    assert_eq!(
        heard[0].variant(),
        played(AudioCue::RallyHeal, 1.0, AudioSlice::Full)
    );
    assert_eq!(row_of(&heard[1]), Some((Moment::Cast, "battle_rally")));
    let hidden = [HeroHeard {
        visible: false,
        ..warrior[0]
    }];
    assert!(voiced(&registry, &hidden, &[], &[], receipts(&[restored.clone()])).is_empty());
    restored.healing = Some(0.0);
    assert!(receipts(&[restored]).is_empty());
}

#[test]
fn the_cooldown_is_per_variant() {
    let arrow = |speed, slice| Admission {
        variant: played(AudioCue::Arrow, speed, slice),
        notes: 1,
    };
    let mut budget = RateBudget::default();
    assert!(budget.allow(AudioCue::Arrow, 1.0, 0, 0));
    // The sample as recorded is one variant, however it is asked for.
    assert!(!budget.allow(AudioCue::Arrow, 1.01, 0, 0));
    assert!(!budget.allow(arrow(1.0, AudioSlice::Full), 1.01, 0, 0));
    // Another speed or another slice of the same sample has a cooldown of its own.
    assert!(budget.allow(arrow(1.1, AudioSlice::Full), 1.01, 0, 0));
    assert!(!budget.allow(arrow(1.1, AudioSlice::Full), 1.02, 0, 0));
    assert!(budget.allow(arrow(1.1, AudioSlice::Tick), 1.02, 0, 0));
    assert!(!budget.allow(arrow(1.1, AudioSlice::Tick), 1.03, 0, 0));
    // Each of them is free again when its own time is over.
    assert!(!budget.allow(AudioCue::Arrow, 1.119, 0, 0));
    assert!(budget.allow(AudioCue::Arrow, 1.12, 0, 0));
    assert!(!budget.allow(arrow(1.1, AudioSlice::Full), 1.12, 0, 0));
    assert!(budget.allow(arrow(1.1, AudioSlice::Full), 1.5, 0, 0));
    // The length of the cooldown is that of the sample: 0.2 s for the caster bolt.
    let caster = |speed| Admission {
        variant: played(AudioCue::Caster, speed, AudioSlice::Body),
        notes: 1,
    };
    let mut budget = RateBudget::default();
    assert!(budget.allow(caster(0.7), 5.0, 0, 0));
    assert!(budget.allow(caster(1.4), 5.0, 0, 1));
    assert!(!budget.allow(caster(0.7), 5.15, 0, 0));
    assert!(budget.allow(caster(0.7), 5.2, 0, 0));
}

#[test]
fn notes_are_admitted_together_or_not_at_all() {
    let voice = |speed, notes| Admission {
        variant: played(AudioCue::Melee, speed, AudioSlice::Body),
        notes,
    };
    // Tokens: three notes take three of the four, and two more do not fit. The refused
    // voice took nothing, so one note still does.
    let mut budget = RateBudget::default();
    assert!(budget.allow(voice(0.7, 3), 1.0, 0, 0));
    assert!(!budget.allow(voice(0.8, 2), 1.0, 0, 0));
    assert!(budget.allow(voice(0.9, 1), 1.0, 0, 0));
    assert!(!budget.allow(voice(1.0, 1), 1.0, 0, 0));
    // A refused voice starts no cooldown either: it is admitted as soon as it fits.
    assert!(!budget.allow(voice(0.8, 2), 1.1, 0, 0));
    assert!(budget.allow(voice(0.8, 2), 1.25, 0, 0));
    // The frame limit counts every note in the frame that asks.
    let mut budget = RateBudget::default();
    assert!(!budget.allow(voice(0.7, 3), 1.0, 0, MAX_FRAME_CUES - 2));
    assert!(budget.allow(voice(0.7, 3), 1.0, 0, MAX_FRAME_CUES - 3));
    // So does the voice limit, which also holds the notes that still wait.
    let mut budget = RateBudget::default();
    assert!(!budget.allow(voice(0.7, 3), 1.0, MAX_VOICES - 2, 0));
    assert!(budget.allow(voice(0.7, 3), 1.0, MAX_VOICES - 3, 0));

    // The local hero's Rampage asks for its three notes at once.
    let rampage = slot_of(HeroClass::Warrior, "rampage");
    let cast = voiced(
        &crate::game_audio::chorded_rampage(),
        &[],
        &[observed(local().id, HeroClass::Warrior, rampage, 4)],
        &[],
        Vec::new(),
    );
    assert_eq!(cast.len(), 1);
    assert_eq!(
        cast[0].admission(),
        Admission {
            variant: played(AudioCue::Melee, 0.7, AudioSlice::Body),
            notes: 3
        }
    );
    let mut budget = RateBudget::default();
    assert!(budget.allow(AudioCue::Kill, 1.0, 0, 0));
    assert!(budget.allow(AudioCue::Hit, 1.0, 1, 1));
    assert!(!budget.allow(cast[0].admission(), 1.0, 2, 2));
}

#[test]
fn non_local_casts_play_one_note() {
    let registry = crate::game_audio::chorded_rampage();
    let rampage = slot_of(HeroClass::Warrior, "rampage");
    let own = voiced(
        &registry,
        &[],
        &[observed(local().id, HeroClass::Warrior, rampage, 4)],
        &[],
        Vec::new(),
    );
    assert_eq!(own.len(), 1);
    assert_eq!(row_of(&own[0]), Some((Moment::Cast, "rampage")));
    assert_eq!(
        own[0].notes,
        [
            Some(Note {
                delay_secs: 0.09,
                step: 16,
                gain: 0.8
            }),
            Some(Note {
                delay_secs: 0.18,
                step: 18,
                gain: 0.9
            })
        ]
    );
    // Another hero's Rampage is the first note alone, however close it is.
    let other = voiced(
        &registry,
        &[],
        &[observed(ENEMY, HeroClass::Warrior, rampage, 4)],
        &[],
        Vec::new(),
    );
    assert_eq!(other.len(), 1);
    assert_eq!(other[0].variant(), own[0].variant());
    assert_eq!(other[0].gain, own[0].gain);
    assert_eq!(other[0].notes, [None; MAX_NOTES]);
    assert_eq!(other[0].admission().notes, 1);

    // The same holds for the voice of a hit and of a release.
    let longshot = slot_of(HeroClass::Ranger, "longshot");
    for (source, notes) in [(local().id, 1), (ENEMY, 0)] {
        let hit = voiced(
            &registry,
            &[heard_hero(source, HeroClass::Ranger, longshot)],
            &[],
            &[],
            receipts(&[dealt(1, source, Some(longshot))]),
        );
        assert_eq!(row_of(&hit[0]), Some((Moment::Impact, "longshot")));
        assert_eq!(hit[0].notes.iter().flatten().count(), notes, "{source}");
    }
    // The local hero's own hit far away is heard in full, its later note with it.
    let mut far = dealt(2, local().id, Some(longshot));
    far.x = 21.0;
    let hit = voiced(
        &registry,
        &[heard_hero(local().id, HeroClass::Ranger, longshot)],
        &[],
        &[],
        receipts(&[far]),
    );
    assert!(close(hit[0].gain, 1.0));
    assert_eq!(
        hit[0].notes[0],
        Some(Note {
            delay_secs: 0.08,
            step: 20,
            gain: 0.5
        })
    );
    for (own, notes) in [(true, 2), (false, 0)] {
        let fired = voiced(
            &registry,
            &[],
            &[],
            &[stage(
                SkillId::HorizonWave,
                EffectVisualKind::Bolt,
                StageChange::Transition(Transition::KindFlipped),
                Some(own),
            )],
            Vec::new(),
        );
        assert_eq!(row_of(&fired[0]), Some((Moment::Release, "horizon_wave")));
        assert_eq!(fired[0].notes.iter().flatten().count(), notes, "{own}");
    }
}

#[test]
fn the_68_target_cast_voices_are_distinct() {
    let registry = target();
    let mut voices = Vec::new();
    let mut rows = Vec::new();
    for class in HeroClass::ALL {
        for slot in 0..4 {
            let cast = voiced(
                &registry,
                &[],
                &[observed(local().id, class, slot, 9)],
                &[],
                Vec::new(),
            );
            assert_eq!(cast.len(), 1, "{} {slot}", class.id());
            let (moment, row) = row_of(&cast[0]).unwrap();
            assert_eq!(moment, Moment::Cast, "{row}");
            assert!(
                (14..=28).contains(&cast[0].step) && close(cast[0].detune(), detune(9)),
                "{row}"
            );
            voices.push((cast[0].variant(), row));
            rows.push(row);
        }
    }
    rows.sort_unstable();
    rows.dedup();
    assert_eq!(rows.len(), 68);
    // No two skills share a sample, speed and slice, so each has a cooldown of its own.
    voices.sort_unstable();
    for pair in voices.windows(2) {
        assert_ne!(pair[0].0, pair[1].0, "{} and {}", pair[0].1, pair[1].1);
    }
    // The Bluff sample is the voice of Bluff alone.
    let bluff: Vec<_> = voices
        .iter()
        .filter(|(variant, _)| variant.cue == AudioCue::Bluff)
        .collect();
    assert_eq!(
        bluff,
        [&(
            played(AudioCue::Bluff, 1.0, AudioSlice::Full),
            "dagger_bluff"
        )]
    );
    // Cast and swing samples may be voiced at admission. Impact and healing
    // samples are reserved for their confirmed events.
    assert!(voices.iter().all(|(variant, _)| matches!(
        variant.cue,
        AudioCue::Melee
            | AudioCue::Arrow
            | AudioCue::Arcane
            | AudioCue::Holy
            | AudioCue::Caster
            | AudioCue::Tower
            | AudioCue::Bluff
            | AudioCue::RadiantCharge
            | AudioCue::BladeSwing
            | AudioCue::RallyCast
            | AudioCue::RampageWindup
    )));
    assert_eq!(
        voices
            .iter()
            .filter(|(variant, _)| variant.cue == AudioCue::RadiantCharge)
            .map(|(_, row)| *row)
            .collect::<Vec<_>>(),
        ["dawn_ray"]
    );
    // A registry without the rows adds no voice to the cues of the wire styles.
    let empty = SkillPresentation::default();
    for class in HeroClass::ALL {
        for slot in [0, 1, 2, 3, BASIC] {
            let casts = [observed(local().id, class, slot, 9)];
            assert!(
                voiced(&empty, &[], &casts, &[], Vec::new()).is_empty(),
                "{} {slot}",
                class.id()
            );
        }
    }
}

#[test]
fn a_cast_takes_the_voice_of_its_row_for_that_edge() {
    let registry = target();
    let me = local().id;
    let field = slot_of(HeroClass::Dawnweaver, "dawn_field");
    let first = observed(me, HeroClass::Dawnweaver, field, 5);
    let cast = voiced(
        &registry,
        &[],
        std::slice::from_ref(&first),
        &[],
        Vec::new(),
    );
    assert_eq!(row_of(&cast[0]), Some((Moment::Cast, "dawn_field")));
    assert_eq!(
        cast[0].variant(),
        played(AudioCue::Holy, 1.2, AudioSlice::Full)
    );
    assert!(close(cast[0].gain, 0.8));
    // The recast edge has the recast voice of the row.
    let again = SkillCastObserved {
        recast: true,
        sequence: 6,
        ..first.clone()
    };
    let recast = voiced(
        &registry,
        &[],
        std::slice::from_ref(&again),
        &[],
        Vec::new(),
    );
    assert_eq!(row_of(&recast[0]), Some((Moment::Recast, "dawn_field")));
    assert_eq!(
        recast[0].variant(),
        played(AudioCue::RadiantBeam, 0.85, AudioSlice::Body)
    );
    assert_eq!(
        recast[0].origin,
        Origin::Row {
            moment: Moment::Recast,
            row: "dawn_field",
            actor: me,
            id: 6
        }
    );
    // A row without one is still heard when it is cast again.
    let plain = SkillPresentation::target_with(|config| {
        config["skills"]["dawn_field"]["sound"]
            .as_object_mut()
            .unwrap()
            .remove("recast");
    });
    let recast = voiced(&plain, &[], &[again], &[], Vec::new());
    assert_eq!(row_of(&recast[0]), Some((Moment::Cast, "dawn_field")));
    assert_eq!(recast[0].variant(), cast[0].variant());

    // A basic attack has no cast voice: its row is heard on the confirmed hit.
    let swing = observed(me, HeroClass::Dawnweaver, BASIC, 7);
    assert!(voiced(&registry, &[], &[swing], &[], Vec::new()).is_empty());

    // Another hero's cast is heard by its distance, and not at all beyond earshot.
    let mut near = observed(ENEMY, HeroClass::Dawnweaver, field, 5);
    near.position = Vec3::new(21.0, 0.0, 0.0);
    let heard = voiced(&registry, &[], &[near.clone()], &[], Vec::new());
    assert!(close(heard[0].gain, 0.25 * 0.8));
    near.position = Vec3::new(36.0, 0.0, 0.0);
    assert!(voiced(&registry, &[], &[near.clone()], &[], Vec::new()).is_empty());
    // The local hero's own cast is always heard in full and asks the budget first.
    let mut own = first;
    own.position = Vec3::new(36.0, 0.0, 0.0);
    near.position = Vec3::ZERO;
    let both = voiced(&registry, &[], &[near, own], &[], Vec::new());
    assert_eq!(both.len(), 2);
    assert!(matches!(both[0].origin, Origin::Row { actor, .. } if actor == me));
    assert!(close(both[0].gain, 0.8));

    // The Bluff sample comes from the row of Bluff.
    let bluff = slot_of(HeroClass::Adventurer, "dagger_bluff");
    let cast = voiced(
        &registry,
        &[],
        &[observed(me, HeroClass::Adventurer, bluff, 3)],
        &[],
        Vec::new(),
    );
    assert_eq!(cast[0].variant(), Variant::from(AudioCue::Bluff));
    assert!(close(cast[0].gain, 0.9));
}

/// A stage event of an effect of `skill` at the listener. `owner` is whether the hero that
/// owns it is the local one; `None` is an effect whose owner the client does not see.
fn stage(
    skill: SkillId,
    kind: EffectVisualKind,
    change: StageChange,
    owner: Option<bool>,
) -> StageEvent {
    let (effect, owner) = owned(skill, kind, owner);
    StageEvent {
        effect,
        change,
        owner,
    }
}

/// An effect of `skill` at the listener and its owner, as `stage` describes them.
fn owned(
    skill: SkillId,
    kind: EffectVisualKind,
    owner: Option<bool>,
) -> (SkillEffectState, Option<OwnerSeen>) {
    (
        SkillEffectState {
            id: 31,
            owner_id: match owner {
                Some(true) => local().id,
                Some(false) => ENEMY,
                None => 0,
            },
            owner_team: shared::map::Team::Green,
            skill,
            kind,
            position: [0.0, 0.0],
            end: [4.0, 0.0],
            radius: 1.0,
            remaining_secs: 0.3,
            armed: false,
            consumed_segments: 0,
        },
        owner.map(|local| OwnerSeen {
            visible: true,
            alive: true,
            parrying: Some(false),
            position: Vec3::ZERO,
            slot: Some(3),
            local,
        }),
    )
}

#[test]
fn a_telegraph_that_fired_plays_the_release_voice_of_its_row() {
    let registry = target();
    let flipped = StageChange::Transition(Transition::KindFlipped);
    let released = StageChange::Ended(EndKind::Released);
    let fired = |event: StageEvent| voiced(&registry, &[], &[], &[event], Vec::new());

    // A warning that became its beam: the ray fires in a sample of its own, one note
    // that already holds the thump, the bells and the air.
    let ray = fired(stage(
        SkillId::DawnRay,
        EffectVisualKind::Beam,
        flipped,
        Some(true),
    ));
    assert_eq!(ray.len(), 1);
    assert_eq!(ray[0].variant(), Variant::from(AudioCue::RadiantBeam));
    assert!(close(ray[0].gain, 1.0));
    assert_eq!(
        ray[0].origin,
        Origin::Row {
            moment: Moment::Release,
            row: "dawn_ray",
            actor: local().id,
            id: 31
        }
    );
    assert_eq!(ray[0].notes, [None; MAX_NOTES]);
    // A warning that became the travelling wave, and a fuse that burned down.
    let wave = fired(stage(
        SkillId::HorizonWave,
        EffectVisualKind::Bolt,
        flipped,
        Some(false),
    ));
    assert_eq!(row_of(&wave[0]), Some((Moment::Release, "horizon_wave")));
    assert_eq!(
        wave[0].variant(),
        played(AudioCue::Arrow, 1.15, AudioSlice::Full)
    );
    let breath = fired(stage(
        SkillId::FurnaceBreath,
        EffectVisualKind::BeamWarning,
        released,
        Some(false),
    ));
    assert_eq!(
        row_of(&breath[0]),
        Some((Moment::Release, "furnace_breath"))
    );
    assert_eq!(
        breath[0].variant(),
        played(AudioCue::Tower, 0.75, AudioSlice::Full)
    );

    // Nothing else that happens to an effect is a release.
    for change in [
        StageChange::Transition(Transition::Armed),
        StageChange::Transition(Transition::Turned),
        StageChange::Transition(Transition::Renewed),
        StageChange::Transition(Transition::SegmentBroken(2)),
        StageChange::Ended(EndKind::TrueExpiry),
        StageChange::Ended(EndKind::Detonated),
    ] {
        let event = stage(
            SkillId::FurnaceBreath,
            EffectVisualKind::BeamWarning,
            change,
            Some(true),
        );
        assert!(fired(event).is_empty(), "{change:?}");
    }
    // A row without the voice plays none, and neither does a registry without the row.
    let field = stage(
        SkillId::DawnField,
        EffectVisualKind::Field,
        released,
        Some(true),
    );
    assert!(fired(field).is_empty());
    let ray = stage(
        SkillId::DawnRay,
        EffectVisualKind::Beam,
        flipped,
        Some(true),
    );
    assert!(voiced(&SkillPresentation::default(), &[], &[], &[ray], Vec::new()).is_empty());

    // The beam of a hero the client does not see sounds where it was received: from the
    // point of its lane nearest the listener, with the first note alone. A lane that passes
    // 21 units away is heard at the gain of 21 units although both of its ends are out of
    // earshot; one that leads away is heard from its start.
    let mut unseen = stage(SkillId::DawnRay, EffectVisualKind::Beam, flipped, None);
    for (position, end, gain) in [
        ([-30.0, 21.0], [30.0, 21.0], 0.25),
        ([30.0, 21.0], [-30.0, 21.0], 0.25),
        ([0.0, 21.0], [0.0, 66.0], 0.25),
        ([0.0, -66.0], [0.0, -21.0], 0.25),
        ([-30.0, 0.0], [30.0, 0.0], 1.0),
        ([-30.0, 36.0], [30.0, 36.0], 0.0),
        ([0.0, 36.0], [0.0, 81.0], 0.0),
    ] {
        unseen.effect.position = position;
        unseen.effect.end = end;
        let heard = fired(unseen.clone());
        if gain == 0.0 {
            assert!(heard.is_empty(), "{position:?}");
            continue;
        }
        assert!(
            close(heard[0].gain, gain),
            "{position:?}: {}",
            heard[0].gain
        );
        assert_eq!(heard[0].notes, [None; MAX_NOTES]);
        assert!(matches!(heard[0].origin, Origin::Row { actor: 0, .. }));
    }
    // An effect that is no lane is heard from its position, whatever its `end` says.
    let mut wave = stage(SkillId::HorizonWave, EffectVisualKind::Bolt, flipped, None);
    wave.effect.position = [0.0, 21.0];
    wave.effect.end = [0.0, 0.0];
    assert!(close(fired(wave)[0].gain, 0.25));
}

/// The first sight of a fresh warning of `skill`, lying from `position` to `end`. `owner`
/// is as in `stage`.
fn warning(
    skill: SkillId,
    position: [f32; 2],
    end: [f32; 2],
    owner: Option<bool>,
) -> TelegraphSeen {
    let (effect, owner) = owned(skill, EffectVisualKind::BeamWarning, owner);
    TelegraphSeen {
        effect: SkillEffectState {
            position,
            end,
            remaining_secs: 0.9,
            ..effect
        },
        owner,
    }
}

#[test]
fn a_fresh_telegraph_is_heard_from_its_lane_by_everyone_who_sees_it() {
    let registry = target();
    // The warning of a Horizon Ray: the tail of the charge, from 0.20 s, swells for the
    // 0.8 s windup. It is heard from the point of the lane nearest the listener.
    let ray = telegraphed(
        &registry,
        &[warning(
            SkillId::DawnRay,
            [-30.0, 21.0],
            [30.0, 21.0],
            Some(false),
        )],
    );
    assert_eq!(ray.len(), 1);
    assert_eq!(
        ray[0].variant(),
        played(AudioCue::RadiantCharge, 1.0, AudioSlice::Tail)
    );
    assert!(close(ray[0].gain, 0.25 * 0.9));
    assert_eq!(
        ray[0].origin,
        Origin::Row {
            moment: Moment::Telegraph,
            row: "dawn_ray",
            actor: ENEMY,
            id: 31
        }
    );
    // A hero the client does not see warns the same; the warning names no actor.
    let unseen = telegraphed(
        &registry,
        &[warning(SkillId::DawnRay, [0.0, 21.0], [0.0, 66.0], None)],
    );
    assert_eq!(unseen[0].variant(), ray[0].variant());
    assert!(close(unseen[0].gain, 0.25 * 0.9));
    assert!(matches!(unseen[0].origin, Origin::Row { actor: 0, .. }));
    // The local hero's own warning is heard in full; nobody's has later notes.
    let own = telegraphed(
        &registry,
        &[warning(
            SkillId::DawnRay,
            [30.0, 30.0],
            [60.0, 60.0],
            Some(true),
        )],
    );
    assert!(close(own[0].gain, 0.9));
    assert_eq!(own[0].admission().notes, 1);
    // A lane wholly out of earshot is not heard.
    assert!(
        telegraphed(
            &registry,
            &[warning(SkillId::DawnRay, [-30.0, 36.0], [30.0, 36.0], None)]
        )
        .is_empty()
    );
    // Only a row with a telegraph voice has one: the wave of Riftshot and Furnace Breath
    // warn in silence, and so does every skill of a registry without the rows.
    for skill in [SkillId::HorizonWave, SkillId::FurnaceBreath] {
        assert!(
            telegraphed(&registry, &[warning(skill, [0.0, 0.0], [4.0, 0.0], None)]).is_empty(),
            "{}",
            skill.id()
        );
    }
    assert!(
        telegraphed(
            &SkillPresentation::default(),
            &[warning(SkillId::DawnRay, [0.0, 0.0], [4.0, 0.0], None)]
        )
        .is_empty()
    );
    // The cast edge of the same ray is the ignition: the first 0.12 s of the same sample,
    // which the warning skips, heard where the hero stands.
    let ray_slot = slot_of(HeroClass::Dawnweaver, "dawn_ray");
    let cast = voiced(
        &registry,
        &[],
        &[observed(ENEMY, HeroClass::Dawnweaver, ray_slot, 4)],
        &[],
        Vec::new(),
    );
    assert_eq!(
        cast[0].variant(),
        played(AudioCue::RadiantCharge, 1.0, AudioSlice::Tick)
    );
    assert_eq!(cast[0].admission().notes, 1);
}

/// A repeater has a voice for each of its two rounds. The hit sounds as the round its
/// receipt names by its wire style; the accepted attack of an enemy as the round of the
/// weapon mode its snapshot replicates. No other class has a second voice.
#[test]
fn rockets_variant_voice_follows_the_style_of_the_receipt_and_the_mode_of_the_attack() {
    use shared::loadout::{CoreId, LoadoutState, WeaponMode};
    let registry = target();
    let me = local().id;
    let class = HeroClass::Wildspark;
    let row = registry.basic(class).unwrap();
    let nested = row.rockets.as_deref().unwrap();
    let voice_of = |row: &crate::skill_presentation::BasicProfile| {
        let cue = row.sound.as_ref().unwrap();
        (
            played(AudioCue::for_base(cue.base), cue.speed, cue.slice),
            cue.gain,
        )
    };
    let (bullet, rocket) = (voice_of(row), voice_of(nested));
    assert_ne!(bullet.0, rocket.0);
    let armed = |core: CoreId, weapon_mode| LoadoutState {
        recipe: Some(core.preset()),
        weapon_mode,
        ..Default::default()
    };
    let styled = |id, source, style| CombatEvent {
        style,
        ..dealt(id, source, Some(BASIC))
    };
    let attack = |style| {
        let mut cursor = AttackCursor::default();
        let mut enemy = AttackObservation {
            id: ENEMY,
            sequence: 5,
            attacking: true,
            visible: true,
            alive: true,
            team: Team::Blue,
            position: Vec3::ZERO,
            style,
        };
        cursor.accept((1, 1), true, Some(local()), [enemy]);
        enemy.sequence = 6;
        cursor.accept((1, 1), true, Some(local()), [enemy])
    };
    for mode in [WeaponMode::Repeater, WeaponMode::Rockets] {
        let state = armed(CoreId::Wildspark, mode);
        let hero = |id| HeroHeard {
            loadout: Some(&state),
            ..heard_hero(id, class, BASIC)
        };
        // The hit: the round of the receipt, in either mode of the hero.
        for (style, (variant, gain)) in [
            (ProjectileStyle::Rocket, rocket),
            (ProjectileStyle::Bullet, bullet),
        ] {
            let hit = voiced(
                &registry,
                &[hero(me)],
                &[],
                &[],
                receipts(&[styled(1, me, style)]),
            );
            assert_eq!(hit.len(), 1);
            assert_eq!(hit[0].variant(), variant, "{mode:?} {style:?}");
            assert!(close(hit[0].gain, gain));
            assert_eq!(row_of(&hit[0]), Some((Moment::Impact, "wildspark")));
        }
        // The attack of an enemy: the round of the mode, whatever style its class cue has.
        let (variant, gain) = if mode == WeaponMode::Rockets {
            rocket
        } else {
            bullet
        };
        for style in [ProjectileStyle::Bullet, ProjectileStyle::Rocket] {
            let swing = voiced(&registry, &[hero(ENEMY)], &[], &[], attack(style));
            assert_eq!(swing.len(), 1);
            assert_eq!(swing[0].variant(), variant, "{mode:?} {style:?}");
            assert!(close(swing[0].gain, gain));
            assert_eq!(row_of(&swing[0]), Some((Moment::Attack, "wildspark")));
        }
        // A skill of the kit keeps the hit voice of its row.
        let zap = slot_of(class, "wild_zap");
        let hit = |style| {
            let receipt = CombatEvent {
                style,
                ..dealt(2, me, Some(zap))
            };
            voiced(&registry, &[hero(me)], &[], &[], receipts(&[receipt]))
        };
        assert_eq!(
            hit(ProjectileStyle::Rocket)[0].variant(),
            hit(ProjectileStyle::Arcane)[0].variant()
        );
        assert_eq!(
            row_of(&hit(ProjectileStyle::Rocket)[0]),
            Some((Moment::Impact, "wild_zap"))
        );
    }
    // A class that is no repeater has one voice, in rocket mode and for a `Rocket` receipt.
    let other = HeroClass::Riftshot;
    let state = armed(CoreId::Riftshot, WeaponMode::Rockets);
    let plain = voice_of(registry.basic(other).unwrap());
    let hero = |id| HeroHeard {
        loadout: Some(&state),
        ..heard_hero(id, other, BASIC)
    };
    let hit = voiced(
        &registry,
        &[hero(me)],
        &[],
        &[],
        receipts(&[styled(3, me, ProjectileStyle::Rocket)]),
    );
    assert_eq!(hit[0].variant(), plain.0);
    let swing = voiced(
        &registry,
        &[hero(ENEMY)],
        &[],
        &[],
        attack(ProjectileStyle::Rocket),
    );
    assert_eq!(swing[0].variant(), plain.0);
    assert_eq!(row_of(&swing[0]), Some((Moment::Attack, "riftshot")));
    // A registry without the row keeps the cue of the wire style.
    let empty = SkillPresentation::default();
    let state = armed(CoreId::Wildspark, WeaponMode::Rockets);
    let seen = [HeroHeard {
        loadout: Some(&state),
        ..heard_hero(me, class, BASIC)
    }];
    let kept = voiced(
        &empty,
        &seen,
        &[],
        &[],
        receipts(&[styled(4, me, ProjectileStyle::Rocket)]),
    );
    assert_eq!(kept[0].variant(), Variant::from(AudioCue::Tower));
    assert!(matches!(kept[0].origin, Origin::Receipt { .. }));
}

#[test]
fn an_enemy_attack_has_one_voice() {
    let registry = target();
    let empty = SkillPresentation::default();
    // The style cue of an accepted attack of enemy 8, action `sequence`.
    let attack = |sequence: u64| {
        let mut cursor = AttackCursor::default();
        let mut enemy = AttackObservation {
            id: ENEMY,
            sequence: sequence - 1,
            attacking: true,
            visible: true,
            alive: true,
            team: Team::Blue,
            position: Vec3::ZERO,
            style: ProjectileStyle::Crescent,
        };
        cursor.accept((1, 1), true, Some(local()), [enemy]);
        enemy.sequence = sequence;
        cursor.accept((1, 1), true, Some(local()), [enemy])
    };
    let styled = attack(6);
    assert_eq!(styled.len(), 1);
    assert_eq!(
        styled[0].origin,
        Origin::Attack {
            actor: ENEMY,
            sequence: 6
        }
    );

    // A Warrior swing uses its own voice. The accepted action observer and the
    // enemy attack fallback must not both play it.
    let swinging = [heard_hero(ENEMY, HeroClass::Warrior, BASIC)];
    let observed_swing = observed(ENEMY, HeroClass::Warrior, BASIC, 6);
    let swing = voiced(&registry, &swinging, &[observed_swing], &[], attack(6));
    assert_eq!(swing.len(), 1);
    assert_eq!(row_of(&swing[0]), Some((Moment::Attack, "warrior")));
    assert_eq!(
        swing[0].variant(),
        played(AudioCue::BladeSwing, 1.0, AudioSlice::Full)
    );
    assert!(close(swing[0].gain, 0.65));
    let fallback = voiced(&registry, &swinging, &[], &[], attack(6));
    assert_eq!(fallback[0].variant(), swing[0].variant());
    let hit = voiced(
        &registry,
        &swinging,
        &[],
        &[],
        receipts(&[dealt(1, ENEMY, Some(BASIC))]),
    );
    assert_eq!(
        hit[0].variant(),
        played(AudioCue::BladeHit, 1.05, AudioSlice::Full)
    );
    let mut budget = RateBudget::default();
    assert!(budget.allow(swing[0].admission(), 1.0, 0, 0));
    assert!(budget.allow(hit[0].admission(), 1.05, 0, 0));
    let local_swing = observed(local().id, HeroClass::Warrior, BASIC, 6);
    let whiff = voiced(&registry, &[], &[local_swing], &[], Vec::new());
    assert_eq!(whiff.len(), 1);
    assert_eq!(row_of(&whiff[0]), Some((Moment::Attack, "warrior")));

    // Later notes belong to the local hero: an enemy's attack never carries any.
    let chorded = SkillPresentation::target_with(|config| {
        config["basic_attacks"]["warrior"]["swing_sound"]["notes"] =
            serde_json::json!([{ "delay_ms": 60, "speed": 1.0, "gain": 0.5 }]);
    });
    let swing = voiced(&chorded, &swinging, &[], &[], attack(6));
    assert_eq!(row_of(&swing[0]), Some((Moment::Attack, "warrior")));
    assert_eq!(swing[0].notes, [None; MAX_NOTES]);

    // A skill on the attack slot is heard through its cast voice alone.
    let bash = slot_of(HeroClass::Warrior, "shield_bash");
    let casting = [heard_hero(ENEMY, HeroClass::Warrior, bash)];
    let cast = observed(ENEMY, HeroClass::Warrior, bash, 6);
    let one = voiced(
        &registry,
        &casting,
        std::slice::from_ref(&cast),
        &[],
        attack(6),
    );
    assert_eq!(one.len(), 1);
    assert_eq!(row_of(&one[0]), Some((Moment::Cast, "shield_bash")));
    // The cast of another action, of another hero or on another slot says nothing about
    // this attack, and neither does a cast the client did not observe.
    let other_action = SkillCastObserved {
        sequence: 5,
        ..cast.clone()
    };
    let other_hero = SkillCastObserved {
        actor_id: 9,
        ..cast.clone()
    };
    let other_slot = observed(ENEMY, HeroClass::Warrior, bash + 1, 6);
    for casts in [
        vec![],
        vec![other_action],
        vec![other_hero],
        vec![other_slot],
    ] {
        let cues = voiced(&registry, &casting, &casts, &[], attack(6));
        let stand_in: Vec<_> = cues.iter().filter(|cue| row_of(cue).is_none()).collect();
        assert_eq!(stand_in.len(), 1);
        assert_eq!(stand_in[0].variant(), Variant::from(AudioCue::Melee));
        assert_eq!(stand_in[0].origin, styled[0].origin);
    }
    // Without the rows every attack keeps the cue of the class style.
    for heroes in [&swinging, &casting] {
        let cues = voiced(&empty, heroes, std::slice::from_ref(&cast), &[], attack(6));
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].variant(), Variant::from(AudioCue::Melee));
        assert_eq!(cues[0].origin, styled[0].origin);
    }
    // An attacker the frame does not hold keeps it as well.
    let cues = voiced(&registry, &[], &[], &[], attack(6));
    assert_eq!(cues[0].origin, styled[0].origin);
}

#[test]
fn a_voice_is_a_sample_a_speed_and_a_slice_detuned_by_three_percent_at_most() {
    // The four slices, in times of the sample.
    let ms = Duration::from_millis;
    let span = |slice| played(AudioCue::Holy, 1.0, slice).span();
    assert_eq!(span(AudioSlice::Full), (None, None));
    assert_eq!(span(AudioSlice::Tick), (None, Some(ms(120))));
    assert_eq!(span(AudioSlice::Body), (Some(ms(60)), Some(ms(340))));
    assert_eq!(span(AudioSlice::Tail), (Some(ms(200)), None));
    assert_eq!(AudioSlice::ALL.len(), 4);
    // The fifteen speed steps of a row, and the sample as recorded.
    for step in 14..=28u8 {
        let speed = f32::from(step) * 0.05;
        let cue = SoundCue {
            base: AudioBase::Tower,
            speed,
            slice: AudioSlice::Tick,
            gain: 0.5,
            notes: Vec::new(),
        };
        let voice = Candidate::voiced(&cue, 0.5, true, Origin::Other);
        assert_eq!(voice.step, step);
        assert!(close(voice.variant().speed(), speed));
        assert!(close(voice.gain, 0.25));
        assert_eq!(voice.cue, AudioCue::Tower);
    }
    assert_eq!(Variant::from(AudioCue::Hit).speed(), 1.0);
    assert_eq!(
        Candidate::local(AudioCue::Hit).variant(),
        AudioCue::Hit.into()
    );
    for (base, cue) in [
        (AudioBase::Melee, AudioCue::Melee),
        (AudioBase::Arrow, AudioCue::Arrow),
        (AudioBase::Arcane, AudioCue::Arcane),
        (AudioBase::Holy, AudioCue::Holy),
        (AudioBase::Caster, AudioCue::Caster),
        (AudioBase::Tower, AudioCue::Tower),
        (AudioBase::Bluff, AudioCue::Bluff),
        (AudioBase::RadiantCharge, AudioCue::RadiantCharge),
        (AudioBase::RadiantBeam, AudioCue::RadiantBeam),
        (AudioBase::BladeSwing, AudioCue::BladeSwing),
        (AudioBase::BladeHit, AudioCue::BladeHit),
        (AudioBase::GuardHit, AudioCue::GuardHit),
        (AudioBase::RallyCast, AudioCue::RallyCast),
        (AudioBase::RallyHeal, AudioCue::RallyHeal),
        (AudioBase::RampageWindup, AudioCue::RampageWindup),
    ] {
        assert_eq!(AudioCue::for_base(base), cue);
        assert_eq!(base.id(), cue.id());
    }
    assert_eq!(AudioBase::ALL.len(), 15);

    // The detune follows from the id alone, stays within 3 % and varies from id to id.
    let mut factors: Vec<f32> = (0..2000).map(detune).collect();
    assert!(factors.iter().all(|factor| (0.97..=1.03).contains(factor)));
    assert_eq!(factors, (0..2000).map(detune).collect::<Vec<_>>());
    factors.sort_by(f32::total_cmp);
    assert!(factors[0] < 0.975 && factors[1999] > 1.025);
    factors.dedup();
    assert!(factors.len() > 1000);
    // Only a voice of a row is detuned.
    let row = |id| Origin::Row {
        moment: Moment::Impact,
        row: "smite",
        actor: 1,
        id,
    };
    let voice = |origin| Candidate::plain(AudioCue::Holy, 1.0, origin);
    assert_eq!(voice(row(41)).detune(), detune(41));
    assert_ne!(voice(row(41)).detune(), voice(row(42)).detune());
    for origin in [
        Origin::Other,
        Origin::Attack {
            actor: 1,
            sequence: 41,
        },
        Origin::Receipt {
            id: 41,
            source: CombatEntity::default(),
            slot: None,
            style: ProjectileStyle::Standard,
        },
    ] {
        assert_eq!(voice(origin).detune(), 1.0);
    }
}

#[test]
fn one_rocket_explosion_is_heard_across_victims_even_when_the_first_hit_is_shielded() {
    let mut cursor = EventCursor::default();
    cursor.accept((1, 1), &GameState::Running, Some(local()), &[]);
    let area = shared::combat::AreaImpact {
        id: 77,
        skill: shared::loadout::SkillId::WildRocket,
        center: [0.0, 0.0],
        radius: 3.0,
    };
    let hits: Vec<_> = (1..=5)
        .map(|id| CombatEvent {
            area_impact: Some(area),
            amount: if id == 1 { 0.0 } else { 20.0 },
            ..event(id, ProjectileStyle::Rocket)
        })
        .collect();
    let cues = cursor
        .accept((1, 1), &GameState::Running, Some(local()), &hits[..1])
        .1;
    assert_eq!(cues.len(), 1);
    assert!(has(&cues, AudioCue::for_style(ProjectileStyle::Rocket)));
    assert!(
        cursor
            .accept((1, 1), &GameState::Running, Some(local()), &hits)
            .1
            .is_empty()
    );
    cursor.accept((1, 2), &GameState::Running, Some(local()), &[]);
    assert!(has(
        &cursor
            .accept((1, 2), &GameState::Running, Some(local()), &hits)
            .1,
        AudioCue::for_style(ProjectileStyle::Rocket)
    ));
}

#[test]
fn a_radiance_burst_and_a_core_hit_have_voices_of_their_own_once_a_frame() {
    let registry = target();
    let me = local().id;
    let ray = slot_of(HeroClass::Dawnweaver, "dawn_ray");
    let dawnweaver = [heard_hero(me, HeroClass::Dawnweaver, ray)];
    // The ray bursts a mark and hits inside its core. The burst comes first and names the
    // same action as the hit that set it off.
    let burst = CombatEvent {
        radiance_burst: true,
        ..dealt(1, me, Some(ray))
    };
    let core = CombatEvent {
        core_hit: true,
        ..dealt(2, me, Some(ray))
    };
    let styled = receipts(&[burst.clone(), core.clone()]);
    assert!(
        !styled
            .iter()
            .any(|candidate| matches!(candidate.origin, Origin::Receipt { id: 1, .. })),
        "a burst is no second hit"
    );
    let cues = voiced(&registry, &dawnweaver, &[], &[], styled);
    assert_eq!(cues.len(), 3);
    let impacts: Vec<_> = cues
        .iter()
        .filter(|candidate| row_of(candidate) == Some((Moment::Impact, "dawn_ray")))
        .collect();
    assert_eq!(impacts.len(), 1);
    assert!(matches!(impacts[0].origin, Origin::Row { id: 2, .. }));
    for cue in [AudioCue::RadianceBurst, AudioCue::RadiantCore] {
        let voices: Vec<_> = cues
            .iter()
            .filter(|candidate| candidate.cue == cue)
            .collect();
        assert_eq!(voices.len(), 1, "{cue:?}");
        assert_eq!(voices[0].variant(), Variant::from(cue));
        assert_eq!(voices[0].origin, Origin::Other);
        // The local hero's own burst and core hit are heard in full however far away.
        assert!(close(voices[0].gain, 1.0), "{cue:?}");
    }
    let far = |receipt: &CombatEvent| CombatEvent {
        x: 40.0,
        ..receipt.clone()
    };
    let cues = receipts(&[far(&burst), far(&core)]);
    assert!(has(&cues, AudioCue::RadianceBurst) && has(&cues, AudioCue::RadiantCore));

    // Several marks and core hits of another hero in one frame are one burst and one core
    // note, as loud as the loudest of them, heard by distance.
    let other = |id: u64, x: f32, burst: bool| CombatEvent {
        x,
        radiance_burst: burst,
        core_hit: !burst,
        ..dealt(id, 9, Some(ray))
    };
    let teamfight = receipts(&[
        other(1, 30.0, true),
        other(2, 21.0, true),
        other(3, 33.0, true),
        other(4, 30.0, false),
        other(5, 21.0, false),
    ]);
    for cue in [AudioCue::RadianceBurst, AudioCue::RadiantCore] {
        let voices: Vec<_> = teamfight
            .iter()
            .filter(|candidate| candidate.cue == cue)
            .collect();
        assert_eq!(voices.len(), 1, "{cue:?}");
        assert!(close(voices[0].gain, 0.25), "{cue:?}");
    }
    // Beyond earshot neither is heard, unless the local hero is the victim.
    let distant = [other(1, 40.0, true), other(2, 40.0, false)];
    let cues = receipts(&distant);
    assert!(!has(&cues, AudioCue::RadianceBurst) && !has(&cues, AudioCue::RadiantCore));
    let on_me = distant.map(|receipt| CombatEvent {
        target: CombatEntity {
            kind: CombatEntityKind::Player,
            id: me,
        },
        ..receipt
    });
    let cues = receipts(&on_me);
    for cue in [
        AudioCue::RadianceBurst,
        AudioCue::RadiantCore,
        AudioCue::Hit,
    ] {
        assert!(
            cues.iter()
                .any(|candidate| candidate.cue == cue && close(candidate.gain, 1.0)),
            "{cue:?}"
        );
    }
    // A burst or a core hit a shield absorbed whole is not heard; a hit outside the core
    // has no core note.
    let absorbed = [burst.clone(), core.clone()].map(|receipt| CombatEvent {
        amount: 0.0,
        ..receipt
    });
    assert!(receipts(&absorbed).is_empty());
    let edge = receipts(&[dealt(2, me, Some(ray))]);
    assert!(!has(&edge, AudioCue::RadiantCore) && !has(&edge, AudioCue::RadianceBurst));

    // Both add to a hit that has a voice already: they are admitted after every other
    // voice of the frame, the release of the ray included.
    for cue in [AudioCue::RadianceBurst, AudioCue::RadiantCore] {
        assert!(
            AudioCue::ALL
                .into_iter()
                .filter(|other| !matches!(other, AudioCue::RadianceBurst | AudioCue::RadiantCore))
                .all(|other| other.priority() < cue.priority())
        );
    }
}

/// Every voice of every row is a variant of its own (sample, speed step and slice), at every
/// moment: cast, telegraph, recast, release, impact and the basic attacks. Two rows that
/// share one silence each other through its cooldown, and a listener cannot tell them apart.
#[test]
fn every_voice_of_every_row_is_a_variant_of_its_own() {
    // Shares between rows of other heroes that predate this check; each belongs to the pass
    // of its own heroes. The list may only shrink.
    const PRE_EXISTING: [[&str; 2]; 11] = [
        ["nightfall.cast", "pyroblast.impact"],
        ["shadow_lash.cast", "thorn_volley.impact"],
        ["shadow_lash.impact", "thorn_volley.cast"],
        ["arc_bolt.impact", "frost_lance.cast"],
        ["winter_divide.cast", "winter_divide.impact"],
        ["dagger_lethal_blow.cast", "mirror_guard.impact"],
        ["dagger_lethal_blow.impact", "fourfold_duel.cast"],
        ["dagger_backstab.impact", "edgeweaver.basic"],
        ["adventurer.basic", "dagger_deadly_blow.impact"],
        ["mountain_echo.recast", "primal_maul.impact"],
        ["chainkeeper.basic", "iron_hook.recast"],
    ];
    let registry = target();
    let mut voices: BTreeMap<Variant, Vec<String>> = BTreeMap::new();
    let mut add = |cue: &SoundCue, name: String| {
        let variant = Candidate::voiced(cue, 1.0, false, Origin::Other).variant();
        voices.entry(variant).or_default().push(name);
    };
    for (id, profile) in registry.rows() {
        let sound = profile.sound.as_ref().unwrap();
        for (moment, cue) in [
            ("cast", &sound.cast),
            ("telegraph", &sound.telegraph),
            ("recast", &sound.recast),
            ("release", &sound.release),
            ("impact", &sound.impact),
            ("heal", &sound.heal),
        ] {
            if let Some(cue) = cue {
                add(cue, format!("{id}.{moment}"));
            }
        }
    }
    for class in HeroClass::ALL {
        let basic = registry.basic(class).unwrap();
        add(
            basic.sound.as_ref().unwrap(),
            format!("{}.basic", class.id()),
        );
        if let Some(cue) = &basic.swing_sound {
            add(cue, format!("{}.swing", class.id()));
        }
        if let Some(cue) = basic
            .rockets
            .as_ref()
            .and_then(|rockets| rockets.sound.as_ref())
        {
            add(cue, format!("{}.rockets", class.id()));
        }
    }
    assert!(voices.values().map(Vec::len).sum::<usize>() > 150);
    let mut shared: Vec<Vec<String>> = voices
        .into_values()
        .filter(|rows| rows.len() > 1)
        .map(|mut rows| {
            rows.sort();
            rows
        })
        .collect();
    shared.sort();
    let mut known: Vec<Vec<String>> = PRE_EXISTING
        .iter()
        .map(|pair| {
            let mut rows: Vec<String> = pair.iter().map(|row| row.to_string()).collect();
            rows.sort();
            rows
        })
        .collect();
    known.sort();
    assert_eq!(shared, known);
    // In particular no voice of the Dawnweaver is shared.
    assert!(shared.iter().flatten().all(|row| !row.starts_with("dawn")));
}
