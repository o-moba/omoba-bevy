//! Browser-local renderer for the real OMOBA practice authority.
//! No socket, account, identity key, career write, or simulated online session.

mod arena;
mod explorer;
mod space;
mod touch;
#[path = "../../passport/src/scene_graph.rs"]
mod weapons;

use bevy::{
    picking::{events::PointerPress, hover::Hovered, pointer::PointerButton},
    prelude::*,
    ui::Pressed,
    ui_widgets::Button,
};
use common::offline::{EPOCH, LOCAL_ADDR, PracticeSession};
use shared::{HeroClass, clock::Instant, map::Team, wire::*};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicU32, Ordering},
};

const CLASSES: [HeroClass; 7] = [
    HeroClass::Dawnweaver,
    HeroClass::Wildspark,
    HeroClass::Cinderforge,
    HeroClass::Edgeweaver,
    HeroClass::Stormfist,
    HeroClass::Veilstalker,
    HeroClass::Emberveil,
];
const GREEN: Color = Color::srgb(0.57, 0.85, 0.48);
const BLUE: Color = Color::srgb(0.41, 0.65, 0.98);
const GOLD: Color = Color::srgb(0.94, 0.80, 0.44);
static FRAME: AtomicU32 = AtomicU32::new(0);
static ACTIONS: AtomicU32 = AtomicU32::new(0);
static LOCAL_X: AtomicU32 = AtomicU32::new(0);
static LOCAL_Z: AtomicU32 = AtomicU32::new(0);
static ROUND: AtomicU32 = AtomicU32::new(1);
static ACCEPTED: AtomicU32 = AtomicU32::new(0);
static MANA: AtomicU32 = AtomicU32::new(0);
// Read-only build smoke diagnostics, available through Trunk's wasm exports.
#[unsafe(no_mangle)]
pub extern "C" fn omoba_practice_frames() -> u32 {
    FRAME.load(Ordering::Relaxed)
}
#[unsafe(no_mangle)]
pub extern "C" fn omoba_practice_actions() -> u32 {
    ACTIONS.load(Ordering::Relaxed)
}
#[unsafe(no_mangle)]
pub extern "C" fn omoba_practice_x() -> f32 {
    f32::from_bits(LOCAL_X.load(Ordering::Relaxed))
}
#[unsafe(no_mangle)]
pub extern "C" fn omoba_practice_z() -> f32 {
    f32::from_bits(LOCAL_Z.load(Ordering::Relaxed))
}
#[unsafe(no_mangle)]
pub extern "C" fn omoba_practice_round() -> u32 {
    ROUND.load(Ordering::Relaxed)
}
#[unsafe(no_mangle)]
pub extern "C" fn omoba_practice_accepted_actions() -> u32 {
    ACCEPTED.load(Ordering::Relaxed)
}
#[unsafe(no_mangle)]
pub extern "C" fn omoba_practice_mana() -> f32 {
    f32::from_bits(MANA.load(Ordering::Relaxed))
}

#[derive(Resource)]
struct Practice {
    simulation: PracticeSession,
    frame: ServerPacket,
    class: usize,
    paused: bool,
    request: u64,
    route: Vec<[f32; 2]>,
    aim: Vec2,
}
impl Practice {
    fn new(class: usize, round: u64) -> Self {
        shared::catalog::ensure_loaded();
        // The pure host advances its own clock. Give it a virtual epoch with
        // room for backdated cooldowns/wave timers even just after page load,
        // when performance.now() may still be smaller than one second.
        let epoch = Instant::now() + std::time::Duration::from_secs(86_400);
        let mut simulation = PracticeSession::new(epoch);
        simulation.match_id = round;
        simulation.set_bot_difficulty(shared::bot_profile::BotDifficulty::Regular);
        simulation.command(ClientPacket::Join {
            handheld: Default::default(),
            prematch: false,
            team: Team::Green,
            character: CharacterChoice::Ipfs,
            hero_class: CLASSES[class],
            avatar: None,
            sprite_character: None,
            session_id: None,
            passport_ticket: None,
        });
        let frame = simulation.snapshot();
        ROUND.store(round as u32, Ordering::Relaxed);
        Self {
            simulation,
            frame,
            class,
            paused: false,
            request: 0,
            route: Vec::new(),
            aim: Vec2::ZERO,
        }
    }
    fn restart(&mut self, class: usize) {
        *self = Self::new(class, self.simulation.match_id + 1);
    }
    fn send(&mut self, packet: ClientPacket) {
        ACTIONS.fetch_add(1, Ordering::Relaxed);
        self.simulation.command(packet);
    }
    fn next_request(&mut self) -> u64 {
        self.request += 1;
        self.request
    }
}
#[derive(Component)]
struct Hud;
#[derive(Component)]
struct DesktopPanel;
#[derive(Component)]
struct Skills;
#[derive(Component)]
struct ClassButton(usize);
#[derive(Component)]
struct RestartButton;
#[derive(Component)]
struct PauseButton;

fn main() {
    let mut app = App::new();
    explorer::install(&mut app);
    space::install(&mut app);
    app.insert_resource(ClearColor(Color::srgb(0.025, 0.055, 0.045)))
        .insert_resource(Practice::new(1, 1))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "OMOBA · Verdant Practice".into(),
                        canvas: Some("#game".into()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: true,
                        resolution: (1280, 720).into(),
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: "assets".into(),
                    meta_check: bevy::asset::AssetMetaCheck::Never,
                    ..default()
                }),
        )
        .add_observer(activate_button)
        .add_systems(Startup, (setup, arena::setup))
        .add_systems(Update, (arena::tour_wings, arena::color_wings).chain())
        .add_systems(
            Update,
            (
                paint_buttons,
                input,
                simulate,
                arena::render,
                arena::animate,
                hud,
            )
                .chain(),
        )
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn((
        DesktopPanel,
        Node {
            position_type: PositionType::Absolute,
            top: px(16),
            left: px(20),
            right: px(20),
            padding: UiRect::all(px(12)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.025, 0.055, 0.045, 0.92)),
        children![(
            Text::new("OMOBA  /  VERDANT CONFLUENCE"),
            TextFont {
                font_size: FontSize::Px(17.0),
                ..default()
            },
            TextColor(GOLD),
            Hud
        )],
    ));
    commands.spawn((
        DesktopPanel,
        Node {
            position_type: PositionType::Absolute,
            bottom: px(104),
            left: px(20),
            padding: UiRect::all(px(12)),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.025, 0.055, 0.045, 0.94)),
        children![(
            Text::new("Q  W  E  R"),
            TextFont {
                font_size: FontSize::Px(15.0),
                ..default()
            },
            TextColor(Color::WHITE),
            Skills
        )],
    ));
    commands
        .spawn((
            DesktopPanel,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(15),
                left: px(20),
                right: px(20),
                column_gap: px(6),
                row_gap: px(6),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            },
            BackgroundColor(Color::srgba(0.025, 0.055, 0.045, 0.94)),
        ))
        .with_children(|parent| {
            for (i, class) in CLASSES.into_iter().enumerate() {
                let label = format!("{}  {}", i + 1, class.display_name());
                parent.spawn((
                    Button,
                    Hovered::default(),
                    AccessibleLabel::new(label.clone()),
                    ClassButton(i),
                    Node {
                        padding: UiRect::axes(px(10), px(12)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.10, 0.19, 0.15)),
                    children![(
                        Text::new(label),
                        Pickable::IGNORE,
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(Color::WHITE)
                    )],
                ));
            }
            parent.spawn((
                Button,
                Hovered::default(),
                AccessibleLabel::new("Esc  Pause"),
                PauseButton,
                Node {
                    padding: UiRect::axes(px(10), px(12)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.17, 0.20, 0.16)),
                children![(
                    Text::new("Esc  Pause"),
                    Pickable::IGNORE,
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    }
                )],
            ));
            parent.spawn((
                Button,
                Hovered::default(),
                AccessibleLabel::new("N  Restart"),
                RestartButton,
                Node {
                    padding: UiRect::axes(px(10), px(12)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.23, 0.20, 0.11)),
                children![(
                    Text::new("N  Restart"),
                    Pickable::IGNORE,
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    }
                )],
            ));
        });
}

fn activate_button(
    event: On<PointerPress>,
    mut practice: ResMut<Practice>,
    buttons: Query<(Option<&ClassButton>, Has<RestartButton>, Has<PauseButton>), With<Button>>,
) {
    if event.button != PointerButton::Primary {
        return;
    }
    let Ok((class, restart, pause)) = buttons.get(event.entity) else {
        return;
    };
    if let Some(class) = class {
        practice.restart(class.0);
    } else if restart {
        let class = practice.class;
        practice.restart(class);
    } else if pause {
        practice.paused = !practice.paused;
    }
}

fn paint_buttons(mut buttons: Query<(&Hovered, Has<Pressed>, &mut BackgroundColor), With<Button>>) {
    for (hovered, pressed, mut color) in &mut buttons {
        color.set_if_neq(button_color(hovered.get(), pressed));
    }
}

fn button_color(hovered: bool, pressed: bool) -> BackgroundColor {
    if pressed {
        GOLD
    } else if hovered {
        Color::srgb(0.22, 0.34, 0.23)
    } else {
        Color::srgb(0.10, 0.19, 0.15)
    }
    .into()
}

fn input(
    mut practice: ResMut<Practice>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
) {
    if explorer::active() {
        return;
    }
    let touch = touch::take();
    let tapped = |n: usize| touch.taps & (1u32 << n) != 0;
    if tapped(6) || keys.just_pressed(KeyCode::Escape) {
        practice.paused = !practice.paused;
    }
    if tapped(7) || keys.just_pressed(KeyCode::KeyN) {
        let class = practice.class;
        practice.restart(class);
    }
    let class_keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
    ];
    for (i, key) in class_keys.into_iter().enumerate() {
        if tapped(9 + i) || keys.just_pressed(key) {
            practice.restart(i);
        }
    }
    if practice.paused {
        return;
    }
    let Some(local) = practice.simulation.world.players.get(&LOCAL_ADDR) else {
        return;
    };
    let position = Vec2::new(local.hero.x, local.hero.z);
    let y = local.hero.y;
    let dash_sequence = local.hero.utility.dash_sequence;
    let speed = common::hero_stats::move_speed(local);
    if touch.enabled && touch.facing != Vec2::ZERO {
        practice.aim = position + touch.facing.yx() * 10.;
    } else if let Some(cursor) = touch
        .target
        .map(|p| p * window.size())
        .or_else(|| (!touch.enabled).then(|| window.cursor_position()).flatten())
        && let Ok(ray) = camera.0.viewport_to_world(camera.1, cursor)
        && let Some(distance) = ray.intersect_plane(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))
    {
        practice.aim = ray.get_point(distance).xz();
    }
    if touch.target.is_some() || mouse.just_pressed(MouseButton::Right) {
        let discs: Vec<_> = practice
            .simulation
            .world
            .structures
            .values()
            .filter(|s| s.state.hp > 0.0)
            .map(|s| shared::navigation::Disc {
                center: [s.state.x, s.state.z],
                radius: if s.state.kind == StructureKind::BaseTower {
                    3.2
                } else {
                    1.3
                },
            })
            .collect();
        practice.route = shared::navigation::world_navigation()
            .plan_route(position.into(), practice.aim.into(), &discs)
            .unwrap_or_default();
    }
    let pressed = |key| if keys.pressed(key) { 1.0 } else { 0.0 };
    let mut direction = touch.stick
        + Vec2::new(
            pressed(KeyCode::ArrowRight) - pressed(KeyCode::ArrowLeft),
            pressed(KeyCode::ArrowUp) - pressed(KeyCode::ArrowDown),
        );
    direction = direction.yx();
    if direction.length_squared() > 0.0 {
        practice.route.clear();
    } else if let Some(point) = practice.route.first().copied() {
        direction = Vec2::from(point) - position;
        if direction.length() < 0.6 {
            practice.route.remove(0);
        }
    }
    if direction.length_squared() > 0.01 {
        let delta = direction.normalize() * speed * time.delta_secs().min(0.05);
        let next = position + delta;
        practice.send(ClientPacket::Transform {
            input_kind: Default::default(),
            input_active: true,
            x: next.x,
            y,
            z: next.y,
            yaw: delta.x.atan2(delta.y),
            dash_sequence,
        });
    }
    let round = practice.simulation.match_id;
    let attack = touch.attack || tapped(8) || keys.pressed(KeyCode::Space);
    if mouse.pressed(MouseButton::Left) || attack {
        // Never attack through the DOM/HUD: bottom and top bands own their clicks.
        let on_world = window
            .cursor_position()
            .is_none_or(|p| p.y > 85.0 && p.y < window.height() - 95.0);
        if (attack || on_world)
            && let Some(target) = nearest_target(&practice, position)
        {
            let request_id = practice.next_request();
            practice.send(ClientPacket::BasicAttack {
                target,
                server_epoch: EPOCH,
                match_id: round,
                request_id,
            });
        }
    }
    for (slot, key) in [KeyCode::KeyQ, KeyCode::KeyW, KeyCode::KeyE, KeyCode::KeyR]
        .into_iter()
        .enumerate()
    {
        if tapped(slot) || keys.just_pressed(key) {
            let request_id = practice.next_request();
            let aim = practice.aim.into();
            practice.send(ClientPacket::CastSkill {
                slot: slot as u8,
                aim,
                server_epoch: EPOCH,
                match_id: round,
                request_id,
            });
        }
    }
    for (slot, (key, action)) in [
        (KeyCode::KeyF, shared::utility::UtilityAction::Dash),
        (KeyCode::KeyB, shared::utility::UtilityAction::Recall),
        (KeyCode::KeyH, shared::utility::UtilityAction::Haste),
    ]
    .into_iter()
    .enumerate()
    {
        if tapped([4, 5, 16][slot]) || keys.just_pressed(key) {
            let request_id = practice.next_request();
            let direction = (practice.aim - position).normalize_or_zero().into();
            practice.send(ClientPacket::Utility {
                action,
                direction,
                server_epoch: EPOCH,
                match_id: round,
                request_id,
            });
        }
    }
}

fn nearest_target(practice: &Practice, position: Vec2) -> Option<TargetId> {
    let ServerPacket::Snapshot {
        players,
        minions,
        structures,
        neutrals,
        ..
    } = &practice.frame
    else {
        return None;
    };
    let mut targets = Vec::new();
    for p in players
        .iter()
        .filter(|p| p.team != Team::Green && p.hp > 0.0)
    {
        targets.push((
            Vec2::new(p.x, p.z).distance_squared(position),
            TargetId::player(p.id),
        ));
    }
    for p in minions
        .iter()
        .filter(|p| p.team != Team::Green && p.hp > 0.0)
    {
        targets.push((
            Vec2::new(p.x, p.z).distance_squared(position),
            TargetId {
                kind: TargetKind::Minion,
                id: p.id,
            },
        ));
    }
    for p in structures
        .iter()
        .filter(|p| p.team != Team::Green && p.hp > 0.0 && !p.protected)
    {
        targets.push((
            Vec2::new(p.x, p.z).distance_squared(position),
            TargetId {
                kind: TargetKind::Structure,
                id: p.id,
            },
        ));
    }
    for p in neutrals.iter().filter(|p| p.hp > 0.0) {
        targets.push((
            Vec2::new(p.x, p.z).distance_squared(position),
            TargetId {
                kind: TargetKind::Neutral,
                id: p.id,
            },
        ));
    }
    targets
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, target)| target)
}

fn simulate(mut practice: ResMut<Practice>, time: Res<Time>) {
    if !explorer::active() && arena::omoba_practice_3d() == 1 && !practice.paused {
        practice.simulation.advance(time.delta_secs().min(0.05));
    }
    practice.frame = practice.simulation.snapshot();
    FRAME.fetch_add(1, Ordering::Relaxed);
    if let Some(p) = practice.simulation.world.players.get(&LOCAL_ADDR) {
        LOCAL_X.store(p.hero.x.to_bits(), Ordering::Relaxed);
        LOCAL_Z.store(p.hero.z.to_bits(), Ordering::Relaxed);
        ACCEPTED.store(p.hero.last_action.sequence as u32, Ordering::Relaxed);
        MANA.store(p.hero.mana.to_bits(), Ordering::Relaxed);
    }
}

fn hud(
    practice: Res<Practice>,
    mut panels: Query<&mut Node, With<DesktopPanel>>,
    mut title: Single<&mut Text, With<Hud>>,
    mut skills: Single<&mut Text, (With<Skills>, Without<Hud>)>,
) {
    let ServerPacket::Snapshot {
        players,
        your_id,
        scoreboard,
        game_state,
        ..
    } = &practice.frame
    else {
        return;
    };
    let seconds = practice.simulation.world.match_elapsed_secs as u32;
    let green = scoreboard.as_ref().map_or(0, |s| {
        s.players
            .iter()
            .filter(|p| p.team == Team::Green)
            .map(|p| p.kills)
            .sum::<u32>()
    });
    let blue = scoreboard.as_ref().map_or(0, |s| {
        s.players
            .iter()
            .filter(|p| p.team == Team::Blue)
            .map(|p| p.kills)
            .sum::<u32>()
    });
    let state = if practice.paused {
        "PAUSED | Esc to resume"
    } else if matches!(
        game_state,
        GameState::Victory {
            winner: Team::Green
        }
    ) {
        "VICTORY | N to play again"
    } else if matches!(game_state, GameState::Victory { .. }) {
        "DEFEAT | N to play again"
    } else {
        "LOCAL PRACTICE | BOTS | NO RATING"
    };
    let hero = players.iter().find(|p| p.id == *your_id);
    if explorer::active() || touch::enabled() {
        for mut panel in &mut panels {
            if panel.display != Display::None {
                panel.display = Display::None;
            }
        }
        let mut values = [0; 32];
        values[..7].copy_from_slice(&[
            green,
            blue,
            seconds,
            practice.class as u32,
            if practice.paused {
                1
            } else if matches!(
                game_state,
                GameState::Victory {
                    winner: Team::Green
                }
            ) {
                2
            } else if matches!(game_state, GameState::Victory { .. }) {
                3
            } else {
                0
            },
            0,
            0,
        ]);
        if let Some(hero) = hero {
            values[5] = hero.hp.ceil() as u32;
            values[6] = hero.max_hp.ceil() as u32;
            values[7] = hero.mana as u32;
            for (i, cd) in hero
                .skill_cooldown_remaining_secs
                .iter()
                .enumerate()
                .take(4)
            {
                values[8 + i] = cd.ceil() as u32;
            }
            values[12] = hero.level;
            values[13] = hero.max_mana as u32;
            values[14] = hero.utility.dash_remaining_secs.ceil() as u32;
            values[15] = hero.utility.recall_remaining_secs.ceil() as u32;
            values[16] = hero.utility.haste_remaining_secs.ceil() as u32;
            values[17] = hero.gold;
        }
        // Map the live positions to the same axes as the 3D camera.
        let half = shared::map::geometry().bounds.max[0];
        let axis = |x: f32| ((x / half + 1.) * 500.).clamp(0., 1000.) as u32;
        for (slot, p) in values[18..]
            .iter_mut()
            .zip(players.iter().filter(|p| p.hp > 0.))
        {
            let tint = if p.id == *your_id {
                3
            } else if p.team == Team::Green {
                1
            } else {
                2
            };
            *slot = axis(p.z) | axis(-p.x) << 10 | tint << 20;
        }
        touch::publish(values);
        return;
    }
    **title = Text::new(format!(
        "OMOBA  /  VERDANT CONFLUENCE       {green}  :  {blue}       {:02}:{:02}\n{state}       {}{}",
        seconds / 60,
        seconds % 60,
        CLASSES[practice.class].display_name(),
        hero.map_or(String::new(), |p| format!(
            "  |  Lv {}  |  HP {:.0}/{:.0}  |  MP {:.0}  |  {} gold",
            p.level, p.hp, p.max_hp, p.mana, p.gold
        ))
    ));
    let abilities = CLASSES[practice.class].abilities();
    **skills = Text::new(format!(
        "{}\nArrows: move   Right-click: route   Space/click: attack   F: dash   B: recall\n1-7: change class and start a new practice",
        abilities
            .iter()
            .enumerate()
            .map(|(i, a)| format!(
                "{}  {} {}",
                ["Q", "W", "E", "R"][i],
                a.name,
                hero.map_or(String::new(), |p| {
                    if p.skill_cooldown_remaining_secs[i] > 0.1 {
                        format!("({:.1}s)", p.skill_cooldown_remaining_secs[i])
                    } else {
                        "[ready]".into()
                    }
                })
            ))
            .collect::<Vec<_>>()
            .join("    ")
    ));
}
