//! Screen-space combat identity, allied vitals and global identity-only kill notices.
// i18n-strict
use crate::ui::Button;
use crate::{
    camera::MainCamera,
    combat::CombatStats,
    hud_layout::{HudLayout, HudRegion},
    mobile_controls::MobileControls,
    net::{ClientSession, GameStateSnapshot, NetworkPlayerId, PlayerProgression},
    player::Player,
    team::{AvatarThumbnails, Team},
};
use bevy::prelude::*;
use shared::live_score::{LiveScorePlayer, LiveScoreboard};
use std::collections::HashMap;

#[derive(Component)]
pub(super) struct AlliedPortrait(u64);

#[derive(Default, Resource)]
pub(crate) struct TacticalHud {
    occupied: Vec<Rect>,
    plates: HashMap<Entity, [Entity; 5]>,
    allies: Option<Entity>,
    feed_root: Option<Entity>,
    allies_key: String,
    feed_key: String,
    feed: KillFeed,
}

#[derive(Default)]
struct KillFeed {
    round: Option<(u64, u64)>,
    last_id: u64,
    entries: Vec<(LiveScorePlayer, LiveScorePlayer, f64)>,
}
impl KillFeed {
    fn ingest(&mut self, round: (u64, u64), board: &LiveScoreboard, now: f64) {
        if self.round != Some(round) {
            self.round = Some(round);
            self.entries.clear();
            self.last_id = board.kills.iter().map(|e| e.event_id).max().unwrap_or(0);
            return;
        }
        for kill in &board.kills {
            if kill.event_id <= self.last_id {
                continue;
            }
            self.last_id = kill.event_id;
            let killer = board.players.iter().find(|p| p.player_id == kill.killer_id);
            let victim = board.players.iter().find(|p| p.player_id == kill.victim_id);
            if let (Some(killer), Some(victim)) = (killer, victim) {
                self.entries
                    .push((killer.clone(), victim.clone(), now + 6.0));
            }
        }
        self.entries.retain(|(_, _, until)| *until > now);
        if self.entries.len() > 3 {
            self.entries.drain(..self.entries.len() - 3);
        }
    }
}

const PHONE_FEED_ROW_HEIGHT: f32 = 14.0;
const PHONE_FEED_ROW_GAP: f32 = 2.0;
const PHONE_FEED_PORTRAIT: f32 = 12.0;

fn kill_feed_row_limit(phone: bool, height: f32) -> usize {
    if phone {
        ((height + PHONE_FEED_ROW_GAP) / (PHONE_FEED_ROW_HEIGHT + PHONE_FEED_ROW_GAP))
            .floor()
            .clamp(0.0, 2.0) as usize
    } else {
        3
    }
}

fn kill_feed_row_node(phone: bool) -> Node {
    Node {
        column_gap: Val::Px(if phone { 2.0 } else { 3.0 }),
        max_width: Val::Percent(100.0),
        height: if phone {
            Val::Px(PHONE_FEED_ROW_HEIGHT)
        } else {
            Val::Auto
        },
        flex_shrink: if phone { 0.0 } else { 1.0 },
        align_self: if phone {
            AlignSelf::FlexStart
        } else {
            AlignSelf::FlexEnd
        },
        align_items: AlignItems::Center,
        padding: UiRect::all(Val::Px(if phone { 1.0 } else { 2.0 })),
        ..default()
    }
}

fn team_color(team: Team) -> Color {
    match team {
        Team::Blue => Color::srgb(0.2, 0.65, 1.0),
        Team::Green => Color::srgb(0.25, 0.95, 0.55),
    }
}
fn label(text: String, size: f32, color: Color) -> (Text, TextFont, TextColor) {
    (
        Text::new(text),
        crate::ui::theme::text(size),
        TextColor(color),
    )
}
fn ratio(value: f32, max: f32) -> f32 {
    if value.is_finite() && max.is_finite() && max > 0.0 {
        (value / max).clamp(0.0, 1.0)
    } else {
        0.0
    }
}
fn portrait(
    commands: &mut Commands,
    parent: Entity,
    p: &LiveScorePlayer,
    thumbs: Option<&AvatarThumbnails>,
    size: f32,
) {
    let mut entity = commands.spawn((
        Node {
            width: Val::Px(size),
            height: Val::Px(size),
            flex_shrink: 0.0,
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::MAX,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor::all(team_color(p.team.into())),
        BackgroundColor(Color::BLACK),
        ChildOf(parent),
    ));
    if let Some(image) = p
        .avatar
        .as_ref()
        .and_then(|slug| thumbs.and_then(|t| t.0.get(slug)))
    {
        entity.insert(ImageNode::new(image.clone()));
    } else {
        entity.with_child(label(
            p.nickname.chars().take(1).collect(),
            14.0_f32.min(size * 0.65),
            Color::WHITE,
        ));
    }
}

const PLATE_SIZE: Vec2 = Vec2::new(104.0, 36.0);
const SELF_HP: Color = Color::srgb(0.2, 0.97, 0.76);
const ALLY_HP: Color = Color::srgb(0.42, 0.8, 1.);
const ENEMY_HP: Color = Color::srgb(1.0, 0.26, 0.24);
const MANA: Color = Color::srgb(0.12, 0.55, 1.0);

fn overhead_hp(local: bool, team: Team, viewer: Option<Team>) -> Color {
    if local {
        SELF_HP
    } else if viewer == Some(team) {
        ALLY_HP
    } else if viewer.is_some() {
        ENEMY_HP
    } else {
        Color::WHITE
    }
}

impl TacticalHud {
    // Try above the anchor first. Near the top edge, walk down from the
    // original row instead. Each step clears at least one occupied rectangle.
    pub(crate) fn avoid_overlays(&self, base: Rect) -> Rect {
        let mut rect = base;
        for below in [false, true] {
            rect = base;
            while let Some(other) = self.occupied.iter().find(|p| !p.intersect(rect).is_empty()) {
                let dy = if below {
                    other.max.y + 2.0 - rect.min.y
                } else {
                    other.min.y - 2.0 - rect.max.y
                };
                rect.min.y += dy;
                rect.max.y += dy;
            }
            if rect.min.y >= 0.0 {
                break;
            }
        }
        rect
    }

    fn place_plate(&mut self, anchor: Vec2, viewport: Vec2) -> Rect {
        let start = anchor - Vec2::new(PLATE_SIZE.x * 0.5, PLATE_SIZE.y);
        let start = start.clamp(Vec2::ZERO, (viewport - PLATE_SIZE).max(Vec2::ZERO));
        let plate = self.avoid_overlays(Rect::from_corners(start, start + PLATE_SIZE));
        self.occupied.push(plate);
        plate
    }
}

fn overhead_plate_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Px(PLATE_SIZE.x),
        height: Val::Px(PLATE_SIZE.y),
        ..default()
    }
}

fn overhead_fill_node(fraction: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        bottom: Val::Px(0.0),
        width: Val::Percent(fraction * 100.0),
        ..default()
    }
}

fn spawn_overhead_plate(commands: &mut Commands) -> [Entity; 5] {
    let root = commands
        .spawn((
            overhead_plate_node(),
            Pickable::IGNORE,
            ZIndex(7),
            Name::new("HeroOverheadPlate"),
        ))
        .id();
    // Independent rows prevent a long or tall nickname from shrinking the bars.
    let text = commands
        .spawn((
            label(String::new(), 11.0, Color::WHITE),
            TextLayout::new(Justify::Center, bevy::text::LineBreak::NoWrap),
            TextShadow {
                offset: Vec2::new(1., 1.),
                color: crate::ui::terrace::INK,
            },
            BackgroundColor(crate::ui::terrace::INK.with_alpha(0.66)),
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                border_radius: BorderRadius::top(Val::Px(5.)),
                left: Val::Px(2.0),
                top: Val::Px(2.0),
                width: Val::Px(100.0),
                height: Val::Px(14.0),
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let level = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-5.),
                top: Val::Px(14.),
                width: Val::Px(20.),
                height: Val::Px(20.),
                border: UiRect::all(Val::Px(1.)),
                border_radius: BorderRadius::MAX,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(crate::ui::terrace::GOLD),
            BackgroundColor(crate::ui::terrace::INK),
            ZIndex(2),
            Pickable::IGNORE,
            ChildOf(root),
        ))
        .id();
    let number = commands
        .spawn((
            label(String::new(), 11., crate::ui::terrace::PAPER),
            TextLayout::no_wrap(),
            ChildOf(level),
            Pickable::IGNORE,
        ))
        .id();
    let fills = [
        (18.0, 8.0, SELF_HP, "HeroOverheadHp"),
        (28.0, 4.0, MANA, "HeroOverheadMana"),
    ]
    .map(|(top, height, color, name)| {
        let track = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(2.0),
                    top: Val::Px(top),
                    width: Val::Px(100.0),
                    height: Val::Px(height),
                    ..default()
                },
                BackgroundColor(crate::ui::terrace::INK),
                Outline {
                    width: Val::Px(1.),
                    offset: Val::ZERO,
                    color: crate::ui::terrace::INK,
                },
                Pickable::IGNORE,
                Name::new(name),
                ChildOf(root),
            ))
            .id();
        if name == "HeroOverheadHp" {
            for tick in 1..8 {
                commands.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(tick as f32 * 12.5),
                        height: Val::Percent(100.),
                        width: Val::Px(1.),
                        ..default()
                    },
                    BackgroundColor(crate::ui::terrace::INK.with_alpha(0.36)),
                    Pickable::IGNORE,
                    ChildOf(track),
                    ZIndex(1),
                ));
            }
        }
        commands
            .spawn((
                overhead_fill_node(1.0),
                Pickable::IGNORE,
                BackgroundColor(color),
                ChildOf(track),
            ))
            .id()
    });
    [root, text, fills[0], fills[1], number]
}

/// Screen-pixel-sized plates remain readable at every camera distance.
pub(super) fn update_overhead(
    mut commands: Commands,
    mut state: ResMut<TacticalHud>,
    mobile: Option<Res<MobileControls>>,
    session: Res<ClientSession>,
    game: Res<GameStateSnapshot>,
    scale: Option<Res<UiScale>>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    anchors: Query<(&super::bars::CombatBarAnchor, &Transform)>,
    local_team: Query<&Team, With<Player>>,
    regions: Query<(&HudRegion, &Node)>,
    mut labels: Query<&mut Text>,
    mut projected: Local<Vec<(Vec2, u64, Entity)>>,
    owners: Query<(
        &CombatStats,
        &NetworkPlayerId,
        Option<&PlayerProgression>,
        &Team,
        Has<Player>,
        Option<&crate::net::NetworkHeroClass>,
    )>,
) {
    state.plates.retain(|owner, ids| {
        if owners.get(*owner).is_ok() {
            true
        } else {
            commands.entity(ids[0]).despawn();
            false
        }
    });
    let enabled = mobile.as_ref().is_some_and(|m| m.enabled)
        && session.join_confirmed()
        && matches!(game.state, crate::net::GameState::Running);
    let viewer = local_team.single().ok().copied().or_else(|| {
        game.scoreboard
            .as_ref()?
            .players
            .iter()
            .find(|p| p.player_id == game.your_id)
            .map(|p| p.team.into())
    });
    state.occupied.clear();
    projected.clear();
    if let Some(mobile) = mobile.as_deref().filter(|_| enabled) {
        let layout = HudLayout::phone(mobile);
        // A projected name must never obscure navigation, map pings or purchases.
        state.occupied.extend([
            layout.minimap,
            layout.icon_buttons,
            layout.allies,
            layout.quick_buy,
            layout.region(HudRegion::ScoreStrip),
        ]);
        for (&region, node) in &regions {
            if node.display != Display::None
                && matches!(region, HudRegion::TargetFrame | HudRegion::BrushChip)
            {
                state.occupied.push(layout.region(region));
            }
        }
    }
    let camera = camera.single().ok();
    let viewport = camera
        .and_then(|(c, _)| c.logical_viewport_size())
        .map(|size| crate::hud_layout::world_to_ui(size, scale.as_deref()))
        .unwrap_or_default();
    for (anchor, pose) in &anchors {
        let Ok((stats, id, progress, team, local, class)) = owners.get(anchor.target) else {
            continue;
        };
        let position = if enabled && stats.is_alive() {
            camera
                .and_then(|(camera, transform)| {
                    camera.world_to_viewport(transform, pose.translation).ok()
                })
                .map(|p| crate::hud_layout::world_to_ui(p, scale.as_deref()))
        } else {
            None
        };
        let Some(p) = position.filter(|p| Rect::from_corners(Vec2::ZERO, viewport).contains(*p))
        else {
            if let Some(ids) = state.plates.get(&anchor.target) {
                commands.entity(ids[0]).insert(Node {
                    display: Display::None,
                    ..overhead_plate_node()
                });
            }
            continue;
        };
        let ids = *state
            .plates
            .entry(anchor.target)
            .or_insert_with(|| spawn_overhead_plate(&mut commands));
        projected.push((p, id.0, ids[0]));
        let name = game
            .scoreboard
            .as_ref()
            .and_then(|b| b.players.iter().find(|p| p.player_id == id.0))
            .filter(|p| !p.nickname.trim().is_empty())
            .map(|p| p.nickname.chars().take(13).collect::<String>())
            .unwrap_or_else(|| {
                crate::i18n::data::hero_name(class.map_or(shared::HeroClass::Warrior, |c| c.0))
                    .chars()
                    .take(13)
                    .collect()
            });
        // The theme selects a script-specific font. Never replace that font
        // with Bevy's default when refreshing a name or level.
        let text = Text::new(name);
        let number = progress.map_or(1, |p| p.level).to_string();
        if let Ok(mut level) = labels.get_mut(ids[4]) {
            if level.0 != number {
                level.0 = number;
            }
        } else {
            commands.entity(ids[4]).insert(Text::new(number));
        }
        if let Ok(mut current) = labels.get_mut(ids[1]) {
            if current.0 != text.0 {
                *current = text;
            }
        } else {
            commands.entity(ids[1]).insert(text);
        }
        for (entity, value) in [
            (ids[2], ratio(stats.hp, stats.max_hp)),
            (ids[3], ratio(stats.mana, stats.max_mana)),
        ] {
            commands.entity(entity).insert(overhead_fill_node(value));
        }
        commands
            .entity(ids[2])
            .insert(BackgroundColor(overhead_hp(local, *team, viewer)));
    }
    projected.sort_unstable_by(|a, b| b.0.y.total_cmp(&a.0.y).then(a.1.cmp(&b.1)));
    for &(anchor, _, root) in projected.iter() {
        let plate = state.place_plate(anchor, viewport);
        commands.entity(root).insert(Node {
            // Suppress a remote label if the only free slot would point at
            // another hero on the opposite side of the minimap.
            display: if plate.max.y > viewport.y
                || (plate.max.y - anchor.y).abs() > PLATE_SIZE.y * 2.5
            {
                Display::None
            } else {
                Display::Flex
            },
            left: Val::Px(plate.min.x),
            top: Val::Px(plate.min.y),
            ..overhead_plate_node()
        });
    }
}

pub(super) fn update_tactical_hud(
    mut commands: Commands,
    mut state: ResMut<TacticalHud>,
    time: Res<Time>,
    game: Res<GameStateSnapshot>,
    session: Res<ClientSession>,
    mobile: Option<Res<MobileControls>>,
    thumbs: Option<Res<AvatarThumbnails>>,
    windows: Query<&Window>,
    scale: Option<Res<UiScale>>,
    actors: Query<(&NetworkPlayerId, &CombatStats)>,
    local: Query<&Team, With<Player>>,
    pressed_allies: Query<(&Interaction, &AlliedPortrait), Changed<Interaction>>,
    mut focus: ResMut<crate::camera::AllyCameraFocus>,
    mut navigation: ResMut<crate::minimap::MinimapNavigationState>,
    context: Res<crate::input_context::GameplayInputContext>,
) {
    if context.gameplay_allowed() {
        for (interaction, ally) in &pressed_allies {
            if *interaction == Interaction::Pressed {
                focus.player_id = Some(ally.0);
                navigation.focus_target = None;
            }
        }
    }
    let viewport = windows
        .iter()
        .next()
        .map(|w| crate::hud_layout::ui_viewport(w, scale.as_deref()))
        .unwrap_or(Vec2::new(1280.0, 720.0));
    let layout = crate::hud_layout::HudLayout::resolve(viewport, mobile.as_deref(), false);
    let show = session.join_confirmed() && matches!(game.state, crate::net::GameState::Running);
    let board = game.scoreboard.as_ref();
    if let Some(board) = board {
        state.feed.ingest(
            (game.meta.server_epoch, game.meta.match_id),
            board,
            time.elapsed_secs_f64(),
        );
    }
    let mut allies = Vec::new();
    if show && let (Some(board), Ok(team)) = (board, local.single()) {
        for player in board
            .players
            .iter()
            .filter(|p| p.team == *team && p.player_id != game.your_id)
            .take(4)
        {
            let hp = actors
                .iter()
                .find(|(id, _)| id.0 == player.player_id)
                .map(|(_, s)| ratio(s.hp, s.max_hp));
            allies.push((player, hp));
        }
    }
    // Rebuild only when displayed values change, not on each millisecond of
    // an authoritative countdown snapshot.
    let displayed: Vec<_> = allies
        .iter()
        .map(|(p, hp)| {
            (
                p.player_id,
                &p.nickname,
                &p.avatar,
                p.team,
                *hp,
                p.respawn_remaining_ms.div_ceil(1000),
            )
        })
        .collect();
    let key = format!("{displayed:?}:{:?}:{:?}", layout.allies, focus.player_id);
    if key != state.allies_key {
        if let Some(root) = state.allies.take() {
            commands.entity(root).despawn();
        }
        state.allies_key = key;
        if !allies.is_empty() {
            let root = commands
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(layout.allies.min.x),
                        top: Val::Px(layout.allies.min.y),
                        column_gap: Val::Px(layout.ally_cell_gap),
                        ..default()
                    },
                    Name::new("AlliedVitals"),
                    ZIndex(12),
                ))
                .id();
            let cell = layout.ally_cell_width;
            let phone = layout.form == crate::ui::theme::Form::Phone;
            let portrait_side = (cell - 2.0).min(if phone { 29.0 } else { 32.0 });
            for (p, hp) in allies {
                let col = commands
                    .spawn((
                        Node {
                            width: Val::Px(cell),
                            height: Val::Px(layout.ally_cell_height),
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(if phone { 2.0 } else { 3.0 }),
                            ..default()
                        },
                        Button,
                        Interaction::None,
                        AlliedPortrait(p.player_id),
                        crate::ui::TestId::new(format!("AllyCamera-{}", p.player_id)),
                        BorderColor::all(if focus.player_id == Some(p.player_id) {
                            crate::ui::tokens::color::GOLD_400
                        } else {
                            Color::NONE
                        }),
                        ChildOf(root),
                    ))
                    .id();
                portrait(&mut commands, col, p, thumbs.as_deref(), portrait_side);
                if p.respawn_remaining_ms > 0 {
                    commands
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(0.0),
                                width: Val::Percent(100.0),
                                height: Val::Px(portrait_side),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
                            Pickable::IGNORE,
                            ZIndex(2),
                            ChildOf(col),
                            Name::new("Ally respawn countdown"),
                        ))
                        .with_child((
                            label(
                                p.respawn_remaining_ms.div_ceil(1000).to_string(),
                                if phone { 13.0 } else { 19.0 },
                                Color::WHITE,
                            ),
                            Pickable::IGNORE,
                        ));
                }
                let bg = commands
                    .spawn((
                        Node {
                            width: Val::Px(portrait_side),
                            height: Val::Px(if phone { 3.0 } else { 5.0 }),
                            ..default()
                        },
                        BackgroundColor(Color::BLACK),
                        ChildOf(col),
                    ))
                    .id();
                if let Some(hp) = hp {
                    commands.spawn((
                        Node {
                            width: Val::Percent(hp * 100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(team_color(p.team.into())),
                        ChildOf(bg),
                    ));
                } else {
                    commands.spawn((label("?".into(), 10.0, Color::WHITE), ChildOf(col)));
                }
            }
            state.allies = Some(root);
        }
    }
    let key = format!("{show}:{:?}:{:?}", state.feed.entries, layout.kill_feed());
    if key != state.feed_key {
        if let Some(root) = state.feed_root.take() {
            commands.entity(root).despawn();
        }
        state.feed_key = key;
        if show && !state.feed.entries.is_empty() {
            let phone = mobile.as_ref().is_some_and(|m| m.enabled);
            let root = commands
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(layout.kill_feed().min.x),
                        top: Val::Px(layout.kill_feed().min.y),
                        width: Val::Px(layout.kill_feed().width()),
                        height: if phone {
                            Val::Px(layout.kill_feed().height())
                        } else {
                            Val::Auto
                        },
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(if phone { PHONE_FEED_ROW_GAP } else { 3.0 }),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    Pickable::IGNORE,
                    ZIndex(20),
                    Name::new("KillFeed"),
                ))
                .id();
            let portrait_size = if phone { PHONE_FEED_PORTRAIT } else { 24.0 };
            let font_size = if phone { 9.0 } else { 11.0 };
            for (killer, victim, _) in state
                .feed
                .entries
                .iter()
                .rev()
                .take(kill_feed_row_limit(phone, layout.kill_feed().height()))
            {
                let row = commands
                    .spawn((
                        kill_feed_row_node(phone),
                        BackgroundColor(Color::srgba(0.01, 0.02, 0.04, 0.85)),
                        ChildOf(root),
                    ))
                    .id();
                portrait(&mut commands, row, killer, thumbs.as_deref(), portrait_size);
                commands.spawn((
                    label(
                        killer.nickname.chars().take(12).collect(),
                        font_size,
                        team_color(killer.team.into()),
                    ),
                    TextLayout::no_wrap(),
                    Node {
                        min_width: Val::Px(0.0),
                        max_width: Val::Px(if phone { 68.0 } else { 104.0 }),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    ChildOf(row),
                ));
                commands.spawn((
                    crate::ui::widgets::icon_node(
                        crate::ui::kit_assets::Icon::HudKill,
                        if phone { 10.0 } else { 16.0 },
                        Color::WHITE,
                    ),
                    ChildOf(row),
                ));
                portrait(&mut commands, row, victim, thumbs.as_deref(), portrait_size);
                commands.spawn((
                    label(
                        victim.nickname.chars().take(12).collect(),
                        font_size,
                        team_color(victim.team.into()),
                    ),
                    TextLayout::no_wrap(),
                    Node {
                        min_width: Val::Px(0.0),
                        max_width: Val::Px(if phone { 68.0 } else { 104.0 }),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    ChildOf(row),
                ));
            }
            state.feed_root = Some(root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(id: u64, team: shared::map::Team) -> LiveScorePlayer {
        LiveScorePlayer {
            player_id: id,
            nickname: format!("Player{id}"),
            is_bot: false,
            bot_persona: None,
            avatar: Some("agnes".into()),
            team,
            hero_class: shared::HeroClass::Wildspark,
            kills: 0,
            deaths: 0,
            assists: 0,
            earned_gold: 0,
            level: 1,
            connected: true,
            respawn_remaining_ms: 0,
        }
    }

    #[test]
    fn opponent_name_keeps_the_theme_font_between_snapshots() {
        use crate::ui::theme::{UiTheme, apply_theme_font};
        use bevy::camera::{ComputedCameraValues, RenderTargetInfo};
        let mut app = App::new();
        let mut fonts = Assets::<Font>::default();
        let inter = fonts.add(Font::from_bytes(
            std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ui/Inter.ttf"),
            )
            .unwrap(),
        ));
        let mut opponent = player(2, shared::map::Team::Green);
        opponent.nickname = "Соль".into();
        app.insert_resource(UiTheme {
            font: inter.clone(),
            cjk_font: default(),
            families: vec![],
        })
        .init_resource::<TacticalHud>()
        .insert_resource(ClientSession::admitted_for_test())
        .insert_resource(GameStateSnapshot {
            your_id: 1,
            state: crate::net::GameState::Running,
            scoreboard: Some(LiveScoreboard {
                players: vec![opponent],
                ..default()
            }),
            ..default()
        })
        .init_resource::<MobileControls>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<ColorMaterial>>()
        .insert_resource(crate::sprite::PlayerVisualMode::Models3d)
        .add_systems(Startup, super::super::bars::setup_combat_visual_assets)
        .add_systems(
            PostUpdate,
            (
                super::super::bars::spawn_combat_bars_system,
                update_overhead,
                apply_theme_font,
            )
                .chain(),
        );
        app.world_mut().resource_mut::<MobileControls>().enabled = true;
        app.world_mut().spawn((
            MainCamera,
            GlobalTransform::default(),
            Camera {
                computed: ComputedCameraValues {
                    clip_from_view: Mat4::from_scale(Vec3::splat(0.1)),
                    target_info: Some(RenderTargetInfo {
                        physical_size: UVec2::new(852, 393),
                        scale_factor: 1.,
                    }),
                    ..default()
                },
                ..default()
            },
        ));
        app.world_mut().spawn((Player, Team::Blue));
        let enemy = app
            .world_mut()
            .spawn((Team::Green, NetworkPlayerId(2), CombatStats::default()))
            .id();
        for _ in 0..3 {
            app.update();
            let world = app.world();
            let [_, name, hp, mana, level] = world.resource::<TacticalHud>().plates[&enemy];
            assert_eq!(world.get::<Text>(name).unwrap().0, "Соль");
            assert_eq!(world.get::<Text>(level).unwrap().0, "1");
            assert_eq!(
                world.get::<TextFont>(name).unwrap().font,
                inter.clone().into()
            );
            assert_eq!(world.get::<BackgroundColor>(hp).unwrap().0, ENEMY_HP);
            assert_eq!(world.get::<BackgroundColor>(mana).unwrap().0, MANA);
        }
    }

    #[test]
    fn mobile_health_colors_follow_the_viewer_on_either_side() {
        for (us, them) in [(Team::Blue, Team::Green), (Team::Green, Team::Blue)] {
            assert_eq!(overhead_hp(true, us, Some(us)), SELF_HP);
            assert_eq!(overhead_hp(false, us, Some(us)), ALLY_HP);
            assert_eq!(overhead_hp(false, them, Some(us)), ENEMY_HP);
        }
        assert_ne!(ALLY_HP, ENEMY_HP);
        assert_ne!(ENEMY_HP, MANA);
        assert_ne!(SELF_HP, ALLY_HP);
    }

    #[test]
    fn clustered_heroes_keep_separate_names_and_clear_the_damage_lane() {
        let viewport = Vec2::new(852.0, 393.0);
        for anchor in [Vec2::new(501.0, 170.0), Vec2::new(12.0, 21.0)] {
            let mut hud = TacticalHud::default();
            let first = hud.place_plate(anchor, viewport);
            let second = hud.place_plate(anchor - Vec2::splat(3.0), viewport);
            let third = hud.place_plate(anchor - Vec2::splat(6.0), viewport);
            assert!(first.intersect(second).is_empty());
            assert!(first.intersect(third).is_empty());
            assert!(second.intersect(third).is_empty());
            let number = hud.avoid_overlays(Rect::from_center_size(
                first.center(),
                Vec2::new(36.0, 28.0),
            ));
            for plate in hud.occupied {
                assert!(plate.min.cmpge(Vec2::ZERO).all() && plate.max.cmple(viewport).all());
                assert!(plate.intersect(number).is_empty());
            }
        }
    }

    #[test]
    fn enemy_name_clears_the_selected_target_card() {
        let viewport = Vec2::new(852.0, 393.0);
        let mut hud = TacticalHud::default();
        let card = Rect::new(354.0, 4.0, 498.0, 44.0);
        hud.occupied.push(card);
        let plate = hud.place_plate(Vec2::new(426.0, 70.0), viewport);
        assert!(plate.min.y > card.max.y);
        assert_eq!(plate.center().x, 426.0);
    }

    #[test]
    fn phone_kill_feed_rows_fit_the_left_stack_without_clipping() {
        let mut mobile = MobileControls::default();
        for (viewport, expected_rows) in [
            (Vec2::new(844.0, 384.0), 2),
            (Vec2::new(693.0, 320.0), 1),
            (Vec2::new(568.0, 320.0), 1),
        ] {
            mobile.viewport = viewport;
            let feed = crate::hud_layout::phone_kill_feed_rect(viewport, mobile.safe);
            let rows = kill_feed_row_limit(true, feed.height());
            assert_eq!(rows, expected_rows);
            let row = kill_feed_row_node(true);
            let Val::Px(height) = row.height else {
                panic!("phone notice rows must have a bounded height");
            };
            assert_eq!(row.padding, UiRect::all(Val::Px(1.0)));
            assert_eq!(row.align_self, AlignSelf::FlexStart);
            assert_eq!(row.flex_shrink, 0.0);
            assert!(PHONE_FEED_PORTRAIT + 2.0 <= height);
            assert!(rows as f32 * height + (rows - 1) as f32 * PHONE_FEED_ROW_GAP <= feed.height());
        }
        let desktop = kill_feed_row_node(false);
        assert_eq!(desktop.height, Val::Auto);
        assert_eq!(desktop.align_self, AlignSelf::FlexEnd);
        assert_eq!(desktop.padding, UiRect::all(Val::Px(2.0)));
        assert_eq!(kill_feed_row_limit(false, 98.0), 3);
    }

    #[test]
    fn ipad_overhead_layout_keeps_hp_and_mana_visible_under_long_names() {
        use bevy::camera::{ComputedCameraValues, RenderTargetInfo};
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::image::ImagePlugin::default(),
            bevy::text::TextPlugin,
            bevy::transform::TransformPlugin,
            bevy::input::InputPlugin,
            bevy::ui::UiPlugin,
            bevy::camera::visibility::VisibilityPlugin,
            bevy::picking::PickingPlugin,
            bevy::picking::InteractionPlugin,
        ));
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>()
            .init_resource::<Assets<TextureAtlasLayout>>();
        let mut window = Window::default();
        window.resolution.set_scale_factor_override(Some(1.0));
        window.resolution.set(1180.0, 820.0);
        app.world_mut().spawn((window, bevy::window::PrimaryWindow));
        app.world_mut().spawn((
            Camera2d,
            Camera {
                computed: ComputedCameraValues {
                    target_info: Some(RenderTargetInfo {
                        physical_size: UVec2::new(1180, 820),
                        scale_factor: 1.0,
                    }),
                    ..default()
                },
                ..default()
            },
        ));
        let ids = spawn_overhead_plate(&mut app.world_mut().commands());
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(ids[1])
            .insert(Text::new("20  WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW"));
        app.finish();
        app.cleanup();
        for fraction in [1.0, 0.5, 0.0] {
            for id in [ids[2], ids[3]] {
                app.world_mut()
                    .entity_mut(id)
                    .insert(overhead_fill_node(fraction));
            }
            for _ in 0..4 {
                app.update();
            }
            let world = app.world();
            assert_eq!(
                world.get::<ComputedNode>(ids[0]).unwrap().size(),
                Vec2::new(104.0, 36.0)
            );
            assert_eq!(world.get::<ComputedNode>(ids[1]).unwrap().size().y, 14.0);
            for (id, height) in [(ids[2], 8.0), (ids[3], 4.0)] {
                let track = world.get::<ChildOf>(id).unwrap().parent();
                assert_eq!(
                    world.get::<ComputedNode>(track).unwrap().size(),
                    Vec2::new(100.0, height)
                );
                assert_eq!(
                    world.get::<ComputedNode>(id).unwrap().size(),
                    Vec2::new(100.0 * fraction, height)
                );
            }
        }
    }

    #[test]
    fn kills_are_global_identity_only_deduplicated_expire_and_reset() {
        let mut board = LiveScoreboard {
            elapsed_secs: 0,
            kills: vec![],
            players: vec![
                player(1, shared::map::Team::Blue),
                player(2, shared::map::Team::Green),
            ],
        };
        let mut feed = KillFeed::default();
        feed.ingest((1, 1), &board, 0.0);
        board.kills.push(shared::live_score::KillNotice {
            event_id: 5,
            killer_id: 1,
            victim_id: 2,
        });
        feed.ingest((1, 1), &board, 1.0);
        feed.ingest((1, 1), &board, 2.0);
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.entries[0].0.nickname, "Player1");
        assert_eq!(feed.entries[0].1.avatar.as_deref(), Some("agnes"));
        feed.ingest((1, 1), &board, 7.1);
        assert!(feed.entries.is_empty());
        board.kills.push(shared::live_score::KillNotice {
            event_id: 6,
            killer_id: 2,
            victim_id: 1,
        });
        feed.ingest((1, 1), &board, 8.0);
        assert_eq!(feed.entries.len(), 1);
        feed.ingest((1, 2), &board, 8.1);
        assert!(
            feed.entries.is_empty(),
            "new rounds do not replay retained notices"
        );
    }
}
