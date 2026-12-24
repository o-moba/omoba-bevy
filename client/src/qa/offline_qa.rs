//! Opt-in native smoke. Synthetic actions use production UI/network handlers;
//! screenshots come from the real renderer, without starting any server.
use crate::{
    frontend::AppScreen,
    net::{ClientSession, NetworkCommand, NetworkPlayerId, SessionUiCommand, TargetId, TargetKind},
    pause_menu::PauseMenuState,
    player::{MovementTarget, Player},
};
use bevy::{
    app::AppExit,
    ecs::system::RunSystemOnce,
    input::touch::{TouchInput, TouchPhase},
    prelude::*,
    render::view::screenshot::{ScreenshotCaptured, save_to_disk},
    window::PrimaryWindow,
};
use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant},
};
pub(crate) struct OfflineQaPlugin;
#[derive(Resource)]
struct Qa {
    directory: PathBuf,
    stage: u8,
    started: Instant,
    since: Instant,
    origin: Vec3,
    moved: f32,
    hit: bool,
    restored: bool,
    expected_server: String,
    target_id: u64,
    kit_feedback: bool,
    reentered: bool,
    quick_buy_requested: bool,
    quick_buy_confirmed: bool,
    chat_sent: bool,
    chat_confirmed: bool,
    chat_readable: bool,
    chat_layout: serde_json::Value,
    debug_layout: serde_json::Value,
    chat_captured: bool,
    portrait_selected: bool,
    recall_confirmed: bool,
    recall_visible_since: Option<Instant>,
    recall_visual_submitted: bool,
    recall_readback_active: bool,
    recall_diagnostic: serde_json::Value,
    reaction_sent: bool,
    reaction_confirmed: bool,
    proof_step: u8,
    completed_captures: HashSet<String>,
    shop_frames: Vec<serde_json::Value>,
    shop_drag: Option<(Vec2, Vec2)>,
    shop_scrolls: u8,
    rematch_round: u64,
    rematch_bots: Vec<Vec2>,
}
impl Plugin for OfflineQaPlugin {
    fn build(&self, app: &mut App) {
        if let Some(directory) = std::env::var_os("OMOBA_ARAM_SMOKE_DIR").map(PathBuf::from) {
            std::fs::create_dir_all(&directory).expect("ARAM QA directory");
            let role = std::env::var("OMOBA_ARAM_SMOKE_ROLE").ok().map(|role| {
                shared::HeroClass::from_id(&role)
                    .filter(|class| shared::aram::STARTER_CLASSES.contains(class))
                    .expect("OMOBA_ARAM_SMOKE_ROLE must be warrior, ranger or cleric")
            });
            let class = std::env::var("OMOBA_ARAM_SMOKE_CLASS").ok().map(|id| {
                shared::HeroClass::from_id(&id).expect("OMOBA_ARAM_SMOKE_CLASS must be a hero ID")
            });
            app.insert_resource(AramQa {
                directory,
                role,
                class: role.or(class).unwrap_or(shared::HeroClass::Ranger),
                switched: false,
                proof: Default::default(),
                step: 0,
                started: Instant::now(),
                origin: Vec3::ZERO,
                moved: 0.0,
                opening_hotbar: None,
                desktop: crate::platform::ui_profile() == crate::platform::UiProfile::Desktop,
                bridge_view: role == Some(shared::HeroClass::Ranger)
                    && std::env::var("OMOBA_ARAM_SMOKE_BRIDGE").as_deref() == Ok("1"),
                haste_acknowledged: false,
                dash_sequence: 0,
                dash_from: Vec2::ZERO,
                dash_forward_meters: 0.0,
                recall_acknowledged: false,
            })
            .insert_resource(bevy::winit::WinitSettings::continuous())
            .add_systems(
                PreUpdate,
                (focus, drive_aram.after(bevy::ui::UiSystems::Focus)),
            )
            .add_systems(
                Update,
                fixture_window.before(crate::mobile_controls::MobileControlsSet::Layout),
            )
            .add_systems(Last, fixture_pacing);
            return;
        }
        let Some(directory) = std::env::var_os("OMOBA_OFFLINE_SMOKE_DIR").map(PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&directory).expect("QA directory");
        app.insert_resource(Qa {
            directory,
            stage: 0,
            started: Instant::now(),
            since: Instant::now(),
            origin: Vec3::ZERO,
            moved: 0.0,
            hit: false,
            restored: false,
            target_id: 0,
            kit_feedback: false,
            reentered: false,
            quick_buy_requested: false,
            quick_buy_confirmed: false,
            chat_sent: false,
            chat_confirmed: false,
            chat_readable: false,
            chat_layout: serde_json::Value::Null,
            debug_layout: serde_json::Value::Null,
            chat_captured: false,
            portrait_selected: false,
            recall_confirmed: false,
            recall_visible_since: None,
            recall_visual_submitted: false,
            recall_readback_active: false,
            recall_diagnostic: serde_json::Value::Null,
            reaction_sent: false,
            reaction_confirmed: false,
            proof_step: 0,
            completed_captures: HashSet::new(),
            shop_frames: Vec::new(),
            shop_drag: None,
            shop_scrolls: 0,
            rematch_round: 0,
            rematch_bots: Vec::new(),
            expected_server: std::env::var("GAME_SERVER_ADDR").unwrap_or_default(),
        })
        .insert_resource(bevy::winit::WinitSettings::continuous())
        .add_systems(PreUpdate, (focus, drive.after(bevy::ui::UiSystems::Focus)))
        .add_systems(
            Update,
            fixture_window.before(crate::mobile_controls::MobileControlsSet::Layout),
        )
        .add_systems(Last, (fixture_pacing, capture_recall))
        .add_systems(
            PostUpdate,
            surroundings_camera.before(bevy::transform::TransformSystems::Propagate),
        );
    }
}

#[derive(Resource)]
struct AramQa {
    directory: PathBuf,
    role: Option<shared::HeroClass>,
    class: shared::HeroClass,
    switched: bool,
    proof: AramRoleProof,
    step: u8,
    started: Instant,
    origin: Vec3,
    moved: f32,
    opening_hotbar: Option<[&'static str; 4]>,
    desktop: bool,
    bridge_view: bool,
    haste_acknowledged: bool,
    dash_sequence: u64,
    dash_from: Vec2,
    dash_forward_meters: f32,
    recall_acknowledged: bool,
}

#[derive(Default)]
struct AramRoleProof {
    step: u8,
    before_round: u64,
    opening_wave: Option<(u64, f32)>,
    target: Option<TargetId>,
    local: u64,
    sequence: u64,
    hotbar: Option<[&'static str; 4]>,
    rematch_hotbar: Option<[&'static str; 4]>,
    draw: Option<String>,
    draw_captured: bool,
    flight_captured: bool,
    receipt: Option<shared::combat::CombatEvent>,
    shield_hp: Option<f32>,
    shield_requested: bool,
    finished_at: Option<Instant>,
    rematch: bool,
}

fn aram_hotbar(world: &mut World, class: shared::HeroClass) -> Option<[&'static str; 4]> {
    use crate::ui::{TestId, widgets::game::AbilityView};
    let touch = world
        .get_resource::<crate::mobile_controls::MobileControls>()
        .is_some_and(|mobile| mobile.enabled)
        && !world
            .get_resource::<crate::gamepad::GamepadControls>()
            .is_some_and(|pad| pad.active);
    let slots = if touch {
        [
            "MobileAbility-0",
            "MobileAbility-1",
            "MobileAbility-2",
            "MobileAbility-3",
        ]
    } else {
        ["SkillSlot-Q", "SkillSlot-W", "SkillSlot-E", "SkillSlot-R"]
    };
    let mut found = [None; 4];
    for (view, layout, visible, id, parent) in world
        .query::<(
            &AbilityView,
            &ComputedNode,
            &InheritedVisibility,
            Option<&TestId>,
            Option<&ChildOf>,
        )>()
        .iter(world)
    {
        let id = if touch {
            parent
                .and_then(|parent| world.get::<Name>(parent.parent()))
                .map(Name::as_str)
        } else {
            id.map(TestId::as_str)
        };
        let Some(index) = slots.iter().position(|slot| Some(*slot) == id) else {
            continue;
        };
        let expected = class.ability(shared::SkillSlot::ALL[index]);
        if visible.get() && layout.size().min_element() > 0.0 && view.ability == Some(expected.id) {
            found[index] = view.ability;
        }
    }
    let [Some(q), Some(w), Some(e), Some(r)] = found else {
        return None;
    };
    Some([q, w, e, r])
}

fn aram_identity(world: &mut World, expected: shared::HeroClass) -> Option<(Entity, u64, u64)> {
    use crate::net::{NetworkAvatar, NetworkHeroClass, PlayerCosmeticAction, PlayerHandheld};
    use crate::sprite::PlayerVisualMode;
    let (entity, id, class, avatar, weapon, action) = world
        .query_filtered::<(
            Entity,
            &NetworkPlayerId,
            &NetworkHeroClass,
            &NetworkAvatar,
            &PlayerHandheld,
            &PlayerCosmeticAction,
        ), With<Player>>()
        .single(world)
        .ok()?;
    let default_handheld = shared::handheld::HandheldSelection::ClassDefault;
    let expected_weapon = if expected == shared::HeroClass::Cleric {
        Some("dawn-scepter")
    } else {
        default_handheld.resolve(expected)
    };
    if class.0 != expected
        || avatar.0.as_deref() != Some(expected.default_avatar_slug())
        || weapon.0.resolve(expected) != expected_weapon
    {
        return None;
    }
    let (id, sequence) = (id.0, action.sequence);
    if expected_weapon.is_none()
        || *world.resource::<PlayerVisualMode>() == PlayerVisualMode::Sprite2d
    {
        return Some((entity, id, sequence));
    }
    let held = world
        .query::<&crate::held_weapons::HeldWeapon>()
        .iter(world)
        .filter(|held| held.owner == entity)
        .any(|held| Some(held.id.as_str()) == expected_weapon);
    held.then_some((entity, id, sequence))
}

fn capture_aram(world: &mut World, file: PathBuf) {
    let target = world.get_resource::<super::offscreen::Surface>();
    let screenshot = super::offscreen::screenshot(target.map(|surface| &surface.image));
    world.spawn(screenshot).observe(save_to_disk(file));
}

fn prove_aram_role(
    world: &mut World,
    role: shared::HeroClass,
    proof: &mut AramRoleProof,
    screen: AppScreen,
    files: &std::path::Path,
) -> bool {
    let capture = |world: &mut World, name: &str| {
        capture_aram(world, files.join(name));
    };
    let slot = match role {
        shared::HeroClass::Warrior => 3,
        shared::HeroClass::Ranger => 2,
        _ => 1,
    };
    match proof.step {
        0 if screen == AppScreen::InMatch => {
            let Some((_, local, sequence)) = aram_identity(world, role) else {
                return false;
            };
            let Some(hotbar) = aram_hotbar(world, role) else {
                return false;
            };
            if role == shared::HeroClass::Ranger {
                let Some(wave) = crate::net::qa_aram_opening_wave(world) else {
                    return false;
                };
                proof.opening_wave = Some(wave);
            }
            proof.local = local;
            proof.sequence = sequence;
            proof.hotbar = Some(hotbar);
            proof.before_round = world
                .resource::<crate::net::GameStateSnapshot>()
                .meta
                .match_id;
            let Some(target) = crate::net::qa_aram_recipient(world, role, None) else {
                return false;
            };
            proof.target = Some(target);
            world.write_message(NetworkCommand::Cast { slot, target });
            proof.step = 1;
        }
        1 => {
            let Some((owner, _, sequence)) = aram_identity(world, role) else {
                return false;
            };
            // Bevy accepts one screenshot per window each frame. An instant
            // heal can report its cast and recipient in the same snapshot.
            let mut requested_capture = false;
            let visible_draw = role != shared::HeroClass::Ranger
                || world
                    .query::<(
                        &crate::held_weapons::HeldWeapon,
                        &crate::held_weapons::AramBow,
                    )>()
                    .iter(world)
                    .any(|(weapon, bow)| weapon.owner == owner && bow.drawn >= 0.60);
            if sequence > proof.sequence && visible_draw && !proof.draw_captured {
                proof.draw = world
                    .query::<&crate::player::PlayerAnimationBinding>()
                    .iter(world)
                    .find_map(|binding| binding.qa_motion(owner).map(str::to_owned));
                if proof.draw.is_some() {
                    capture(world, "04-aram-action.png");
                    proof.draw_captured = true;
                    requested_capture = true;
                }
            }
            if role == shared::HeroClass::Ranger
                && !proof.flight_captured
                && !requested_capture
                && world
                    .query::<&crate::net::NetworkProjectile>()
                    .iter(world)
                    .any(|arrow| {
                        arrow.owner_id == proof.local
                            && arrow.action_slot == Some(slot)
                            && arrow.style == shared::combat::ProjectileStyle::Arrow
                    })
            {
                capture(world, "05-aram-arrow.png");
                proof.flight_captured = true;
                requested_capture = true;
            }
            if let Some(event) = world
                .resource::<crate::net::GameStateSnapshot>()
                .combat_events
                .iter()
                .find(|event| {
                    event.source.id == proof.local
                        && event.action_slot == Some(slot)
                        && if role == shared::HeroClass::Cleric {
                            event.target.id != proof.local && event.healing.is_some()
                        } else {
                            event.target.id == proof.target.unwrap().id && event.amount > 0.0
                        }
                })
                .cloned()
            {
                if role == shared::HeroClass::Cleric {
                    // Renew may prefer an ally damaged naturally by the wave.
                    // Use the authoritative recipient for the shield proof.
                    proof.target = Some(TargetId {
                        id: event.target.id,
                        kind: TargetKind::Player,
                    });
                }
                proof.receipt = Some(event);
            }
            if proof.receipt.is_some()
                && proof.draw_captured
                && !requested_capture
                && (role != shared::HeroClass::Ranger || proof.flight_captured)
            {
                capture(world, "06-aram-receipt.png");
                proof.step = 2;
            }
        }
        2 if files.join("06-aram-receipt.png").is_file() => {
            if role == shared::HeroClass::Cleric {
                if !proof.shield_requested {
                    let ready = world
                        .query_filtered::<&crate::net::PlayerSkillCooldowns, With<Player>>()
                        .single(world)
                        .is_ok_and(|cooldown| cooldown.recovery_secs <= 0.0);
                    if ready {
                        // Keep the same ally within range while the screenshot is read back.
                        let target = proof.target.unwrap();
                        let _ = crate::net::qa_aram_recipient(world, role, Some(target.id));
                        world.write_message(NetworkCommand::Cast { target, slot: 3 });
                        proof.shield_requested = true;
                    }
                    return false;
                }
                if proof.shield_hp.is_none() {
                    let recipient = proof.target.unwrap().id;
                    proof.shield_hp = world
                        .query::<(&NetworkPlayerId, &crate::net::PlayerLoadout)>()
                        .iter(world)
                        .find_map(|(id, loadout)| {
                            (id.0 == recipient).then_some(loadout.0.as_ref()?.shield_hp)
                        })
                        .filter(|hp| *hp > 0.0);
                    if proof.shield_hp.is_some() {
                        capture(world, "06b-aram-shield.png");
                    }
                    return false;
                }
                if !files.join("06b-aram-shield.png").is_file() {
                    return false;
                }
            }
            crate::net::qa_finish_match(world);
            proof.finished_at = Some(Instant::now());
            proof.step = 3;
        }
        3 if screen == AppScreen::PostMatch
            && proof
                .finished_at
                .is_some_and(|start| start.elapsed() > Duration::from_secs(1))
            && ui_ready(world, "PostMatchPlayAgain") =>
        {
            if press(world, "PostMatchPlayAgain") {
                proof.step = 4;
            }
        }
        4 if screen == AppScreen::InMatch => {
            proof.rematch_hotbar = aram_hotbar(world, role);
            proof.rematch = world
                .resource::<crate::net::GameStateSnapshot>()
                .meta
                .match_id
                > proof.before_round
                && aram_identity(world, role).is_some_and(|(_, _, sequence)| sequence == 0)
                && proof.rematch_hotbar == proof.hotbar;
            if proof.rematch {
                capture(world, "07-aram-rematch.png");
                proof.step = 5;
            }
        }
        5 => return files.join("07-aram-rematch.png").is_file(),
        _ => {}
    }
    false
}

fn drive_aram(world: &mut World) {
    let Some(mut qa) = world.remove_resource::<AramQa>() else {
        return;
    };
    let screen = *world.resource::<State<AppScreen>>().get();
    let capture = |world: &mut World, name| {
        capture_aram(world, qa.directory.join(name));
    };
    let viewport = if qa.role.is_some() {
        [1280, 720]
    } else {
        [852, 393]
    };
    // Walk closer for the opt-in art capture, using the normal follow camera.
    let (opening, evidence_distance) = match (qa.bridge_view, qa.role) {
        (true, _) => (40.0, 38.0),
        (false, Some(_)) => (26.0, 23.0),
        (false, None) => (17.0, 8.0),
    };
    let advanced = match qa.step {
        0 => {
            if let Ok(mut window) = world
                .query_filtered::<&mut Window, With<PrimaryWindow>>()
                .single_mut(world)
            {
                window.resolution.set_scale_factor_override(Some(1.0));
                window
                    .resolution
                    .set(viewport[0] as f32, viewport[1] as f32);
            }
            true
        }
        1 if screen == AppScreen::Home
            && qa.started.elapsed() >= Duration::from_secs(2)
            && ui_ready(world, "HomeModePicker") =>
        {
            capture(world, "01-aram-home.png");
            true
        }
        2 if qa.directory.join("01-aram-home.png").is_file() => super::play_mode(world, "HomeAram"),
        3 if screen == AppScreen::HeroSelect
            && shared::HeroClass::ALL
                .iter()
                .all(|class| ui_ready(world, &format!("ClassButton-{}", class.id()))) =>
        {
            capture(world, "02-aram-roles.png");
            true
        }
        4 if qa.directory.join("02-aram-roles.png").is_file() => {
            if qa.role.is_some() && !qa.switched {
                let alternate = if qa.class == shared::HeroClass::Warrior {
                    "ranger"
                } else {
                    "warrior"
                };
                qa.switched = press(world, &format!("ClassButton-{alternate}"));
                false
            } else {
                let id = format!("ClassButton-{}", qa.class.id());
                scroll_class_into_view(world, &id) && press(world, &id)
            }
        }
        5 if ui_ready(world, "FindMatchButton") => press(world, "FindMatchButton"),
        6 if screen == AppScreen::InMatch => {
            if world
                .resource::<crate::help_overlay::HelpOverlayVisible>()
                .0
            {
                press(world, "HelpDismissButton");
                false
            } else if gameplay_ready(world, false)
                && let Ok((entity, pose)) = world
                    .query_filtered::<(Entity, &Transform), With<Player>>()
                    .single(world)
            {
                qa.origin = pose.translation;
                let step = Vec3::new(-qa.origin.x.signum() * opening, 0.0, 1.5);
                world.entity_mut(entity).insert(MovementTarget {
                    target: qa.origin + step,
                });
                true
            } else {
                false
            }
        }
        7 => {
            qa.moved = world
                .query_filtered::<&Transform, With<Player>>()
                .single(world)
                .map_or(0.0, |pose| pose.translation.xz().distance(qa.origin.xz()));
            let game = world.resource::<crate::net::GameStateSnapshot>();
            let roster = game
                .scoreboard
                .as_ref()
                .map_or(0, |board| board.players.len());
            let aram = game.geometry_id == shared::map::ARAM_GEOMETRY_ID
                && world.resource::<crate::maps::MapLayout>().is_aram();
            let structures = world
                .query::<&crate::net::NetworkStructure>()
                .iter(world)
                .count();
            let wave = world
                .query::<&crate::net::NetworkMinion>()
                .iter(world)
                .next()
                .is_some();
            let controls = !qa.desktop
                || ["DesktopRecall", "DesktopDash", "DesktopHaste"]
                    .into_iter()
                    .all(|id| ui_ready(world, id));
            if qa.moved >= evidence_distance
                && aram
                && roster == 6
                && structures == 4
                && wave
                && controls
                && aram_identity(world, qa.class).is_some()
                && let Some(hotbar) = aram_hotbar(world, qa.class)
            {
                qa.opening_hotbar = Some(hotbar);
                capture(world, "03-aram-match.png");
                true
            } else {
                false
            }
        }
        8 if qa.directory.join("03-aram-match.png").is_file() => {
            if let Some(role) = qa.role {
                if prove_aram_role(world, role, &mut qa.proof, screen, &qa.directory) {
                    world.write_message(SessionUiCommand::LeaveMatch);
                    true
                } else {
                    false
                }
            } else if qa.desktop {
                world
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(crate::input_bindings::HASTE_BINDING.0);
                true
            } else {
                world.write_message(SessionUiCommand::LeaveMatch);
                true
            }
        }
        9 if qa.desktop && qa.role.is_none() => {
            let Ok((pose, utility)) = world
                .query_filtered::<(&Transform, &crate::net::PlayerUtility), With<Player>>()
                .single(world)
            else {
                world.insert_resource(qa);
                return;
            };
            qa.haste_acknowledged = utility.state.haste_active_secs > 0.0;
            if qa.haste_acknowledged {
                qa.dash_sequence = utility.state.dash_sequence;
                qa.dash_from = pose.translation.xz();
                let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
                keys.release(crate::input_bindings::HASTE_BINDING.0);
                keys.press(crate::input_bindings::DASH_BINDING.0);
            }
            qa.haste_acknowledged
        }
        10 if qa.desktop && qa.role.is_none() => {
            let dash_acknowledged = world
                .query_filtered::<(&Transform, &crate::net::PlayerUtility), With<Player>>()
                .single(world)
                .is_ok_and(|(pose, utility)| {
                    if utility.state.dash_sequence <= qa.dash_sequence {
                        return false;
                    }
                    qa.dash_forward_meters =
                        (pose.translation.x - qa.dash_from.x) * -qa.origin.x.signum();
                    (2.0..=6.5).contains(&qa.dash_forward_meters)
                });
            if dash_acknowledged {
                let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
                keys.release(crate::input_bindings::DASH_BINDING.0);
                keys.press(crate::input_bindings::RECALL_BINDING.0);
            }
            dash_acknowledged
        }
        11 if qa.desktop && qa.role.is_none() => {
            qa.recall_acknowledged = world
                .query_filtered::<&crate::net::PlayerUtility, With<Player>>()
                .single(world)
                .is_ok_and(|utility| utility.state.recall_remaining_secs > 0.0);
            if qa.recall_acknowledged {
                world
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .release(crate::input_bindings::RECALL_BINDING.0);
                world.write_message(SessionUiCommand::LeaveMatch);
            }
            qa.recall_acknowledged
        }
        _ => false,
    };
    if advanced {
        qa.step += 1;
    }
    // The baseline desktop smoke owns the input regression. The role runs
    // return Home as soon as the new round has the correct rebuilt actor.
    let test_utilities = qa.desktop && qa.role.is_none();
    let final_step = if test_utilities { 12 } else { 9 };
    let restored = qa.step == final_step
        && screen == AppScreen::Home
        && !world.resource::<ClientSession>().is_offline()
        && !world.resource::<crate::maps::MapLayout>().is_aram();
    if restored || qa.started.elapsed() > Duration::from_secs(100) {
        std::fs::write(
            qa.directory.join("result.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "pass": restored, "step": qa.step, "screen": format!("{screen:?}"),
                "moved_meters": qa.moved, "viewport": viewport,
                "role": qa.role.map(|role| role.id()),
                "selected_class": qa.class.id(),
                "opening_hotbar": qa.opening_hotbar,
                "role_evidence": qa.role.map(|role| serde_json::json!({
                    "step": qa.proof.step, "avatar": role.default_avatar_slug(),
                    "switched_in_picker": qa.switched, "motion": qa.proof.draw,
                    "hotbar": qa.proof.hotbar, "rematch_hotbar": qa.proof.rematch_hotbar,
                    "opening_wave": qa.proof.opening_wave.map(|(minion, ahead)| serde_json::json!({
                        "allied_minion_id": minion, "ahead_of_ranger": ahead,
                    })),
                    "arrow_in_flight": qa.proof.flight_captured,
                    "receipt": qa.proof.receipt, "shield_hp": qa.proof.shield_hp,
                    "rematch_preserved_kit": qa.proof.rematch,
                })),
                "desktop_utilities": test_utilities.then_some(serde_json::json!({
                    "haste_acknowledged": qa.haste_acknowledged,
                    "dash_forward_meters": qa.dash_forward_meters,
                    "recall_acknowledged": qa.recall_acknowledged,
                })),
            }))
            .unwrap(),
        )
        .expect("ARAM QA result");
        world.write_message(if restored {
            AppExit::Success
        } else {
            AppExit::error()
        });
    } else {
        world.insert_resource(qa);
    }
}

fn scroll_class_into_view(world: &mut World, id: &str) -> bool {
    use crate::ui::focus::node_rect;
    let Some((parent, tile)) = world
        .query::<(
            &crate::ui::TestId,
            &ChildOf,
            &ComputedNode,
            &UiGlobalTransform,
        )>()
        .iter(world)
        .find(|(test_id, ..)| test_id.as_str() == id)
        .map(|(_, parent, node, transform)| (parent.parent(), node_rect(node, transform)))
    else {
        return false;
    };
    let Some(node) = world.get::<ComputedNode>(parent) else {
        return false;
    };
    let Some(transform) = world.get::<UiGlobalTransform>(parent) else {
        return false;
    };
    let viewport = node_rect(node, transform);
    if viewport.contains(tile.center()) {
        return true;
    }
    let scale = node.inverse_scale_factor();
    let max_offset = crate::ui::scroll::max_offset(node);
    if let Some(mut scroll) = world.get_mut::<ScrollPosition>(parent) {
        let delta = (tile.center().y - viewport.center().y) * scale;
        scroll.y = (scroll.y + delta).clamp(0.0, max_offset);
    }
    false
}

fn focus(windows: Query<Entity, With<PrimaryWindow>>, _main: bevy::ecs::system::NonSendMarker) {
    let Ok(entity) = windows.single() else {
        return;
    };
    bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
        if let Some(w) = windows.get_window(entity)
            && !w.has_focus()
        {
            w.focus_window();
        }
    });
}
fn synthetic_focus_enabled() -> bool {
    std::env::var("OMOBA_QA_SYNTHETIC_FOCUS").as_deref() == Ok("1")
}

// Explicit QA fixture input only. This does not claim native OS focus or alter
// the production foreground policy; the normal layout/context systems run next.
fn fixture_window(
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut mobile: ResMut<crate::mobile_controls::MobileControls>,
) {
    if synthetic_focus_enabled() {
        for mut window in &mut windows {
            window.focused = true;
        }
        mobile.focused = true;
    }
}

fn fixture_pacing(mut pacing: ResMut<bevy::winit::WinitSettings>) {
    if synthetic_focus_enabled() {
        // Native background focus can still select Winit's unfocused mode.
        // Keep this opt-in input fixture moving; its cadence is not FPS proof.
        *pacing = bevy::winit::WinitSettings::continuous();
    }
}

fn capture(world: &mut World, qa: &Qa, name: &str) {
    if rematch_only() && !name.starts_with("rematch-") {
        return;
    }
    if overlay_only()
        && !matches!(
            name,
            "01-home.png" | "mist-auto.png" | "mist-stretch.png" | "mist-hidden.png"
        )
    {
        return;
    }
    // Focused modes render exactly their requested evidence state.
    if (std::env::var("OMOBA_OFFLINE_CHAT_QA_ONLY").as_deref() == Ok("1")
        && name != "03-local-chat.png")
        || (debug_only() && name != "01-debug-tools-bottom.png" && name != "01-debug-tools-top.png")
        || (menu_only() && name != "05-game-menu.png")
    {
        return;
    }
    // Reuse verified menus, but never reuse a failed gameplay proof frame.
    let gameplay = matches!(
        name,
        "03-practice.png"
            | "03-local-chat.png"
            | "04-target-recall.png"
            | "09-reentered-wildspark.png"
            | "01-shop-owned-component.png"
            | "02-shop-scrolled-upgrades.png"
    );
    if !gameplay && qa.directory.join(name).exists() {
        return;
    }
    let capture_name = name.to_owned();
    let surface = world.get_resource::<super::offscreen::Surface>();
    let shot = super::offscreen::screenshot(surface.map(|s| &s.image));
    world
        .spawn(shot)
        .observe(save_to_disk(qa.directory.join(name)))
        .observe(
            move |_: On<ScreenshotCaptured>,
                  mut qa: ResMut<Qa>,
                  proof: Res<crate::recall::RecallVisualProof>,
                  utilities: Query<&crate::net::PlayerUtility, With<Player>>| {
                qa.completed_captures.insert(capture_name.clone());
                if capture_name == "04-target-recall.png" {
                    qa.recall_readback_active = proof.drawn_heroes > 0
                        && proof.max_remaining_secs > 0.0
                        && utilities
                            .iter()
                            .any(|utility| utility.state.recall_remaining_secs > 0.0);
                    qa.recall_diagnostic["active_on_readback"] = qa.recall_readback_active.into();
                    qa.recall_diagnostic["remaining_on_readback"] = proof.max_remaining_secs.into();
                }
            },
        );
}

// Last runs after the production PostUpdate recall renderer. A positive timer
// from the previous frame alone cannot qualify this screenshot.
fn capture_recall(world: &mut World) {
    if world.get_resource::<Qa>().is_none_or(|qa| qa.stage != 8) {
        return;
    }
    let mut qa = world.remove_resource::<Qa>().unwrap();
    let proof = world.resource::<crate::recall::RecallVisualProof>();
    let drawn = proof.drawn_heroes;
    let remaining = proof.max_remaining_secs;
    let active = world
        .query_filtered::<&crate::net::PlayerUtility, With<Player>>()
        .iter(world)
        .any(|utility| utility.state.recall_remaining_secs > 0.0);
    qa.recall_diagnostic = serde_json::json!({"drawn_heroes":drawn,"max_remaining_secs":remaining,"local_channel_active":active});
    if drawn > 0 && remaining > 0.0 && active {
        let since = qa.recall_visible_since.get_or_insert_with(Instant::now);
        if since.elapsed() >= Duration::from_millis(500)
            && ui_ready(world, &format!("EnemyPortrait-{}", qa.target_id))
            && ui_ready(world, "SocialReactionBubble")
        {
            qa.recall_confirmed = true;
            qa.recall_visual_submitted = true;
            capture(world, &qa, "04-target-recall.png");
            qa.stage = 9;
            qa.since = Instant::now();
            info!("Offline QA captured stable rendered recall channel");
        }
    } else {
        qa.recall_visible_since = None;
    }
    world.insert_resource(qa);
}

fn ui_ready(world: &mut World, id: &str) -> bool {
    world
        .query::<(
            Option<&crate::ui::TestId>,
            Option<&Name>,
            &ComputedNode,
            Option<&InheritedVisibility>,
        )>()
        .iter(world)
        .any(|(test_id, name, node, visible)| {
            (test_id.is_some_and(|test_id| test_id.as_str() == id)
                || name.is_some_and(|name| name.as_str() == id))
                && node.size().min_element() > 0.0
                && visible.is_none_or(|visible| visible.get())
        })
}

fn drive_practice_picker(world: &mut World, qa: &mut Qa, screen: AppScreen) {
    use crate::frontend::preview::{AvatarPreview, PreviewStatus};
    use crate::net::{NetworkAvatar, NetworkHeroClass};
    use shared::HeroClass;

    const SCREENSHOT: &str = "practice-picker.png";
    let ranger = HeroClass::Ranger;
    let age = qa.since.elapsed();
    let advance = match qa.stage {
        0 if screen == AppScreen::Home && ui_ready(world, "HomeModePicker") => {
            super::play_mode(world, "HomeOfflinePractice")
        }
        1 if screen == AppScreen::HeroSelect
            && HeroClass::ALL
                .into_iter()
                .all(|class| ui_ready(world, &format!("ClassButton-{}", class.id()))) =>
        {
            press(world, "PracticeRole-Carry")
        }
        2 if ui_ready(world, "ClassButton-ranger")
            && !ui_ready(world, "ClassButton-mage")
            && world.resource::<crate::team::TeamSelection>().hero_class
                == HeroClass::default() =>
        {
            press(world, "ClassButton-ranger")
        }
        3 if world.resource::<crate::team::TeamSelection>().hero_class == ranger => {
            press(world, "PracticeRole-All")
        }
        4 if age > Duration::from_millis(400) && ui_ready(world, "ClassButton-mage") => {
            let skin_label_matches = world
                .query::<(&crate::ui::TestId, &Text)>()
                .iter(world)
                .any(|(id, text)| id.as_str() == "PracticeSkinName" && text.0 == "Olive Ranger");
            let preview = world.resource::<AvatarPreview>();
            if skin_label_matches
                && preview.slug.as_deref() == Some(ranger.default_avatar_slug())
                && matches!(
                    preview.status,
                    PreviewStatus::Ready | PreviewStatus::NoAnimations
                )
            {
                capture(world, qa, SCREENSHOT);
                true
            } else {
                false
            }
        }
        5 if qa.completed_captures.contains(SCREENSHOT) => press(world, "FindMatchButton"),
        6 if screen == AppScreen::InMatch && world.resource::<ClientSession>().join_confirmed() => {
            let selected_hero_joined = world
                .query_filtered::<(&NetworkHeroClass, &NetworkAvatar), With<Player>>()
                .single(world)
                .is_ok_and(|(class, skin)| {
                    class.0 == ranger && skin.0.as_deref() == Some(ranger.default_avatar_slug())
                });
            if selected_hero_joined {
                std::fs::write(
                    qa.directory.join("result.json"),
                    serde_json::json!({
                        "pass": true,
                        "roster_count": HeroClass::ALL.len(),
                        "role_filter": "ADC",
                        "joined_class": ranger.id(),
                        "joined_skin": ranger.default_avatar_slug(),
                        "skin_label": "Olive Ranger",
                        "screenshot": SCREENSHOT,
                    })
                    .to_string(),
                )
                .expect("practice picker QA result");
                world.write_message(AppExit::Success);
            }
            false
        }
        _ => false,
    };
    if advance {
        qa.stage += 1;
        qa.since = Instant::now();
    }
}

fn gameplay_ready(world: &mut World, require_mobile: bool) -> bool {
    let mobile = world.resource::<crate::mobile_controls::MobileControls>();
    let session = world.resource::<ClientSession>();
    let game = world.resource::<crate::net::GameStateSnapshot>();
    (!require_mobile || (mobile.enabled && mobile.landscape && mobile.focused))
        && session.is_offline()
        && session.join_confirmed()
        && matches!(game.state, crate::net::GameState::Running)
        && world
            .query_filtered::<&crate::combat::CombatStats, With<Player>>()
            .single(world)
            .is_ok_and(|stats| stats.is_alive())
        && world
            .query_filtered::<&Window, With<PrimaryWindow>>()
            .single(world)
            .is_ok_and(|window| window.focused)
}

fn readable_chat_layout(world: &mut World) -> Option<serde_json::Value> {
    let nodes: Vec<_> = world
        .query::<(
            crate::qa::QaName,
            &ComputedNode,
            &UiGlobalTransform,
            Option<&bevy::ui::CalculatedClip>,
            Option<&InheritedVisibility>,
        )>()
        .iter(world)
        .filter(|(_, node, _, _, visible)| {
            node.size().min_element() > 0.0 && visible.is_none_or(|visible| visible.get())
        })
        .map(|(name, node, transform, clip, _)| {
            let dpi = 1.0 / node.inverse_scale_factor();
            (
                name.as_str().to_owned(),
                crate::ui::gesture::logical_ui_rect(node, transform, None, dpi),
                crate::ui::gesture::logical_ui_rect(node, transform, clip, dpi),
            )
        })
        .collect();
    let (_, _, log) = nodes.iter().find(|(name, _, _)| name == "SocialChatLog")?;
    let (_, message, visible) = nodes
        .iter()
        .find(|(name, _, _)| name == "SocialChatMessage")?;
    if log.height() < 72.0
        || message.height() < 14.0
        || message.min.distance(visible.min) > 0.5
        || message.max.distance(visible.max) > 0.5
        || !log.contains(message.min)
        || !log.contains(message.max)
        || ["SocialSend", "SocialClose"].iter().any(|id| {
            !nodes
                .iter()
                .any(|(name, _, visible)| name == id && visible.height() >= 44.0)
        })
    {
        return None;
    }
    Some(serde_json::json!({
        "history_height": log.height(),
        "message_bounds": [message.min.x, message.min.y, message.max.x, message.max.y],
        "visible_message_bounds": [visible.min.x, visible.min.y, visible.max.x, visible.max.y],
    }))
}

/// Presses the UI-kit button carrying `id` with a `SyntheticPress`.
fn press(world: &mut World, id: &str) -> bool {
    let entity = world
        .query_filtered::<(Entity, &crate::ui::TestId), With<crate::ui::Pressable>>()
        .iter(world)
        .find(|(_, test_id)| test_id.as_str() == id)
        .map(|(entity, _)| entity);
    entity
        .map(|entity| world.write_message(crate::ui::SyntheticPress(entity)))
        .is_some()
}
fn menu_only() -> bool {
    std::env::var("OMOBA_OFFLINE_MENU_QA_ONLY").as_deref() == Ok("1")
}

fn drive_menu(world: &mut World, qa: &mut Qa, age: f32) {
    if qa.proof_step == 0 && age > 1.0 {
        world.resource_mut::<PauseMenuState>().open = true;
        qa.proof_step = 1;
        qa.since = Instant::now();
    } else if qa.proof_step == 1 && age > 1.0 {
        let mut geometry = serde_json::Map::new();
        for (name, node, pose) in world
            .query::<(crate::qa::QaName, &ComputedNode, &UiGlobalTransform)>()
            .iter(world)
        {
            if matches!(
                name.as_str(),
                "PauseMenuPanel"
                    | "PauseMenuMainSection"
                    | "PauseMenuPracticeButton"
                    | "SettingsButton"
                    | "CareerEntryActions"
                    | "PauseMenuResumeButton"
            ) {
                let rect = crate::ui::gesture::logical_ui_rect(node, pose, None, 1.0);
                geometry.insert(name.as_str().to_owned(), serde_json::json!({
                    "min":rect.min.to_array(), "max":rect.max.to_array(), "size":rect.size().to_array(),
                    "overflow_y":((node.content_size().y-node.size().y)*node.inverse_scale_factor()).max(0.0)
                }));
            }
        }
        qa.debug_layout = serde_json::Value::Object(geometry);
        capture(world, qa, "05-game-menu.png");
        qa.proof_step = 2;
    } else if qa.proof_step == 2 && qa.completed_captures.contains("05-game-menu.png") {
        std::fs::write(
            qa.directory.join("menu-geometry.json"),
            serde_json::to_vec_pretty(&qa.debug_layout).unwrap(),
        )
        .unwrap();
        qa.stage = 250;
        world.write_message(AppExit::Success);
    }
}

fn debug_only() -> bool {
    std::env::var("OMOBA_OFFLINE_DEBUG_QA_ONLY").as_deref() == Ok("1") || debug_top_only()
}

fn overlay_only() -> bool {
    std::env::var("OMOBA_OFFLINE_OVERLAY_QA_ONLY").as_deref() == Ok("1")
}

// Attribute the iPad square on the real gameplay stack, preserving the actual
// vignette texture. A paused simulation keeps before/after pixel comparisons valid.
fn drive_overlay(world: &mut World, qa: &mut Qa, age: f32) {
    let mist = world
        .query::<(Entity, &Name)>()
        .iter(world)
        .find(|(_, name)| name.as_str() == "Battlefield edge mist")
        .map(|(e, _)| e)
        .unwrap();
    match qa.proof_step {
        0 if age > 1.0 => {
            assert_eq!(
                world.get::<ImageNode>(mist).unwrap().image_mode,
                NodeImageMode::Stretch
            );
            world.resource_mut::<Time<Virtual>>().pause();
            world.get_mut::<ImageNode>(mist).unwrap().image_mode = NodeImageMode::Auto;
            qa.proof_step = 1;
            qa.since = Instant::now();
        }
        1 if age > 0.5 => {
            capture(world, qa, "mist-auto.png");
            qa.proof_step = 2;
        }
        2 if qa.completed_captures.contains("mist-auto.png") => {
            world.get_mut::<ImageNode>(mist).unwrap().image_mode = NodeImageMode::Stretch;
            qa.proof_step = 3;
            qa.since = Instant::now();
        }
        3 if age > 0.5 => {
            capture(world, qa, "mist-stretch.png");
            qa.proof_step = 4;
        }
        4 if qa.completed_captures.contains("mist-stretch.png") => {
            world.get_mut::<ImageNode>(mist).unwrap().color = Color::NONE;
            qa.proof_step = 5;
            qa.since = Instant::now();
        }
        5 if age > 0.5 => {
            capture(world, qa, "mist-hidden.png");
            qa.proof_step = 6;
        }
        6 if qa.completed_captures.contains("mist-hidden.png") => {
            world.get_mut::<ImageNode>(mist).unwrap().color = Color::WHITE;
            let mut layers = Vec::new();
            for (name, node, image, visible) in world
                .query::<(&Name, &ComputedNode, &ImageNode, &InheritedVisibility)>()
                .iter(world)
            {
                if visible.get() && node.size().x > 500.0 && node.size().y > 500.0 {
                    layers.push(serde_json::json!({"name":name.as_str(),"size":node.size().to_array(),"mode":format!("{:?}",image.image_mode)}));
                }
            }
            std::fs::write(
                qa.directory.join("overlay-layers.json"),
                serde_json::to_vec_pretty(&layers).unwrap(),
            )
            .unwrap();
            qa.stage = 250;
            world.write_message(AppExit::Success);
        }
        _ => {}
    }
}

fn debug_top_only() -> bool {
    std::env::var("OMOBA_OFFLINE_DEBUG_TOP_QA_ONLY").as_deref() == Ok("1")
}

fn drive_debug_tools(world: &mut World, qa: &mut Qa, age: f32) {
    match qa.proof_step {
        0 if age > 1.0 => {
            world.resource_mut::<PauseMenuState>().open = true;
            if ui_ready(world, "PauseMenuPracticeButton") && press(world, "PauseMenuPracticeButton")
            {
                qa.proof_step = 1;
                qa.since = Instant::now();
            }
        }
        1 if age > 0.5 && ui_ready(world, "PauseMenuPracticeSection") => {
            if debug_top_only() {
                capture(world, qa, "01-debug-tools-top.png");
                qa.proof_step = 4;
                return;
            }
            for (name, mut scroll) in world
                .query::<(&Name, &mut ScrollPosition)>()
                .iter_mut(world)
            {
                if name.as_str() == "PauseMenuPracticeSection" {
                    scroll.y = 100_000.0;
                }
            }
            qa.proof_step = 2;
            qa.since = Instant::now();
        }
        2 if age > 0.5 => {
            let mut bottom_visible = false;
            let mut offset = 0.0;
            for (name, node, pose, clip, visible, scroll) in world
                .query::<(
                    crate::qa::QaName,
                    &ComputedNode,
                    &UiGlobalTransform,
                    Option<&bevy::ui::CalculatedClip>,
                    Option<&InheritedVisibility>,
                    Option<&ScrollPosition>,
                )>()
                .iter(world)
            {
                if name.as_str() == "PauseMenuPracticeSection" {
                    offset = scroll.map_or(0.0, |scroll| scroll.y);
                }
                if name.as_str() == "PauseMenuPracticeBackButton"
                    && visible.is_some_and(|visible| visible.get())
                {
                    let full = crate::ui::gesture::logical_ui_rect(node, pose, None, 1.0);
                    let shown = crate::ui::gesture::logical_ui_rect(node, pose, clip, 1.0);
                    bottom_visible = shown.height() >= 40.0
                        && shown.min.distance(full.min) < 1.0
                        && shown.max.distance(full.max) < 1.0;
                }
            }
            if bottom_visible && offset > 0.0 {
                qa.debug_layout = serde_json::json!({"scroll_offset":offset,"last_action_fully_visible":true,"scroll_method":"fixture offset; raw touch separately regression tested"});
                capture(world, qa, "01-debug-tools-bottom.png");
                qa.proof_step = 3;
            }
        }
        3 if qa.completed_captures.contains("01-debug-tools-bottom.png") => {
            std::fs::write(qa.directory.join("debug-result.json"), serde_json::to_vec_pretty(&serde_json::json!({
                "pass":true,"viewport":[852,393],"language":"en","physical_device_verified":false,
                "geometry":qa.debug_layout,"file":"01-debug-tools-bottom.png"
            })).unwrap()).unwrap();
            qa.stage = 250;
            world.write_message(AppExit::Success);
        }
        4 if qa.completed_captures.contains("01-debug-tools-top.png") => {
            qa.stage = 250;
            world.write_message(AppExit::Success);
        }
        _ => {}
    }
}

fn shop_only() -> bool {
    std::env::var("OMOBA_OFFLINE_SHOP_QA_ONLY").as_deref() == Ok("1")
}

struct ShopLayout {
    rect: Rect,
    offset: f32,
    max_offset: f32,
    ready: bool,
    nodes: serde_json::Value,
}

fn shop_layout(world: &mut World) -> Option<ShopLayout> {
    let mut viewport = None;
    let mut close = false;
    let mut card = false;
    let mut nodes = Vec::new();
    for (key, node, pose, clip, visible, scroll, text) in world
        .query::<(
            crate::qa::QaName,
            &ComputedNode,
            &UiGlobalTransform,
            Option<&bevy::ui::CalculatedClip>,
            Option<&InheritedVisibility>,
            Option<&ScrollPosition>,
            Option<&Text>,
        )>()
        .iter(world)
    {
        let name = key.as_str();
        if !name.starts_with("Shop")
            || node.size().min_element() <= 0.0
            || visible.is_some_and(|v| !v.get())
        {
            continue;
        }
        let dpi = 1.0 / node.inverse_scale_factor();
        let rect = crate::ui::gesture::logical_ui_rect(node, pose, clip, dpi);
        if name == "ShopCards" {
            viewport = Some((
                rect,
                scroll.map_or(0.0, |s| s.0.y),
                crate::ui::scroll::max_offset(node),
            ));
        }
        if name == "ShopCloseButton" {
            close = rect.width() >= 44.0 && rect.height() >= 43.5;
        }
        if name.starts_with("ShopBuy-") && rect.width() >= 44.0 && rect.height() >= 44.0 {
            card = true;
        }
        nodes.push(serde_json::json!({"name":name,"visible_rect":[rect.min.x,rect.min.y,rect.max.x,rect.max.y],"text":text.map(|t|t.0.as_str())}));
    }
    let (rect, offset, max_offset) = viewport?;
    Some(ShopLayout {
        rect,
        offset,
        max_offset,
        ready: close && card && rect.height() >= 80.0,
        nodes: nodes.into(),
    })
}

fn shop_touch(world: &mut World, phase: TouchPhase, position: Vec2) {
    if let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    {
        world.write_message(TouchInput {
            window,
            id: 918,
            phase,
            position,
            force: None,
        });
    }
}

/// One real local purchase followed by two catalog frames; all scrolling goes
/// through the normal raw-touch recognizer. No menu/social/combat capture sweep.
fn drive_shop(world: &mut World, qa: &mut Qa, age: f32) {
    match qa.proof_step {
        0 if age > 0.5 && ui_ready(world, "QuickBuy-0") && press(world, "QuickBuy-0") => {
            qa.quick_buy_requested = true;
            qa.proof_step = 1;
            qa.since = Instant::now();
        }
        1 => {
            qa.quick_buy_confirmed = world
                .query_filtered::<&crate::net::PlayerEquipment, With<Player>>()
                .single(world)
                .is_ok_and(|equipment| {
                    !equipment.inventory.is_empty()
                        && equipment
                            .last_purchase
                            .as_ref()
                            .is_some_and(|receipt| receipt.error.is_none())
                });
            if qa.quick_buy_confirmed && press(world, "GoldShopButton") {
                qa.proof_step = 2;
                qa.since = Instant::now();
            }
        }
        2 if age > 0.4 => {
            if let Some(layout) =
                shop_layout(world).filter(|layout| layout.ready && layout.max_offset > 20.0)
            {
                let equipment = world
                    .query_filtered::<&crate::net::PlayerEquipment, With<Player>>()
                    .single(world)
                    .unwrap();
                let quotes: Vec<_> = shared::shop::items().iter().filter_map(|item| {
                    let quote = shared::shop::upgrade_quote(item.id,&equipment.inventory);
                    (!quote.consumed.is_empty()).then(||serde_json::json!({"item":item.id,"full_price":item.cost,"remaining_price":quote.cost,"components":quote.consumed}))
                }).collect();
                if quotes.is_empty() {
                    return;
                }
                qa.shop_frames.push(serde_json::json!({"file":"01-shop-owned-component.png","scroll_offset":layout.offset,"scroll_max":layout.max_offset,"inventory":equipment.inventory,"purchase_receipt":equipment.last_purchase,"component_credit_quotes":quotes,"nodes":layout.nodes}));
                capture(world, qa, "01-shop-owned-component.png");
                qa.proof_step = 3;
                qa.since = Instant::now();
            }
        }
        3 if qa
            .completed_captures
            .contains("01-shop-owned-component.png")
            && age > 0.2 =>
        {
            if let Some(layout) = shop_layout(world).filter(|layout| layout.ready) {
                if layout.offset >= layout.max_offset - 2.0 && qa.shop_scrolls > 0 {
                    qa.shop_frames.push(serde_json::json!({"file":"02-shop-scrolled-upgrades.png","scroll_offset":layout.offset,"scroll_max":layout.max_offset,"raw_touch_drags":qa.shop_scrolls,"nodes":layout.nodes}));
                    capture(world, qa, "02-shop-scrolled-upgrades.png");
                    qa.proof_step = 7;
                    qa.since = Instant::now();
                } else if qa.shop_scrolls < 12 {
                    let start = Vec2::new(layout.rect.center().x, layout.rect.max.y - 12.0);
                    let end = Vec2::new(start.x, layout.rect.min.y + 12.0);
                    qa.shop_drag = Some((start, end));
                    shop_touch(world, TouchPhase::Started, start);
                    qa.proof_step = 4;
                    qa.since = Instant::now();
                }
            }
        }
        4 if age > 0.12 => {
            if let Some((_, end)) = qa.shop_drag {
                shop_touch(world, TouchPhase::Moved, end);
                qa.proof_step = 5;
                qa.since = Instant::now();
            }
        }
        5 if age > 0.12 => {
            if let Some((_, end)) = qa.shop_drag {
                shop_touch(world, TouchPhase::Ended, end);
                qa.shop_scrolls += 1;
                qa.proof_step = 3;
                qa.since = Instant::now();
            }
        }
        7 if qa
            .completed_captures
            .contains("02-shop-scrolled-upgrades.png") =>
        {
            let pass = qa.quick_buy_confirmed && qa.shop_scrolls > 0 && qa.shop_frames.len() == 2;
            let viewport = world
                .query_filtered::<&Window, With<PrimaryWindow>>()
                .single(world)
                .map(|window| [window.width(), window.height()])
                .unwrap_or([0.0, 0.0]);
            std::fs::write(qa.directory.join("shop-result.json"),serde_json::to_vec_pretty(&serde_json::json!({
                "pass":pass,"offline_purchase_confirmed":qa.quick_buy_confirmed,"raw_touch_scrolls":qa.shop_scrolls,
                "frames":qa.shop_frames,"viewport":viewport,"language":"en","physical_device_verified":false,
                "synthetic_window_focus":synthetic_focus_enabled(),"method":"Native renderer, production purchase and raw-touch scrolling; local authority."
            })).unwrap()).unwrap();
            qa.stage = 250;
            world.write_message(if pass {
                AppExit::Success
            } else {
                AppExit::error()
            });
        }
        _ => {}
    }
}

fn rematch_only() -> bool {
    std::env::var("OMOBA_OFFLINE_REMATCH_QA_ONLY").as_deref() == Ok("1")
}

// Opt-in capture only: keep the production world/HUD, position the camera at
// two real arena corners to verify the matte's coverage and cliff transition.
fn surroundings_camera(
    qa: Option<Res<Qa>>,
    layout: Res<crate::maps::MapLayout>,
    mut cameras: Query<&mut Transform, With<crate::camera::MainCamera>>,
) {
    let Some(qa) = qa.filter(|q| rematch_only() && q.proof_step >= 5) else {
        return;
    };
    let away = qa.proof_step >= 7;
    let corner = if away { layout.max } else { layout.min };
    let target = Vec3::new(corner.x, 0.0, corner.y);
    let zoom = if away {
        crate::camera::CAMERA_MAX_ZOOM
    } else {
        1.4
    };
    for mut camera in &mut cameras {
        *camera = Transform::from_translation(target + crate::camera::locked_camera_offset(zoom))
            .looking_at(target, Vec3::Y);
    }
}

fn drive_rematch(world: &mut World, qa: &mut Qa, age: f32, screen: AppScreen) {
    match qa.proof_step {
        0 if screen == AppScreen::InMatch && age > 1.0 => {
            qa.rematch_round = crate::net::qa_practice_positions(world).0;
            crate::net::qa_finish_match(world);
            qa.proof_step = 1;
            qa.since = Instant::now();
        }
        1 if screen == AppScreen::PostMatch && age > 1.0 => {
            capture(world, qa, "rematch-result.png");
            if press(world, "PostMatchPlayAgain") {
                qa.proof_step = 2;
                qa.since = Instant::now();
            }
        }
        2 if screen == AppScreen::InMatch && age > 1.0 => {
            let (round, position, bots) = crate::net::qa_practice_positions(world);
            if round <= qa.rematch_round {
                return;
            }
            qa.origin = Vec3::new(position.x, 0.0, position.y);
            qa.rematch_bots = bots;
            if let Ok(entity) = world.query_filtered::<Entity, With<Player>>().single(world) {
                world.entity_mut(entity).insert(MovementTarget {
                    target: qa.origin + Vec3::new(4.0, 0.0, 3.0),
                });
            }
            qa.proof_step = 3;
            qa.since = Instant::now();
        }
        3 if age > 2.0 => {
            let (round, position, bots) = crate::net::qa_practice_positions(world);
            let moved = position.distance(qa.origin.xz());
            let bot_moved = bots
                .iter()
                .zip(&qa.rematch_bots)
                .map(|(a, b)| a.distance(*b))
                .fold(0.0f32, f32::max);
            let allowed = world
                .resource::<crate::input_context::GameplayInputContext>()
                .gameplay_allowed();
            qa.debug_layout = serde_json::json!({"pass":moved > 1.0 && bot_moved > 1.0 && allowed, "old_round":qa.rematch_round,"new_round":round,"local_distance":moved,"max_bot_distance":bot_moved,"context":format!("{:?}",world.resource::<crate::input_context::GameplayInputContext>())});
            capture(world, qa, "rematch-moving.png");
            qa.proof_step = 4;
        }
        4 if qa.completed_captures.contains("rematch-moving.png") => {
            qa.shop_frames.push(qa.debug_layout.clone());
            if qa.shop_frames.len() < 2 && qa.debug_layout["pass"] == true {
                qa.proof_step = 0;
            } else {
                qa.proof_step = 5;
            }
            qa.since = Instant::now();
        }
        5 if age > 1.0 => {
            capture(world, qa, "rematch-surroundings-home.png");
            qa.proof_step = 6;
        }
        6 if qa
            .completed_captures
            .contains("rematch-surroundings-home.png") =>
        {
            qa.proof_step = 7;
            qa.since = Instant::now();
        }
        7 if age > 1.0 => {
            capture(world, qa, "rematch-surroundings-away-max-zoom.png");
            qa.proof_step = 8;
        }
        8 if qa
            .completed_captures
            .contains("rematch-surroundings-away-max-zoom.png") =>
        {
            let passed =
                qa.shop_frames.len() == 2 && qa.shop_frames.iter().all(|r| r["pass"] == true);
            std::fs::write(
                qa.directory.join("result.json"),
                serde_json::to_vec_pretty(
                    &serde_json::json!({"pass":passed, "rounds":qa.shop_frames}),
                )
                .unwrap(),
            )
            .unwrap();
            world.write_message(if passed {
                AppExit::Success
            } else {
                AppExit::error()
            });
        }
        _ => {}
    }
}

fn drive(world: &mut World) {
    let Some(mut qa) = world.remove_resource::<Qa>() else {
        return;
    };
    let picker_only = std::env::var("OMOBA_OFFLINE_PICKER_QA_ONLY").as_deref() == Ok("1");
    if qa.started.elapsed() > Duration::from_secs(if picker_only { 65 } else { 180 }) {
        std::fs::write(
            qa.directory.join("result.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "pass":false, "timeout_stage":qa.stage, "proof_step":qa.proof_step,
                "synthetic_window_focus":synthetic_focus_enabled(),
                "mobile_focused":world.resource::<crate::mobile_controls::MobileControls>().focused,
                "context":format!("{:?}",world.resource::<crate::input_context::GameplayInputContext>()),
                "social":world.resource::<crate::social::SocialClient>().qa_diagnostics(),
                "quick_buy_confirmed":qa.quick_buy_confirmed,"chat_confirmed":qa.chat_confirmed,
                "chat_readable":qa.chat_readable,"chat_layout":qa.chat_layout,
                "reaction_confirmed":qa.reaction_confirmed,"moved":qa.moved,
                "target_id":qa.target_id,"portrait_selected":qa.portrait_selected,
                "hit":qa.hit,"recall_confirmed":qa.recall_confirmed,
                "recall_visual_submitted":qa.recall_visual_submitted,
                "recall_readback_active":qa.recall_readback_active,"recall_diagnostic":qa.recall_diagnostic,
                "completed_captures":qa.completed_captures,
                "shop_frames":qa.shop_frames,"shop_scrolls":qa.shop_scrolls,
            })).unwrap(),
        )
        .unwrap();
        world.write_message(AppExit::error());
        return;
    }
    if qa.stage == 0 {
        if let Ok(mut window) = world
            .query_filtered::<&mut Window, With<PrimaryWindow>>()
            .single_mut(world)
        {
            let width = std::env::var("OMOBA_QA_WIDTH")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(if shop_only() || debug_only() {
                    852
                } else {
                    1180
                });
            let height = std::env::var("OMOBA_QA_HEIGHT")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(if shop_only() || debug_only() {
                    393
                } else {
                    820
                });
            window.resolution.set_scale_factor_override(Some(1.0));
            window.resolution.set(width as f32, height as f32);
        }
    }
    let screen = *world.resource::<State<AppScreen>>().get();
    if picker_only {
        drive_practice_picker(world, &mut qa, screen);
        world.insert_resource(qa);
        return;
    }
    // First-run accounts show the normal controls guide after admission.
    // Dismiss it through its production button before attempting gameplay.
    if qa.stage == 5
        && world
            .resource::<crate::help_overlay::HelpOverlayVisible>()
            .0
    {
        press(world, "HelpDismissButton");
        qa.since = Instant::now();
        world.insert_resource(qa);
        return;
    }
    // Start the gameplay proof clock after loading, so a slow asset load cannot
    // collapse chat-open, capture, close and purchase into a single frame.
    if qa.stage == 5 && screen != AppScreen::InMatch && !rematch_only() {
        qa.since = Instant::now();
    }
    let age = qa.since.elapsed().as_secs_f32();
    if matches!(qa.stage, 5..=8 | 19)
        && screen == AppScreen::InMatch
        && !gameplay_ready(world, true)
    {
        qa.since = Instant::now();
        world.insert_resource(qa);
        return;
    }
    if rematch_only() && qa.stage == 5 {
        drive_rematch(world, &mut qa, age, screen);
        world.insert_resource(qa);
        return;
    }
    if menu_only() && qa.stage == 5 && screen == AppScreen::InMatch {
        drive_menu(world, &mut qa, age);
        world.insert_resource(qa);
        return;
    }
    if overlay_only() && qa.stage == 5 && screen == AppScreen::InMatch {
        drive_overlay(world, &mut qa, age);
        world.insert_resource(qa);
        return;
    }
    if debug_only() && qa.stage == 5 && screen == AppScreen::InMatch {
        drive_debug_tools(world, &mut qa, age);
        world.insert_resource(qa);
        return;
    }
    if shop_only() && qa.stage == 5 && screen == AppScreen::InMatch {
        drive_shop(world, &mut qa, age);
        world.insert_resource(qa);
        return;
    }
    if qa.stage == 5 && screen == AppScreen::InMatch {
        let actions_ready = world
            .resource::<crate::input_context::GameplayInputContext>()
            .gameplay_allowed();
        match qa.proof_step {
            0 if age > 1.0 && actions_ready && ui_ready(world, "QuickBuy-0") => {
                qa.quick_buy_requested = press(world, "QuickBuy-0");
                if qa.quick_buy_requested {
                    qa.proof_step = 1;
                    qa.since = Instant::now();
                }
            }
            1 => {
                qa.quick_buy_confirmed = world
                    .query_filtered::<&crate::net::PlayerEquipment, With<Player>>()
                    .iter(world)
                    .any(|equipment| {
                        !equipment.inventory.is_empty()
                            && equipment
                                .last_purchase
                                .as_ref()
                                .is_some_and(|receipt| receipt.error.is_none())
                    });
                if qa.quick_buy_confirmed && actions_ready && ui_ready(world, "SocialOpenChat") {
                    world
                        .run_system_once(
                            |mut social: ResMut<crate::social::SocialClient>,
                             mut out: MessageWriter<NetworkCommand>| {
                                social.qa_send_chat(&mut out);
                                // Successful send releases gameplay; reopen the transcript for this capture.
                                assert!(!social.chat_open);
                                social.qa_open_transcript();
                            },
                        )
                        .expect("offline QA chat system");
                    qa.chat_sent = true;
                    qa.proof_step = 2;
                    qa.since = Instant::now();
                }
            }
            2 if age > 0.25 && ui_ready(world, "SocialChatPanel") => {
                let social = world.resource::<crate::social::SocialClient>();
                let diagnostics = social.qa_diagnostics();
                qa.chat_confirmed = !social.events.is_empty()
                    && diagnostics["pending"].is_null()
                    && diagnostics["status"] == "";
                if qa.chat_confirmed
                    && let Some(layout) = readable_chat_layout(world)
                {
                    qa.chat_readable = true;
                    qa.chat_layout = layout;
                    capture(world, &qa, "03-local-chat.png");
                    qa.chat_captured = true;
                    qa.proof_step = 3;
                    qa.since = Instant::now();
                }
            }
            3 if qa.completed_captures.contains("03-local-chat.png") => {
                if std::env::var("OMOBA_OFFLINE_CHAT_QA_ONLY").as_deref() == Ok("1") {
                    std::fs::write(
                        qa.directory.join("chat-result.json"),
                        serde_json::to_vec_pretty(&serde_json::json!({
                            "pass":qa.chat_confirmed && qa.chat_readable,
                            "chat_readable":qa.chat_readable,"chat_layout":qa.chat_layout,
                            "local_chat_without_pending_ack":qa.chat_confirmed,
                            "synthetic_window_focus":synthetic_focus_enabled(),
                            "screenshot":"03-local-chat.png",
                            "physical_device_verified":false,
                        }))
                        .unwrap(),
                    )
                    .unwrap();
                    world.write_message(AppExit::Success);
                    return;
                }
                world
                    .resource_mut::<crate::social::SocialClient>()
                    .qa_close();
                qa.proof_step = 4;
                qa.since = Instant::now();
            }
            4 if age > 0.25 && actions_ready && ui_ready(world, "MobileAbility-0") => {
                world
                    .run_system_once(
                        |mut social: ResMut<crate::social::SocialClient>,
                         mut out: MessageWriter<NetworkCommand>| {
                            social.qa_send_reaction(&mut out);
                        },
                    )
                    .expect("offline QA reaction system");
                qa.reaction_sent = true;
                qa.proof_step = 5;
                qa.since = Instant::now();
            }
            5 if age > 0.1 && ui_ready(world, "SocialReactionBubble") => {
                qa.reaction_confirmed = world
                    .resource::<crate::social::SocialClient>()
                    .reactions
                    .len()
                    == 1;
                if qa.reaction_confirmed {
                    capture(world, &qa, "03-practice.png");
                    qa.proof_step = 6;
                    qa.since = Instant::now();
                }
            }
            _ => {}
        }
    }
    let mut advance = false;
    match qa.stage {
        0 if age > 4.0 && screen == AppScreen::Home => {
            if !shop_only() {
                capture(world, &qa, "01-home.png");
            }
            advance = true;
        }
        1 if age > 0.5 => {
            advance = super::play_mode(world, "HomeOfflinePractice");
        }
        2 if age > 4.0 && screen == AppScreen::HeroSelect => {
            press(world, "ClassButton-dawnweaver");
            advance = true;
        }
        3 if age > 2.0 => {
            if !shop_only() {
                capture(world, &qa, "02-hero-picker.png");
            }
            advance = true;
        }
        4 if age > 0.5 => {
            advance = press(world, "FindMatchButton");
        }
        5 if qa.proof_step == 6
            && qa.completed_captures.contains("03-practice.png")
            && world
                .resource::<crate::input_context::GameplayInputContext>()
                .gameplay_allowed() =>
        {
            if let Ok((entity, t)) = world
                .query_filtered::<(Entity, &Transform), With<Player>>()
                .single(world)
            {
                qa.origin = t.translation;
                let destination = t.translation + Vec3::new(4.0, 0.0, 3.0);
                world.entity_mut(entity).insert(MovementTarget {
                    target: destination,
                });
                world.write_message(NetworkCommand::Debug(
                    shared::debug::DebugCommand::Practice(
                        shared::practice::PracticeCommand::ClearBots,
                    ),
                ));
                world.write_message(NetworkCommand::Debug(
                    shared::debug::DebugCommand::Practice(
                        shared::practice::PracticeCommand::SpawnDummy,
                    ),
                ));
                advance = true;
            }
        }
        6 if age > 3.0 => {
            if let Ok(t) = world
                .query_filtered::<&Transform, With<Player>>()
                .single(world)
            {
                qa.moved = t.translation.distance(qa.origin);
            }
            let dummy = world
                .query::<(
                    Entity,
                    &NetworkPlayerId,
                    &Transform,
                    &crate::combat::CombatStats,
                )>()
                .iter(world)
                .find(|(_, id, _, stats)| id.0 != 1 && stats.max_hp >= shared::debug::DUMMY_MAX_HP)
                .map(|(_, id, t, _)| (id.0, t.translation));
            if let Some((id, position)) = dummy
                && qa.moved > 1.0
                && ui_ready(world, &format!("EnemyPortrait-{id}"))
            {
                qa.target_id = id;
                press(world, &format!("EnemyPortrait-{id}"));
                world.write_message(NetworkCommand::CastSkill {
                    slot: 0,
                    aim: Vec2::new(position.x, position.z),
                });
                advance = true;
            }
        }
        7 if age > 0.25 => {
            qa.hit = world
                .query::<(&NetworkPlayerId, &crate::combat::CombatStats)>()
                .iter(world)
                .any(|(id, c)| id.0 == qa.target_id && c.hp < c.max_hp);
            qa.kit_feedback |= world
                .query::<(
                    &NetworkPlayerId,
                    &crate::net::PlayerLoadout,
                    &crate::net::PlayerSkillCooldowns,
                )>()
                .iter(world)
                .any(|(id, kit, cooldowns)| {
                    id.0 == 1 && kit.0.is_some() && cooldowns.remaining_secs[0] > 0.0
                });
            qa.portrait_selected = world
                .resource::<crate::combat::TargetState>()
                .selected_target
                == Some(TargetId {
                    kind: TargetKind::Player,
                    id: qa.target_id,
                });
            if !qa.hit
                || !qa.portrait_selected
                || !qa.kit_feedback
                || !world
                    .resource::<crate::input_context::GameplayInputContext>()
                    .gameplay_allowed()
                || !ui_ready(world, "MobileRecall")
            {
                world.insert_resource(qa);
                return;
            }
            // A real touch stream goes through the mobile recall handler and the
            // local command authority; the ring follows its replicated timer.
            let position = world
                .resource::<crate::mobile_controls::MobileControls>()
                .layout()
                .recall_center;
            if let Ok(window) = world
                .query_filtered::<Entity, With<PrimaryWindow>>()
                .single(world)
            {
                for phase in [TouchPhase::Started, TouchPhase::Ended] {
                    world.write_message(TouchInput {
                        window,
                        phase,
                        position,
                        id: 91234,
                        force: None,
                    });
                }
            }
            world
                .run_system_once(
                    |mut social: ResMut<crate::social::SocialClient>,
                     mut out: MessageWriter<NetworkCommand>| {
                        social.qa_send_reaction(&mut out);
                    },
                )
                .expect("recall-stage reaction");
            advance = true;
        }
        9 if qa.completed_captures.contains("04-target-recall.png")
            && !world.resource::<PauseMenuState>().open =>
        {
            world.resource_mut::<PauseMenuState>().open = true;
        }
        9 if age > 1.0
            && qa.completed_captures.contains("04-target-recall.png")
            && world.resource::<PauseMenuState>().open
            && ui_ready(world, "PauseMenuPracticeButton") =>
        {
            capture(world, &qa, "05-game-menu.png");
            advance = true;
        }
        10 if age > 0.5 => {
            advance = press(world, "PauseMenuPracticeButton");
        }
        11 if age > 1.0 => {
            capture(world, &qa, "06-practice-controls.png");
            advance = true;
        }
        12 if age > 0.5 => {
            advance = press(world, "PauseMenuPracticeGodModeButton");
        }
        13 if age > 0.5 => {
            advance = true;
        }
        14 if age > 0.5 => {
            world.resource_mut::<PauseMenuState>().open = false;
            world.write_message(SessionUiCommand::LeaveMatch);
            advance = true;
        }
        15 if age > 2.0 && screen == AppScreen::Home => {
            qa.restored = world.resource::<ClientSession>().server_addr() == qa.expected_server
                && !world.resource::<ClientSession>().is_offline()
                && world
                    .query_filtered::<Entity, With<Player>>()
                    .iter(world)
                    .count()
                    == 0;
            capture(world, &qa, "08-return-home.png");
            advance = true;
        }
        16 if age > 0.5 => {
            advance = super::play_mode(world, "HomeOfflinePractice");
        }
        17 if age > 2.0 && screen == AppScreen::HeroSelect => {
            press(world, "ClassButton-wildspark");
            advance = true;
        }
        18 if age > 1.0 => {
            advance = press(world, "FindMatchButton");
        }
        19 if age > 2.0
            && screen == AppScreen::InMatch
            && world
                .resource::<crate::input_context::GameplayInputContext>()
                .gameplay_allowed()
            && ui_ready(world, "MobileAbility-0") =>
        {
            qa.reentered = world.resource::<ClientSession>().is_offline()
                && world.resource::<ClientSession>().join_confirmed()
                && world
                    .query_filtered::<&crate::net::NetworkHeroClass, With<Player>>()
                    .iter(world)
                    .any(|class| class.0 == shared::HeroClass::Wildspark);
            capture(world, &qa, "09-reentered-wildspark.png");
            advance = true;
        }
        20 if age > 1.0 && qa.completed_captures.contains("09-reentered-wildspark.png") => {
            world.write_message(SessionUiCommand::LeaveMatch);
            advance = true;
        }
        21 if age > 2.0 && screen == AppScreen::Home => {
            let files = [
                "01-home.png",
                "02-hero-picker.png",
                "03-practice.png",
                "03-local-chat.png",
                "04-target-recall.png",
                "05-game-menu.png",
                "06-practice-controls.png",
                "09-reentered-wildspark.png",
                "08-return-home.png",
            ];
            let passed = qa.moved > 1.0
                && qa.hit
                && qa.restored
                && qa.kit_feedback
                && qa.reentered
                && qa.quick_buy_confirmed
                && qa.chat_confirmed
                && qa.chat_readable
                && qa.reaction_confirmed
                && qa.portrait_selected
                && qa.recall_confirmed
                && qa.recall_visual_submitted
                && qa.recall_readback_active
                && [
                    "03-practice.png",
                    "03-local-chat.png",
                    "04-target-recall.png",
                    "09-reentered-wildspark.png",
                ]
                .iter()
                .all(|name| qa.completed_captures.contains(*name))
                && files.iter().all(|f| qa.directory.join(f).is_file());
            let report = serde_json::json!({"pass":passed,"offline_quick_buy_confirmed":qa.quick_buy_confirmed,"portrait_tap_selected_exact_enemy":qa.portrait_selected,"recall_touch_authoritative_channel":qa.recall_confirmed,"local_chat_without_pending_ack":qa.chat_confirmed,"local_reaction_above_vitals":qa.reaction_confirmed,"standard_kit_cooldown_feedback":qa.kit_feedback,"reentered_wildspark":qa.reentered,"moved_metres":qa.moved,"target_damaged":qa.hit,"returned_home_and_restored_online":qa.restored,"screenshots":files,"expected_online_endpoint":qa.expected_server,"restored_online_endpoint":world.resource::<ClientSession>().server_addr(),"physical_ipad_verified":false,"synthetic_window_focus":synthetic_focus_enabled(),"scale_factor_override":1.0,"method":"Native renderer, production UI and local packet handlers, synthetic actions; one English 852x393 viewport."});
            let mut report = report;
            report["chat_readable"] = qa.chat_readable.into();
            report["chat_layout"] = qa.chat_layout;
            report["recall_visual_submitted"] = qa.recall_visual_submitted.into();
            report["recall_readback_active"] = qa.recall_readback_active.into();
            report["recall_diagnostic"] = qa.recall_diagnostic;
            std::fs::write(
                qa.directory.join("result.json"),
                serde_json::to_vec_pretty(&report).unwrap(),
            )
            .unwrap();
            world.write_message(if passed {
                AppExit::Success
            } else {
                AppExit::error()
            });
            return;
        }
        _ => {}
    }
    if advance {
        info!("Offline QA completed stage {}", qa.stage);
        qa.stage += 1;
        qa.since = Instant::now();
    }
    world.insert_resource(qa);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad::GamepadControls;
    use crate::mobile_controls::MobileControls;
    use crate::ui::{TestId, kit_assets::Icon, widgets::game::AbilityView};
    use shared::{HeroClass, SkillSlot};

    #[test]
    fn aram_hotbar_requires_the_slots_of_the_active_hud() {
        let class = HeroClass::Cinderforge;
        let expected = SkillSlot::ALL.map(|slot| class.ability(slot).id);
        let mut world = World::new();
        let mut mobile = MobileControls::default();
        mobile.enabled = true;
        world.insert_resource(mobile);
        world.init_resource::<GamepadControls>();
        let mut touch_faces = Vec::new();
        for (slot, (key, ability)) in ["SkillSlot-Q", "SkillSlot-W", "SkillSlot-E", "SkillSlot-R"]
            .into_iter()
            .zip(expected)
            .enumerate()
        {
            let view = AbilityView {
                ability: Some(ability),
                icon: Icon::HudAttack,
                key: None,
                cost: None,
                rank: 1,
                cooldown: None,
                locked: false,
                unlock_level: None,
                no_mana: false,
                pips: false,
                ring: false,
            };
            let layout = ComputedNode {
                size: Vec2::splat(44.0),
                ..default()
            };
            world.spawn((
                TestId::new(key),
                view.clone(),
                layout,
                InheritedVisibility::VISIBLE,
            ));
            let root = world.spawn(Name::new(format!("MobileAbility-{slot}"))).id();
            let face = world
                .spawn((view, layout, InheritedVisibility::HIDDEN, ChildOf(root)))
                .id();
            touch_faces.push(face);
        }

        assert_eq!(aram_hotbar(&mut world, class), None);
        world.resource_mut::<GamepadControls>().active = true;
        assert_eq!(aram_hotbar(&mut world, class), Some(expected));
        world.resource_mut::<GamepadControls>().active = false;

        for face in touch_faces {
            world.entity_mut(face).insert(InheritedVisibility::VISIBLE);
        }
        assert_eq!(aram_hotbar(&mut world, class), Some(expected));
    }

    #[test]
    fn aram_identity_requires_authoritative_gear_in_both_renderers() {
        use crate::held_weapons::HeldWeapon;
        use crate::net::{NetworkAvatar, NetworkHeroClass, PlayerCosmeticAction, PlayerHandheld};
        use crate::sprite::PlayerVisualMode;
        use shared::{handheld::HandheldSelection, loadout::WeaponMode};

        let class = HeroClass::Warrior;
        let mut world = World::new();
        world.insert_resource(PlayerVisualMode::Sprite2d);
        let player = world
            .spawn((
                Player,
                NetworkPlayerId(42),
                NetworkHeroClass(class),
                NetworkAvatar(Some(class.default_avatar_slug().into())),
                PlayerHandheld(HandheldSelection::ClassDefault),
                PlayerCosmeticAction::default(),
            ))
            .id();
        assert_eq!(aram_identity(&mut world, class), Some((player, 42, 0)));
        world
            .entity_mut(player)
            .insert(PlayerHandheld(HandheldSelection::Item(
                "forge-hammer".into(),
            )));
        assert_eq!(aram_identity(&mut world, class), None);

        world
            .entity_mut(player)
            .insert(PlayerHandheld(HandheldSelection::ClassDefault));
        world.insert_resource(PlayerVisualMode::Models3d);
        assert_eq!(aram_identity(&mut world, class), None);
        world.spawn(HeldWeapon {
            owner: player,
            root: player,
            hand: player,
            id: "forge-sword".into(),
            model: String::new(),
            mode: WeaponMode::Repeater,
            hint: None,
        });
        assert_eq!(aram_identity(&mut world, class), Some((player, 42, 0)));
    }
}
