//! Focused, explicitly synthetic presentation fixtures; never multiplayer proof.
use crate::{
    combat::CombatStats,
    net::{GameState, GameStateSnapshot, PlayerProgression},
    player::Player,
};
use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{ScreenshotCaptured, save_to_disk},
    window::PrimaryWindow,
};
use std::{path::PathBuf, time::Instant};

pub(crate) struct CombatPolishQaPlugin;
impl Plugin for CombatPolishQaPlugin {
    fn build(&self, app: &mut App) {
        let Some(directory) = std::env::var_os("OMOBA_COMBAT_POLISH_QA_DIR").map(PathBuf::from)
        else {
            return;
        };
        app.insert_resource(Qa {
            directory,
            started: Instant::now(),
            frames: 0,
            stage: 0,
            pending: false,
            iphone: std::env::var("OMOBA_IPHONE_UX_QA").is_ok_and(|v| v == "1") || round2_mode(),
            round2: round2_mode(),
            interaction: std::env::var("OMOBA_HUD_INTERACTION_QA")
                .ok()
                .and_then(|v| match v.as_str() {
                    "forward" => Some(false),
                    "back" => Some(true),
                    _ => None,
                }),
            fps_hidden_once: false,
            first_only: std::env::var("OMOBA_COMBAT_POLISH_QA_ONLY_FIRST").as_deref() == Ok("1"),
            fixture_target: None,
            reports: Vec::new(),
        })
        .insert_resource(bevy::winit::WinitSettings::continuous())
        .add_systems(
            Update,
            fixture_window.before(crate::mobile_controls::MobileControlsSet::Layout),
        )
        .add_systems(
            Update,
            prepare
                .after(crate::net::ClientNetPipeline::ApplySnapshot)
                .before(crate::mobile_controls::MobileControlsSet::Input),
        )
        .add_systems(Update, fixture_aim.after(crate::combat::standard::draw_aim))
        .add_systems(
            PostUpdate,
            (observe_fps_toggle, capture)
                .chain()
                .after(bevy::ui::UiSystems::PostLayout),
        );
    }
}
#[derive(Resource)]
struct Qa {
    directory: PathBuf,
    started: Instant,
    frames: u32,
    stage: usize,
    pending: bool,
    iphone: bool,
    round2: bool,
    /// Opt-in, two-state proof for floating movement and portrait direction.
    interaction: Option<bool>,
    fps_hidden_once: bool,
    first_only: bool,
    fixture_target: Option<Entity>,
    reports: Vec<serde_json::Value>,
}

fn round2_mode() -> bool {
    std::env::var("OMOBA_ROUND2_QA").as_deref() == Ok("1")
}

// Only presentation geometry is injected: production aim logic has its own
// authority/visibility tests. Keep this after its per-frame reset.
fn fixture_aim(qa: Res<Qa>, mut aim: ResMut<crate::combat::standard::SkillAimVector>) {
    if qa.round2 && qa.interaction.is_none() && qa.stage == 0 {
        aim.0 = Some((Vec2::new(-22.0, -10.0), Vec2::new(38.0, -10.0), 1.0));
    }
}

fn observe_fps_toggle(mut qa: ResMut<Qa>, nodes: Query<(&Name, &Node)>) {
    if qa.round2
        && qa.stage == 5
        && (12..20).contains(&qa.frames)
        && nodes
            .iter()
            .any(|(name, node)| name.as_str() == "MeasuredFps" && node.display == Display::None)
    {
        qa.fps_hidden_once = true;
    }
}

// Presentation fixtures already inject actors and touch events. Under macOS
// background automation, explicitly simulate an active window as another
// fixture input. This is not native focus or physical-device evidence.
fn fixture_window(qa: Res<Qa>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    if qa.iphone && std::env::var("OMOBA_QA_SYNTHETIC_FOCUS").as_deref() == Ok("1") {
        for mut window in &mut windows {
            window.focused = true;
        }
    }
}
const FILES: [&str; 3] = [
    "01-vitals-upgrades-kill-feed.png",
    "02-concealed.png",
    "03-rocket.png",
];
const IPHONE_FILES: [&str; 7] = [
    "01-iphone-gameplay-layout.png",
    "02-iphone-empty-attack.png",
    "03-iphone-concealed.png",
    "04-iphone-dash-aim.png",
    "05-iphone-recall-channel.png",
    "06-iphone-fps-settings.png",
    "07-iphone-hud-settings.png",
];
const IPHONE_FIXTURE_ACTORS: [u64; 5] = [90001, 90002, 90003, 90004, 999];

fn fixture_actor_position(index: usize) -> Vec3 {
    // These model-less actors exercise top portraits and the selected-target
    // frame only. Keep their ordinary world-space overhead plates off camera;
    // stacking fake actors beside the hero made the fixture look like a HUD bug.
    Vec3::new(10_000.0 + index as f32 * 100.0, 0.0, -10.0)
}

impl Qa {
    fn interaction_stick(&self) -> Vec2 {
        if self.interaction == Some(true) {
            Vec2::new(180.0, 300.0)
        } else {
            Vec2::new(105.0, 280.0)
        }
    }
    fn target_x(&self) -> f32 {
        if std::env::var("OMOBA_TARGET_CONNECTOR_QA").as_deref() == Ok("offscreen") {
            return 6.0;
        }
        if std::env::var("OMOBA_TARGET_CONNECTOR_QA").as_deref() == Ok("visible") {
            return -14.0;
        }
        if self.interaction == Some(true) {
            -36.0
        } else {
            -8.0
        }
    }
    fn files(&self) -> &'static [&'static str] {
        let files: &'static [&'static str] = if self.iphone { &IPHONE_FILES } else { &FILES };
        if self.first_only { &files[..1] } else { files }
    }
    fn viewport(&self) -> UVec2 {
        let fallback = if self.iphone {
            UVec2::new(852, 393)
        } else {
            UVec2::new(1180, 820)
        };
        let dimension = |name: &str, default| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|v| (320..=3840).contains(v))
                .unwrap_or(default)
        };
        UVec2::new(
            dimension("OMOBA_QA_WIDTH", fallback.x),
            dimension("OMOBA_QA_HEIGHT", fallback.y),
        )
    }
    fn settings(&self) -> bool {
        self.iphone && self.stage >= 5
    }
}

#[allow(clippy::too_many_arguments)]
fn prepare(
    mut qa: ResMut<Qa>,
    mut commands: Commands,
    map: Res<crate::maps::MapLayout>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut windows: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut game: ResMut<GameStateSnapshot>,
    mut hero: Query<
        (
            &mut Transform,
            &mut CombatStats,
            &mut PlayerProgression,
            &crate::team::Team,
        ),
        With<Player>,
    >,
    mut presses: crate::qa::TestIdPresses,
    mut touch: MessageWriter<bevy::input::touch::TouchInput>,
    mobile: Res<crate::mobile_controls::MobileControls>,
    mut exit: MessageWriter<AppExit>,
    mut state: (
        ResMut<crate::combat::TargetState>,
        ResMut<crate::pause_menu::PauseMenuState>,
        ResMut<crate::pause_menu::SelectedSettingsTab>,
    ),
    mut utilities: Query<&mut crate::net::PlayerUtility, With<Player>>,
    screen: Option<Res<State<crate::frontend::AppScreen>>>,
    _main_thread: bevy::ecs::system::NonSendMarker,
) {
    if qa.started.elapsed().as_secs() > 240 {
        let _ = std::fs::write(qa.directory.join("timeout.json"), serde_json::to_vec_pretty(&serde_json::json!({"stage":qa.stage,"frames":qa.frames,"pending":qa.pending,"game_state":format!("{:?}",game.state),"heroes":hero.iter().count(),"focused":mobile.focused})).unwrap());
        exit.write(AppExit::error());
        return;
    }
    let Ok((window_id, mut window)) = windows.single_mut() else {
        return;
    };
    window.resolution.set_scale_factor_override(Some(1.0));
    let viewport = qa.viewport();
    window.resolution.set(viewport.x as f32, viewport.y as f32);
    bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
        if let Some(window) = windows.get_window(window_id)
            && !window.has_focus()
        {
            window.focus_window();
        }
    });
    presses.press("HelpDismissButton");
    let Ok((mut pose, mut stats, mut progression, team)) = hero.single_mut() else {
        return;
    };
    if !matches!(game.state, GameState::Running) {
        return;
    }
    // A running server snapshot can arrive while the frontend still loads
    // the match. Start one-shot touch fixtures only once its UI owns input.
    if qa.iphone
        && screen
            .as_ref()
            .is_some_and(|screen| *screen.get() != crate::frontend::AppScreen::InMatch)
    {
        return;
    }
    qa.frames += 1;
    if qa.iphone && qa.fixture_target.is_none() {
        for (index, id) in IPHONE_FIXTURE_ACTORS.into_iter().enumerate() {
            let actor = commands
                .spawn((
                    Transform::from_translation(if qa.round2 && id == 999 {
                        Vec3::new(
                            qa.target_x(),
                            map.terrain_height_3d(qa.target_x(), -10.0),
                            -10.0,
                        )
                    } else {
                        fixture_actor_position(index)
                    }),
                    CombatStats {
                        hp: 70.0,
                        max_hp: 100.0,
                        mana: 65.0,
                        max_mana: 100.0,
                    },
                    crate::net::NetworkPlayerId(id),
                    crate::net::NetworkHeroClass(shared::HeroClass::Wildspark),
                    crate::net::NetworkAvatar(Some("agnes".into())),
                    if id == 999 {
                        if *team == crate::team::Team::Green {
                            crate::team::Team::Blue
                        } else {
                            crate::team::Team::Green
                        }
                    } else {
                        *team
                    },
                    Name::new(format!("SyntheticIphoneUxActor{id}")),
                ))
                .id();
            if id == 999 {
                if qa.round2 {
                    commands
                        .entity(actor)
                        .insert((crate::net::RemotePlayer, Visibility::Visible));
                    commands.entity(actor).with_child((
                        Mesh3d(meshes.add(Capsule3d::new(0.5, 1.1))),
                        MeshMaterial3d(materials.add(StandardMaterial {
                            base_color: Color::srgb(0.75, 0.13, 0.10),
                            ..default()
                        })),
                        Transform::from_xyz(0.0, 1.05, 0.0),
                        Name::new("Round2SyntheticEnemyBody"),
                    ));
                    if qa.interaction.is_none() {
                        commands.spawn((
                            crate::net::NetworkStructure,
                            crate::net::NetworkStructureId(990099),
                            crate::net::NetworkStructureAttackRange(10.0),
                            crate::net::StructureKind::Tower,
                            if *team == crate::team::Team::Green {
                                crate::team::Team::Blue
                            } else {
                                crate::team::Team::Green
                            },
                            CombatStats {
                                hp: 1000.0,
                                max_hp: 1000.0,
                                mana: 0.0,
                                max_mana: 0.0,
                            },
                            Mesh3d(meshes.add(Cuboid::new(1.4, 3.0, 1.4))),
                            MeshMaterial3d(materials.add(StandardMaterial {
                                base_color: Color::srgb(0.50, 0.11, 0.09),
                                ..default()
                            })),
                            Transform::from_xyz(
                                -12.0,
                                map.terrain_height_3d(-12.0, -2.0) + 1.5,
                                -2.0,
                            ),
                            Visibility::Visible,
                            Name::new("Round2SyntheticTower"),
                        ));
                    }
                }
                qa.fixture_target = Some(actor);
            }
        }
        commands.spawn((
            Text::new(format!(
                "SYNTHETIC UX FIXTURE · {}×{}",
                viewport.x, viewport.y
            )),
            crate::ui::theme::text(9.0),
            TextColor(Color::srgb(1.0, 0.85, 0.35)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(6.0),
                top: Val::Px(1.0),
                ..default()
            },
            GlobalZIndex(200),
            Pickable::IGNORE,
            Name::new("IphoneUxFixtureLabel"),
        ));
    }
    if qa.iphone {
        state.1.open = qa.settings();
        state.1.in_settings = qa.settings();
        if qa.settings() {
            state.2.0 = if qa.stage == 5 {
                crate::pause_menu::SettingsTab::Graphics
            } else {
                crate::pause_menu::SettingsTab::Hud
            };
        }
        state.0.selected_entity = if qa.stage == 0 {
            qa.fixture_target
        } else {
            None
        };
        state.0.selected_target = (qa.stage == 0).then_some(crate::net::TargetId {
            kind: crate::net::TargetKind::Player,
            id: 999,
        });
        if let Ok(mut utility) = utilities.single_mut() {
            utility.state.dash_remaining_secs = 0.0;
            utility.state.recall_remaining_secs = if qa.stage == 4 { 3.5 } else { 0.0 };
        }
        let gesture = |id, phase, position| bevy::input::touch::TouchInput {
            window: window_id,
            phase,
            position,
            force: None,
            id,
        };
        use bevy::input::touch::TouchPhase;
        if qa.frames == 1 {
            touch.write(gesture(
                998,
                TouchPhase::Canceled,
                mobile.layout().attack_center,
            ));
            touch.write(gesture(
                997,
                TouchPhase::Canceled,
                mobile.layout().utility_centers[0],
            ));
        }
        if qa.interaction.is_some() && qa.stage == 0 {
            let down = qa.interaction_stick();
            let end = down + Vec2::new(20.0, -10.0);
            match qa.frames {
                60 => {
                    touch.write(gesture(995, TouchPhase::Started, down));
                }
                61 => {
                    touch.write(gesture(995, TouchPhase::Moved, end));
                }
                62 => {
                    touch.write(gesture(995, TouchPhase::Ended, end));
                }
                _ => {}
            }
        }
        if qa.round2 && qa.stage == 5 && matches!(qa.frames, 10 | 20) {
            presses.press("PauseMenuShowFpsToggle");
        }
        if qa.stage == 1 {
            if qa.frames == 3 {
                touch.write(gesture(
                    998,
                    TouchPhase::Started,
                    mobile.layout().attack_center,
                ));
            }
            if qa.frames == 4 {
                touch.write(gesture(
                    998,
                    TouchPhase::Ended,
                    mobile.layout().attack_center,
                ));
            }
        }
        if qa.stage == 3 {
            if qa.frames == 3 {
                touch.write(gesture(
                    997,
                    TouchPhase::Started,
                    mobile.layout().utility_centers[0],
                ));
            }
            if qa.frames == 4 {
                touch.write(gesture(
                    997,
                    TouchPhase::Moved,
                    mobile.layout().utility_centers[0] + Vec2::new(55.0, -60.0),
                ));
            }
        }
    }
    pose.translation.x = -22.0;
    pose.translation.z = -10.0;
    stats.hp = 65.0;
    stats.max_hp = 100.0;
    stats.mana = 40.0;
    stats.max_mana = 100.0;
    progression.level = 10;
    // The fixture is a level-ten presentation. A live dev host may still
    // report its level-one sandbox unlock mask; do not mix those two states.
    progression.sandbox_unlocked = None;
    progression.skill_points = 4;
    progression.ranks = [1; 4];
    game.vision = Some(shared::vision::TeamVision {
        sources: vec![shared::vision::VisionSource {
            position: [-22.0, -10.0],
            radius: 32.0,
        }],
        local_brush: Some(1),
        local_hidden: if qa.iphone {
            qa.stage == 2
        } else {
            qa.stage == 1
        },
    });
    let player = |id, name: &str, team| shared::live_score::LiveScorePlayer {
        player_id: id,
        nickname: name.into(),
        is_bot: false,
        bot_persona: None,
        avatar: Some("agnes".into()),
        team,
        hero_class: shared::HeroClass::Wildspark,
        kills: 0,
        deaths: 0,
        assists: 0,
        earned_gold: 0,
        level: 10,
        connected: true,
        respawn_remaining_ms: 0,
    };
    let mut players = vec![
        player(game.your_id, "Wildspark", (*team).into()),
        player(
            999,
            if crate::i18n::active().code() == "ru" {
                "Соль"
            } else {
                "Target dummy"
            },
            if *team == crate::team::Team::Green {
                shared::map::Team::Blue
            } else {
                shared::map::Team::Green
            },
        ),
    ];
    if qa.iphone {
        // Public death metadata deliberately has no matching world entity.
        let mut defeated = player(
            99001,
            "Defeated opponent",
            if *team == crate::team::Team::Green {
                shared::map::Team::Blue
            } else {
                shared::map::Team::Green
            },
        );
        defeated.deaths = 1;
        defeated.respawn_remaining_ms = 12_000;
        players.push(defeated);
        for (id, name) in [
            (90001, "Fixture ally 1"),
            (90002, "Fixture ally 2"),
            (90003, "Fixture ally 3"),
            (90004, "Fixture ally 4"),
        ] {
            players.push(player(id, name, (*team).into()));
        }
    }
    game.scoreboard = Some(shared::live_score::LiveScoreboard {
        elapsed_secs: 720,
        players,
        kills: if qa.frames >= 150 || (qa.iphone && qa.stage > 0) {
            vec![shared::live_score::KillNotice {
                event_id: (qa.frames / 90) as u64
                    + if qa.iphone { qa.stage as u64 * 100 } else { 0 },
                killer_id: game.your_id,
                victim_id: 999,
            }]
        } else {
            vec![]
        },
    });
    if !qa.iphone && qa.stage == 0 && qa.frames == 150 {
        touch.write(bevy::input::touch::TouchInput {
            window: window_id,
            phase: bevy::input::touch::TouchPhase::Started,
            position: mobile.layout().attack_center,
            force: None,
            id: 998,
        });
    }
    if !qa.iphone && qa.stage == 1 && qa.frames == 1 {
        touch.write(bevy::input::touch::TouchInput {
            window: window_id,
            phase: bevy::input::touch::TouchPhase::Canceled,
            position: mobile.layout().attack_center,
            force: None,
            id: 998,
        });
    }
    game.skill_effects = if !qa.iphone && qa.stage == 2 {
        vec![shared::loadout::SkillEffectState {
            id: 9999,
            owner_id: game.your_id,
            owner_team: shared::map::Team::Green,
            skill: shared::loadout::SkillId::WildRocket,
            kind: shared::loadout::EffectVisualKind::Rocket,
            position: [-16.0, -10.0],
            end: [-15.0, -10.0],
            radius: 2.5,
            remaining_secs: 2.0,
            armed: true,
            consumed_segments: 0,
        }]
    } else {
        vec![]
    };
}
fn capture(
    mut commands: Commands,
    surface: Option<Res<super::offscreen::Surface>>,
    pacing: Res<crate::render_settings::FramePacingDiagnostics>,
    geometry: Query<(&Name, Option<&Mesh3d>, Option<&ViewVisibility>)>,
    mut qa: ResMut<Qa>,
    roots: Query<(
        &WorldAssetRoot,
        Option<&bevy::world_serialization::WorldInstance>,
    )>,
    assets: Res<AssetServer>,
    context: Res<crate::input_context::GameplayInputContext>,
    mobile: Res<crate::mobile_controls::MobileControls>,
    nodes: Query<(
        Option<&Name>,
        Option<&crate::ui::TestId>,
        &Node,
        &ComputedNode,
        &UiGlobalTransform,
        Option<&InheritedVisibility>,
        Option<&Text>,
        Option<&bevy::ui::CalculatedClip>,
    )>,
) {
    if (!qa.settings() && !context.gameplay_allowed()) || !mobile.focused {
        if qa.frames.is_multiple_of(120) {
            info!(
                "COMBAT_POLISH_QA waiting for gameplay: context={context:?}, focused={}",
                mobile.focused
            );
        }
        return;
    }
    if qa.stage >= qa.files().len()
        || qa.pending
        || qa.frames < if qa.stage == 0 { 180 } else { 45 }
    {
        return;
    }
    if roots.iter().any(|(scene, instance)| {
        instance.is_none()
            || !matches!(
                assets.recursive_dependency_load_state(scene.0.id()),
                bevy::asset::RecursiveDependencyLoadState::Loaded
            )
    }) {
        if qa.frames.is_multiple_of(120) {
            let scenes: Vec<_> = roots.iter().map(|(scene, instance)| serde_json::json!({"asset":format!("{:?}",assets.get_path(scene.0.id())),"instance":instance.is_some(),"state":format!("{:?}",assets.recursive_dependency_load_state(scene.0.id()))})).collect();
            let _ = std::fs::write(
                qa.directory.join("scene-readiness.json"),
                serde_json::to_vec_pretty(
                    &serde_json::json!({"stage":qa.stage,"frames":qa.frames,"scenes":scenes}),
                )
                .unwrap(),
            );
        }
        return;
    }
    if qa.iphone {
        let measured: Vec<_> = nodes.iter().filter_map(|(name, id, node, computed, pose, inherited, text, clip)| {
            let name = crate::ui::test_id::node_key(name, id)?;
            let watched = (qa.round2 && matches!(name,"MinimapAimIntersection" | "MinimapAimLine" | "MatchClockText" | "MatchKdaText" | "PauseMenuShowFpsToggle")) || name.starts_with("Mobile") || name.starts_with("EnemyPortrait-") || name.starts_with("EnemyDeathPortrait-") || name.starts_with("EnemyPortraitDirection") || name.starts_with("EnemyTargetConnector") || name == "Enemy respawn countdown" || name.starts_with("AllyCamera-") || name.starts_with("PauseMenuHud")
                || matches!(name, "AlliedVitals" | "TargetHealthRoot" | "KillFeed" | "QuickBuyHud" | "GoldShopButton" | "HeroOverheadPlate" | "HiddenOverheadIcon" | "MeasuredFps" | "MatchMenuButton" | "SocialOpenChat" | "SocialOpenWheel" | "PauseMenuRenderFpsControls" | "IphoneUxFixtureLabel" | "TargetAimLabel" | "LockedTargetLabel" | "ActionFeedback" | "BrushStatus" | "CareerEntryActions" | "CareerProfileButton" | "CareerHistoryButton" | "CareerFriendsButton" | "CareerQueueLeaveButton");
            watched.then(|| {
                let rect = Rect::from_center_size(pose.translation, computed.size() * pose.to_scale_angle_translation().0.abs());
                let viewport = Rect::from_corners(Vec2::ZERO, qa.viewport().as_vec2());
                let shown = crate::ui::clipped_ui_rect(rect, clip).intersect(viewport);
                serde_json::json!({"name":name, "visible":node.display != Display::None && shown.width() > 1.0 && shown.height() > 1.0 && computed.size().min_element() > 0.0 && inherited.is_none_or(|v| v.get()),
                    "rect":[rect.min.x,rect.min.y,rect.max.x,rect.max.y], "rotation_radians":pose.to_scale_angle_translation().1, "text":text.map(|t|t.0.as_str())})
            })
        }).collect();
        let visible = |name: &str| {
            measured
                .iter()
                .any(|n| n["name"] == name && n["visible"] == true)
        };
        let hidden = |name: &str| !visible(name);
        let mut errors = Vec::new();
        let visible_world_overhead_plates = measured
            .iter()
            .filter(|node| node["name"] == "HeroOverheadPlate" && node["visible"] == true)
            .count();
        let maximum_plates = if qa.round2 { 2 } else { 1 };
        if visible_world_overhead_plates > maximum_plates {
            errors.push(format!(
                "{visible_world_overhead_plates} world overhead plates visible; fixture allows {maximum_plates}"
            ));
        }
        if !visible("IphoneUxFixtureLabel") {
            errors.push("fixture label not visible".to_owned());
        }
        let tower_fill_visible = geometry.iter().any(|(name, mesh, visible)| {
            name.as_str() == "HostileTowerRangeFill"
                && mesh.is_some()
                && visible.is_some_and(|v| v.get())
        });
        if qa.round2 && qa.interaction.is_none() && qa.stage == 0 {
            for name in ["MinimapAimIntersection", "MatchClockText", "MatchKdaText"] {
                if !visible(name) {
                    errors.push(format!("round2 {name} not visible"));
                }
            }
            if !tower_fill_visible {
                errors.push("hostile tower fill has no visible mesh".into());
            }
        }
        if qa.round2 && qa.stage == 5 {
            if !qa.fps_hidden_once {
                errors.push("FPS toggle did not hide the actual readout".into());
            }
            if !visible("PauseMenuShowFpsToggle") {
                errors.push("FPS visibility toggle not visible".into());
            }
        }
        if !visible("MeasuredFps") {
            errors.push("measured FPS readout not visible".to_owned());
        }
        if !qa.settings() {
            let layout = mobile.layout();
            for slot in 0..4 {
                let name = format!("MobileAbility-{slot}");
                let expected = layout.ability_centers[slot];
                let node = measured.iter().find(|n| n["name"] == name);
                let matches = node.is_some_and(|n| {
                    let rect = &n["rect"];
                    let center = Vec2::new(
                        ((rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap()) * 0.5) as f32,
                        ((rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap()) * 0.5) as f32,
                    );
                    n["visible"] == true
                        && center.distance(expected) < 1.5
                        && layout.ability_centers[slot].distance(expected) < 0.01
                });
                if !matches {
                    errors.push(format!(
                        "skill {slot} does not match its touch capture center"
                    ));
                }
            }
            for name in [
                "MobileAimHint",
                "TargetAimLabel",
                "LockedTargetLabel",
                "SocialOpenWheel",
            ] {
                if !hidden(name) {
                    errors.push(format!("unexpected {name}"));
                }
            }
        }
        if qa.settings() {
            for name in [
                "LockedTargetLabel",
                "BrushStatus",
                "CareerEntryActions",
                "CareerProfileButton",
                "CareerHistoryButton",
                "CareerFriendsButton",
                "CareerQueueLeaveButton",
            ] {
                if !hidden(name) {
                    errors.push(format!("unexpected {name} over settings"));
                }
            }
        }
        if qa.stage == 0
            && (!visible("EnemyDeathPortrait-99001")
                || !measured.iter().any(|node| {
                    node["name"] == "Enemy respawn countdown"
                        && node["visible"] == true
                        && node["text"] == "12"
                }))
        {
            errors.push("public enemy death portrait/countdown is not rendered".into());
        }
        let expected: &[&str] = match qa.stage {
            0 => &[
                "AlliedVitals",
                "TargetHealthRoot",
                "KillFeed",
                "AllyCamera-90001",
                "AllyCamera-90002",
                "AllyCamera-90003",
                "AllyCamera-90004",
            ],
            1 => &["MobileAttack"],
            2 => &["HiddenOverheadIcon"],
            3 => &["MobileDashVector", "MobileDashThumb"],
            4 => &["MobileRecall"],
            5 => &["PauseMenuRenderFpsControls"],
            _ => &["PauseMenuHudJoystickX", "PauseMenuHudJoystickY"],
        };
        for name in expected {
            if !visible(name) {
                errors.push(format!("{name} not visible"));
            }
        }
        if qa.interaction.is_some() {
            let layout = mobile.layout();
            if layout.joystick_center.distance(qa.interaction_stick()) > 1.0
                || mobile.movement != Vec2::ZERO
                || mobile.has_active_gesture()
            {
                errors.push("floating stick did not retain a neutral released base".into());
            }
            if !visible("EnemyPortraitDirection-999") {
                errors.push("selected live enemy portrait direction is not visible".into());
            }
            let feed = crate::hud_layout::phone_kill_feed_rect(mobile.viewport, mobile.safe);
            let feed_node = measured
                .iter()
                .find(|n| n["name"] == "KillFeed" && n["visible"] == true);
            if !feed_node.is_some_and(|n| {
                (n["rect"][0].as_f64().unwrap() as f32 - feed.min.x).abs() < 1.0
                    && (n["rect"][1].as_f64().unwrap() as f32 - feed.min.y).abs() < 1.0
            }) {
                errors.push("kill feed does not match the left purchase stack".into());
            }
        }
        if qa.stage == 1 && !hidden("ActionFeedback") {
            errors.push("empty attack showed an action feedback box".to_owned());
        }
        if qa.stage == 3 && mobile.dash_aim().is_none() {
            errors.push("raw dash gesture did not produce aim".to_owned());
        }
        if !errors.is_empty() {
            if qa.frames.is_multiple_of(60) {
                warn!("IPHONE_UX_QA stage {} not ready: {:?}", qa.stage, errors);
                let _ = std::fs::write(
                    qa.directory.join("readiness.json"),
                    serde_json::to_vec_pretty(
                        &serde_json::json!({"stage":qa.stage,"errors":errors,"nodes":measured}),
                    )
                    .unwrap(),
                );
            }
            return;
        }
        let file = qa.files()[qa.stage];
        let fps_hidden_once = qa.fps_hidden_once;
        let interaction_fixture = qa.interaction.map(|reverse| {
            serde_json::json!({
                "variant":if reverse {"back"} else {"forward"},
                "scripted_touch_phases":["Started","Moved","Ended"],
                "touch_down":qa.interaction_stick().to_array(),
                "joystick_base":mobile.layout().joystick_center.to_array(),
                "movement_after_release":mobile.movement.to_array(),
                "active_gesture_after_release":mobile.has_active_gesture(),
                "target_world_xz":[qa.target_x(),-10.0],
                "manual_interaction_verified":false
            })
        });
        qa.reports.push(serde_json::json!({
            "file":file,
            "readiness":"PASS",
            "frame_pacing": &*pacing,
            "visible_world_overhead_plates":visible_world_overhead_plates,
            "maximum_visible_world_overhead_plates":maximum_plates,
            "hostile_tower_fill_visible":tower_fill_visible,
            "fps_hidden_then_restored":fps_hidden_once,
            "interaction_fixture":interaction_fixture,
            "nodes":measured
        }));
    }
    let path = qa.directory.join(qa.files()[qa.stage]);
    qa.pending = true;
    commands
        .spawn(super::offscreen::screenshot(
            surface.as_deref().map(|s| &s.image),
        ))
        .observe(save_to_disk(path))
        .observe(readback);
}
fn readback(shot: On<ScreenshotCaptured>, mut qa: ResMut<Qa>, mut exit: MessageWriter<AppExit>) {
    let viewport = qa.viewport();
    if shot.image.width() != viewport.x || shot.image.height() != viewport.y {
        let _ = std::fs::write(qa.directory.join("size-error.json"), serde_json::to_vec_pretty(&serde_json::json!({"actual":[shot.image.width(),shot.image.height()],"expected":[viewport.x,viewport.y]})).unwrap());
        exit.write(AppExit::error());
        return;
    }
    qa.pending = false;
    qa.stage = if qa.first_only {
        qa.files().len()
    } else if qa.round2 {
        if qa.stage == 0 { 5 } else { qa.files().len() }
    } else {
        qa.stage + 1
    };
    qa.frames = 0;
    if qa.stage == qa.files().len() {
        let fixture_actors = qa.iphone.then(|| {
            IPHONE_FIXTURE_ACTORS
                .into_iter()
                .enumerate()
                .map(|(index, id)| {
                    serde_json::json!({
                        "player_id":id,
                        "position_xz":if qa.round2 && id == 999 {[qa.target_x(),-10.0]} else {fixture_actor_position(index).xz().to_array()},
                        "world_model":qa.round2 && id == 999,
                        "placement":if qa.round2 && id == 999 {"visible_synthetic_capsule"} else {"off_camera"},
                        "purpose":"top_portraits_target_frame_and_visible_aim_cue"
                    })
                })
                .collect::<Vec<_>>()
        });
        let report = serde_json::json!({"presentation_fixture":true,"synthetic_window_focus":std::env::var("OMOBA_QA_SYNTHETIC_FOCUS").as_deref()==Ok("1"),"authoritative_multiplayer_verified":false,"physical_device_verified":false,"viewport":[viewport.x,viewport.y],"language":crate::i18n::active().code(),"fixture_actors":fixture_actors,"files":if qa.round2 && !qa.first_only {vec![IPHONE_FILES[0],IPHONE_FILES[5]]} else {qa.files().to_vec()},"round2_aim_geometry_injected":qa.round2 && qa.interaction.is_none(),"synthetic_tower":(qa.round2 && qa.interaction.is_none()).then_some(serde_json::json!({"position_xz":[-12.0,-2.0],"radius":10.0})),"stages":qa.reports});
        let _ = std::fs::write(
            qa.directory.join("capture.json"),
            serde_json::to_vec_pretty(&report).unwrap(),
        );
        exit.write(AppExit::Success);
    }
}
