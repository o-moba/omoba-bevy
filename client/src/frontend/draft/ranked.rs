//! Ranked hero selection and final team loadout.
// i18n-strict

use bevy::{prelude::*, text::LineBreak};
use shared::{
    HeroClass,
    handheld::HandheldSelection,
    map::Team,
    prematch::{DraftPlayer, PrematchSnapshot, RankedDraftStage, Role},
};

use super::super::{collection, party_stage::PartyStage};
use super::{
    AppScreen, DraftAction, DraftClient, DraftRoot, DraftScrollMemory, SelectionClock,
    action_button, class_pick_taken, draft_pane, stage, widgets,
};
use crate::{
    i18n::{data, tr, trf},
    passport::AvatarCatalogueEntry,
    team::AvatarThumbnails,
    ui::{
        Pressable, TestId,
        backdrop::{Backdrop, ScreenRoots},
        kit_assets::CoverImage,
        living_background::{LivingBands, LivingScene},
        theme::{self, ButtonKind, Form},
        widgets::{self as kit, ButtonStyle, KitParts, KitSkin},
    },
};

const OPPONENT: Color = Color::srgb(0.91, 0.59, 0.53);

struct Layout {
    compact: bool,
    padding: f32,
    gap: f32,
    team_width: f32,
    center_width: f32,
    stage_height: f32,
}

impl Layout {
    fn for_window(window: &Window) -> Self {
        let compact = window.height() < 500.0;
        let padding = if compact { 12.0 } else { 28.0 };
        let gap = if compact { 8.0 } else { 14.0 };
        let available = (window.width() - 2.0 * padding - 2.0 * gap).max(1.0);
        let team_width = (available * 0.20).min(if compact { 146.0 } else { 226.0 });
        let center_width = (available - 2.0 * team_width).max(1.0);
        let header_height = if compact { 44.0 } else { 64.0 };
        let tray_height = if compact { 76.0 } else { 124.0 };
        let stage_height =
            (window.height() - 2.0 * padding - header_height - 44.0 - 3.0 * gap - tray_height)
                .max(1.0);
        Self {
            compact,
            padding,
            gap,
            team_width,
            center_width,
            stage_height,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn(
    commands: &mut Commands,
    roots: &ScreenRoots<DraftRoot>,
    draft: &PrematchSnapshot,
    local_id: u64,
    state: &DraftClient,
    thumbnails: &AvatarThumbnails,
    scroll: &DraftScrollMemory,
    catalogue: &[AvatarCatalogueEntry],
    studio_available: bool,
    window: &Window,
    party_stage: Option<&PartyStage>,
    assets: &AssetServer,
) {
    let Some(ranked_stage) = draft.ranked_stage.as_ref() else {
        return;
    };
    let layout = Layout::for_window(window);
    let active = match ranked_stage {
        RankedDraftStage::Picking { player_id } => Some(*player_id),
        _ => None,
    };
    let loadout = matches!(ranked_stage, RankedDraftStage::Loadout);
    let local = draft
        .players
        .iter()
        .find(|player| player.player_id == local_id);
    let local_team = local.map_or(Team::Green, |player| player.team);
    let your_turn = active == Some(local_id) && local.is_some_and(|player| !player.locked);
    let picked_class = state.choice.as_ref().map(|choice| choice.hero_class);
    let picked_taken = picked_class.is_some_and(|class| class_pick_taken(draft, local_id, class));
    let backdrop = Backdrop::Living(
        LivingScene::Arena,
        LivingBands {
            header: Some(102.0),
            footer: Some(74.0),
        },
        Form::of(layout.compact),
    );
    roots
        .rebuild(commands, DraftRoot, Some(backdrop))
        .insert((
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                right: Val::ZERO,
                top: Val::ZERO,
                bottom: Val::ZERO,
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(layout.padding)),
                row_gap: Val::Px(layout.gap),
                ..default()
            },
            BackgroundColor(theme::BACKDROP),
            ZIndex(theme::SCREEN_Z),
            DespawnOnExit(AppScreen::Draft),
            Name::new("DraftScreen"),
            TestId::new("RankedDraft"),
        ))
        .with_children(|root| {
            spawn_header(root, draft, active, loadout, your_turn, layout.compact);
            root.spawn(Node {
                flex_grow: 1.0,
                min_height: Val::ZERO,
                column_gap: Val::Px(layout.gap),
                ..default()
            })
            .with_children(|body| {
                spawn_team(
                    body, draft, local_id, local_team, active, true, thumbnails, &layout,
                );
                if loadout {
                    spawn_loadout(
                        body,
                        draft,
                        local,
                        state,
                        thumbnails,
                        catalogue,
                        studio_available,
                        scroll,
                        party_stage,
                        assets,
                        &layout,
                    );
                } else {
                    spawn_picker(
                        body, draft, local_id, state, thumbnails, scroll, your_turn, &layout,
                    );
                }
                let opponent_team = if local_team == Team::Green {
                    Team::Blue
                } else {
                    Team::Green
                };
                spawn_team(
                    body,
                    draft,
                    local_id,
                    opponent_team,
                    active,
                    false,
                    thumbnails,
                    &layout,
                );
            });
            spawn_footer(
                root,
                state,
                loadout,
                your_turn,
                picked_taken,
                picked_class.is_some(),
            );
        });
}

fn spawn_header(
    root: &mut ChildSpawnerCommands,
    draft: &PrematchSnapshot,
    active: Option<u64>,
    loadout: bool,
    your_turn: bool,
    compact: bool,
) {
    root.spawn(Node {
        height: Val::Px(if compact { 44.0 } else { 64.0 }),
        flex_shrink: 0.0,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        column_gap: Val::Px(12.0),
        ..default()
    })
    .with_children(|bar| {
        bar.spawn(Node {
            flex_direction: FlexDirection::Column,
            min_width: Val::ZERO,
            ..default()
        })
        .with_children(|heading| {
            heading.spawn(widgets::heading(
                tr(if loadout {
                    "draft.ranked.loadout"
                } else {
                    "draft.ranked.title"
                }),
                if compact { 19.0 } else { 31.0 },
            ));
            if !compact {
                heading.spawn(widgets::label(
                    tr(if loadout {
                        "draft.ranked.loadout_hint"
                    } else {
                        "draft.ranked.subtitle"
                    }),
                    12.0,
                    theme::MUTED,
                ));
            }
        });
        bar.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            width: Val::Px(if compact { 168.0 } else { 244.0 }),
            margin: UiRect::left(Val::Px(if compact { -84.0 } else { -122.0 })),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            min_width: Val::ZERO,
            ..default()
        })
        .with_children(|turn| {
            if !loadout {
                let label = if your_turn {
                    tr("draft.ranked.your_turn").to_owned()
                } else if let Some(player) =
                    draft.players.iter().find(|p| Some(p.player_id) == active)
                {
                    trf("draft.ranked.active_turn", &[("player", &player.nickname)])
                } else {
                    String::new()
                };
                if !label.is_empty() {
                    turn.spawn((
                        widgets::label(label, if compact { 11.0 } else { 14.0 }, theme::IVORY),
                        Node {
                            width: Val::Percent(100.0),
                            min_width: Val::ZERO,
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        TextLayout::justify(Justify::Center).with_linebreak(LineBreak::NoWrap),
                        widgets::FittedLabel,
                        TestId::new("RankedTurnLabel"),
                    ));
                }
            }
            turn.spawn((
                widgets::label("", if compact { 17.0 } else { 24.0 }, theme::GOLD),
                SelectionClock,
                TextLayout::justify(Justify::Center).with_linebreak(LineBreak::NoWrap),
                Name::new("DraftSelectionClock"),
                TestId::new("DraftSelectionClock"),
            ));
        });
        action_button(
            bar,
            tr("common.cancel"),
            DraftAction::Leave,
            "DraftCancel",
            86.0,
            false,
            false,
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn spawn_team(
    body: &mut ChildSpawnerCommands,
    draft: &PrematchSnapshot,
    local_id: u64,
    team: Team,
    active: Option<u64>,
    allies: bool,
    thumbnails: &AvatarThumbnails,
    layout: &Layout,
) {
    let id = if allies {
        "RankedAlliedTeam"
    } else {
        "RankedEnemyTeam"
    };
    let accent = if allies { theme::JADE } else { OPPONENT };
    body.spawn((
        Node {
            width: Val::Px(layout.team_width),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            min_height: Val::ZERO,
            row_gap: Val::Px(if layout.compact { 4.0 } else { 7.0 }),
            ..default()
        },
        Name::new(id),
        TestId::new(id),
    ))
    .with_children(|column| {
        column.spawn(widgets::label(
            tr(if allies {
                "draft.your_team"
            } else {
                "draft.ranked.enemy_team"
            }),
            if layout.compact { 10.0 } else { 13.0 },
            accent,
        ));
        // Snapshots are emitted in the same stable server seat order.
        let mut players = draft.players.iter().filter(|player| player.team == team);
        for seat in 1..=shared::party::MAX_PARTY_SIZE {
            spawn_seat(
                column,
                players.next(),
                seat,
                local_id,
                active,
                thumbnails,
                accent,
                layout.compact,
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn spawn_seat(
    parent: &mut ChildSpawnerCommands,
    player: Option<&DraftPlayer>,
    seat: usize,
    local_id: u64,
    active: Option<u64>,
    thumbnails: &AvatarThumbnails,
    accent: Color,
    compact: bool,
) {
    let mine = player.is_some_and(|p| p.player_id == local_id);
    let picking = player.is_some_and(|p| Some(p.player_id) == active);
    let confirmed = player.filter(|p| p.locked);
    let edge = if picking {
        theme::GOLD
    } else if mine {
        accent
    } else {
        theme::PANEL_EDGE
    };
    let row_height = if compact { 41.0 } else { 70.0 };
    let portrait_size = if compact { 31.0 } else { 52.0 };
    let identity = player.map_or_else(
        || trf("draft.ranked.seat", &[("seat", &seat)]),
        |player| {
            format!(
                "{}{}",
                player.nickname,
                if mine { tr("draft.roster.you") } else { "" }
            )
        },
    );
    let hero = confirmed.map_or_else(
        || {
            tr(if picking {
                "draft.roster.picking"
            } else {
                "draft.ranked.waiting"
            })
        },
        |player| data::hero_name(player.hero_class),
    );
    let name = player.map_or_else(
        || format!("RankedEmptySeat-{seat}"),
        |p| format!("RankedSeat-{}", p.player_id),
    );
    let test_id = if picking {
        "RankedActivePick".into()
    } else {
        name.clone()
    };
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(row_height),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                column_gap: Val::Px(if compact { 5.0 } else { 8.0 }),
                padding: UiRect::all(Val::Px(if compact { 3.0 } else { 6.0 })),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(if picking || mine {
                theme::TILE_SELECTED
            } else {
                theme::PANEL_OPAQUE
            }),
            BorderColor::all(edge),
            Name::new(name),
            TestId::new(test_id),
        ))
        .with_children(|row| {
            let portrait = confirmed.and_then(|player| {
                player
                    .avatar
                    .as_ref()
                    .and_then(|slug| thumbnails.0.get(slug))
                    .or_else(|| thumbnails.0.get(player.hero_class.default_avatar_slug()))
            });
            let portrait_node = Node {
                width: Val::Px(portrait_size),
                height: Val::Px(portrait_size),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            };
            if let Some(image) = portrait {
                row.spawn((
                    portrait_node,
                    ImageNode::new(image.clone()),
                    CoverImage { anchor_y: 0.3 },
                ));
            } else {
                row.spawn((portrait_node, BackgroundColor(theme::TILE)))
                    .with_child(widgets::label(
                        seat.to_string(),
                        if compact { 10.0 } else { 14.0 },
                        theme::MUTED,
                    ));
            }
            row.spawn(Node {
                flex_grow: 1.0,
                min_width: Val::ZERO,
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|plate| {
                plate.spawn((
                    widgets::label(identity, if compact { 11.0 } else { 14.0 }, theme::IVORY),
                    TextLayout::justify(Justify::Left).with_linebreak(LineBreak::NoWrap),
                    widgets::FittedLabel,
                ));
                plate.spawn((
                    widgets::label(
                        hero,
                        if compact { 10.0 } else { 13.0 },
                        if picking {
                            theme::GOLD
                        } else if confirmed.is_some() {
                            accent
                        } else {
                            theme::MUTED
                        },
                    ),
                    TextLayout::justify(Justify::Left).with_linebreak(LineBreak::NoWrap),
                    widgets::FittedLabel,
                ));
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn spawn_picker(
    body: &mut ChildSpawnerCommands,
    draft: &PrematchSnapshot,
    local_id: u64,
    state: &DraftClient,
    thumbnails: &AvatarThumbnails,
    scroll: &DraftScrollMemory,
    your_turn: bool,
    layout: &Layout,
) {
    let selected = state.choice.as_ref().map(|c| c.hero_class);
    let gap = if layout.compact { 5.0 } else { 8.0 };
    let heroes: Vec<_> = HeroClass::ALL
        .into_iter()
        .filter(|hero| {
            state
                .role_filter
                .is_none_or(|role| hero.primary_role() == role)
        })
        .collect();
    let grid = crate::ui::portrait_grid::PortraitGrid::new(
        layout.center_width - 22.,
        gap,
        76.,
        heroes.len(),
        if layout.center_width >= 520. { 6 } else { 4 },
    );
    let pane = state
        .role_filter
        .and_then(|filter| Role::ALL.iter().position(|role| *role == filter))
        .map_or(8, |index| 9 + index as u8);
    body.spawn((
        Node {
            flex_grow: 1.0,
            min_width: Val::ZERO,
            min_height: Val::ZERO,
            padding: UiRect::all(Val::Px(10.0)),
            row_gap: Val::Px(gap),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(10.0)),
            ..default()
        },
        BackgroundColor(theme::PANEL_OPAQUE),
        BorderColor::all(theme::PANEL_EDGE),
        Name::new("RankedHeroPicker"),
    ))
    .with_children(|picker| {
        picker
            .spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(gap),
                row_gap: Val::Px(gap),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|filters| {
                for role in std::iter::once(None).chain(Role::ALL.into_iter().map(Some)) {
                    let id = match role {
                        Some(role) => format!("RankedRole-{}", role.label()),
                        None => "RankedRole-All".to_owned(),
                    };
                    let label = match role {
                        None => tr("team.practice.all"),
                        Some(Role::Carry) => tr("team.practice.adc"),
                        Some(role) => data::role(role),
                    };
                    let width = ((layout.center_width - 24.0 - 5.0 * gap) / 6.0).clamp(56.0, 108.0);
                    action_button(
                        filters,
                        label,
                        DraftAction::Filter(role),
                        &id,
                        width,
                        false,
                        state.role_filter == role,
                    );
                }
            });
        picker
            .spawn((
                Node {
                    flex_grow: 1.0,
                    min_height: Val::ZERO,
                    flex_wrap: FlexWrap::Wrap,
                    align_content: AlignContent::FlexStart,
                    overflow: Overflow::scroll_y(),
                    column_gap: Val::Px(gap),
                    row_gap: Val::Px(gap),
                    ..default()
                },
                ScrollPosition(Vec2::new(
                    0.0,
                    scroll.0.get(&pane).copied().unwrap_or_default(),
                )),
                draft_pane(pane),
                Name::new("RankedHeroPortraits"),
                TestId::new("RankedHeroPortraits"),
            ))
            .with_children(|cards| {
                for (index, class) in heroes.into_iter().enumerate() {
                    let taken = class_pick_taken(draft, local_id, class);
                    hero_portrait(
                        cards,
                        class,
                        thumbnails,
                        grid.basis(index),
                        if layout.compact { 78. } else { 126. },
                        selected == Some(class),
                        !your_turn || state.pending.is_some() || taken,
                        taken,
                    );
                }
            });
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn hero_portrait(
    parent: &mut ChildSpawnerCommands,
    class: HeroClass,
    thumbnails: &AvatarThumbnails,
    width: f32,
    height: f32,
    selected: bool,
    disabled: bool,
    taken: bool,
) {
    spawn_portrait(
        parent,
        Portrait {
            title: data::hero_name(class),
            id: format!("DraftClass-{}", class.id()),
            action: DraftAction::Class(class),
            image: thumbnails.0.get(class.default_avatar_slug()),
            width,
            height,
        },
        selected,
        disabled,
        taken,
    );
}

struct Portrait<'a> {
    title: &'a str,
    id: String,
    action: DraftAction,
    image: Option<&'a Handle<Image>>,
    width: f32,
    height: f32,
}

fn spawn_portrait(
    parent: &mut ChildSpawnerCommands,
    portrait: Portrait<'_>,
    selected: bool,
    disabled: bool,
    taken: bool,
) {
    let accessible = if taken {
        trf("draft.class_taken", &[("hero", &portrait.title)])
    } else {
        portrait.title.to_owned()
    };
    parent
        .spawn((
            kit::button_bundle(
                Node {
                    width: Val::Px(portrait.width),
                    min_width: Val::ZERO,
                    flex_grow: 1.,
                    height: Val::Px(portrait.height),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip(),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                ButtonKind::Tile,
                portrait.action,
                TestId::new(portrait.id),
            ),
            KitSkin::Native,
            KitParts::default(),
            AccessibleLabel(accessible),
            Pressable {
                disabled,
                ..default()
            },
        ))
        .insert(ButtonStyle {
            kind: ButtonKind::Tile,
            selected,
        })
        .with_children(|card| {
            let art = Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: Val::ZERO,
                ..default()
            };
            if let Some(image) = portrait.image {
                let mut image = ImageNode::new(image.clone());
                if taken {
                    image.color = Color::srgb(0.48, 0.50, 0.51);
                }
                card.spawn((art, image, CoverImage { anchor_y: 0.34 }, Pickable::IGNORE));
            } else {
                card.spawn((art, BackgroundColor(theme::BACKDROP), Pickable::IGNORE));
            }
            if selected && !taken {
                crate::team::practice_picker::selection_mark(card, true);
            }
            if taken {
                card.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::ZERO,
                        top: Val::ZERO,
                        padding: UiRect::horizontal(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(theme::BACKDROP),
                    widgets::label(tr("draft.ranked.taken"), 10.0, OPPONENT),
                    Pickable::IGNORE,
                ));
            }
            card.spawn(Node {
                height: Val::Px(if portrait.height > 95.0 { 29.0 } else { 22.0 }),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                overflow: Overflow::clip(),
                ..default()
            })
            .with_child((
                Node {
                    width: Val::Percent(100.0),
                    min_width: Val::ZERO,
                    ..default()
                },
                widgets::label(
                    portrait.title,
                    if portrait.height > 95.0 { 13.0 } else { 11.0 },
                    theme::IVORY,
                ),
                TextLayout::justify(Justify::Center).with_linebreak(LineBreak::NoWrap),
                Pickable::IGNORE,
                widgets::FittedLabel,
                Name::new("RankedPortraitCaption"),
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn spawn_loadout(
    body: &mut ChildSpawnerCommands,
    draft: &PrematchSnapshot,
    local: Option<&DraftPlayer>,
    state: &DraftClient,
    thumbnails: &AvatarThumbnails,
    catalogue: &[AvatarCatalogueEntry],
    studio_available: bool,
    scroll: &DraftScrollMemory,
    party_stage: Option<&PartyStage>,
    assets: &AssetServer,
    layout: &Layout,
) {
    body.spawn((
        Node {
            flex_grow: 1.0,
            min_width: Val::ZERO,
            min_height: Val::ZERO,
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(layout.gap),
            ..default()
        },
        Name::new("RankedLoadout"),
    ))
    .with_children(|loadout| {
        let Some(local) = local else { return };
        stage::spawn_team_stage(
            loadout,
            draft,
            local.player_id,
            party_stage,
            assets,
            layout.center_width,
            layout.stage_height,
            false,
            layout.compact,
        );
        loadout
            .spawn((
                Node {
                    flex_grow: 1.0,
                    min_height: Val::ZERO,
                    column_gap: Val::Px(layout.gap),
                    ..default()
                },
                Name::new("RankedLoadoutOptions"),
            ))
            .with_children(|options| {
                spawn_skins(
                    options,
                    local,
                    state,
                    thumbnails,
                    catalogue,
                    studio_available,
                    scroll,
                    layout.compact,
                );
                spawn_weapons(options, local, state, scroll, layout.compact);
            });
    });
}

fn loadout_panel(available_height: f32) -> Node {
    Node {
        flex_basis: Val::Px(0.0),
        flex_grow: 1.0,
        min_width: Val::ZERO,
        min_height: Val::Px(available_height),
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(6.0)),
        row_gap: Val::Px(4.0),
        border: UiRect::all(Val::Px(1.0)),
        border_radius: BorderRadius::all(Val::Px(8.0)),
        ..default()
    }
}

fn loadout_choices(pane: u8, scroll: &DraftScrollMemory) -> impl Bundle {
    (
        Node {
            flex_grow: 1.0,
            min_height: Val::ZERO,
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::FlexStart,
            overflow: Overflow::scroll_y(),
            column_gap: Val::Px(4.0),
            row_gap: Val::Px(4.0),
            ..default()
        },
        ScrollPosition(Vec2::new(
            0.0,
            scroll.0.get(&pane).copied().unwrap_or_default(),
        )),
        draft_pane(pane),
    )
}

#[allow(clippy::too_many_arguments)]
fn spawn_skins(
    parent: &mut ChildSpawnerCommands,
    local: &DraftPlayer,
    state: &DraftClient,
    thumbnails: &AvatarThumbnails,
    catalogue: &[AvatarCatalogueEntry],
    studio_available: bool,
    scroll: &DraftScrollMemory,
    compact: bool,
) {
    let fallback = local.hero_class.default_avatar_slug();
    let selected = state
        .choice
        .as_ref()
        .and_then(|choice| choice.avatar.as_deref())
        .or(local.avatar.as_deref())
        .unwrap_or(fallback);
    let choices = crate::team::eligible_skins(
        local.hero_class,
        studio_available,
        catalogue.iter().map(|entry| entry.avatar.slug.as_str()),
        |slug| crate::team::combat_avatar_available(local.hero_class, slug),
    );
    let current_skin = super::avatar_name(Some(selected));
    parent
        .spawn((
            loadout_panel(if compact { 76.0 } else { 105.0 }),
            BackgroundColor(theme::PANEL_OPAQUE),
            BorderColor::all(theme::PANEL_EDGE),
            Name::new("RankedSkinPanel"),
        ))
        .with_children(|skins| {
            if choices.len() == 1 && selected == fallback {
                skins
                    .spawn((
                        Node {
                            align_items: AlignItems::Center,
                            flex_grow: 1.,
                            column_gap: Val::Px(8.),
                            ..default()
                        },
                        TestId::new(format!("DraftAvatar-{fallback}")),
                        Name::new("RankedSelectedSkin"),
                    ))
                    .with_children(|row| {
                        if let Some(image) = thumbnails.0.get(fallback) {
                            row.spawn((
                                Node {
                                    width: Val::Px(52.),
                                    height: Val::Px(52.),
                                    flex_shrink: 0.,
                                    ..default()
                                },
                                ImageNode::new(image.clone()),
                                CoverImage { anchor_y: 0.34 },
                                Pickable::IGNORE,
                            ));
                        }
                        row.spawn((
                            widgets::label(&current_skin, 13., theme::GOLD),
                            Node {
                                flex_basis: Val::ZERO,
                                flex_grow: 1.,
                                min_width: Val::ZERO,
                                ..default()
                            },
                            widgets::FittedLabel,
                            TextLayout::justify(Justify::Left).with_linebreak(LineBreak::NoWrap),
                        ));
                    });
                return;
            }
            skins.spawn((
                widgets::label(
                    trf("draft.ranked.skin", &[("skin", &current_skin)]),
                    12.0,
                    theme::GOLD,
                ),
                TextLayout::justify(Justify::Left).with_linebreak(LineBreak::NoWrap),
                widgets::FittedLabel,
                Name::new("RankedSelectedSkin"),
            ));
            skins
                .spawn(loadout_choices(14, scroll))
                .with_children(|buttons| {
                    for slug in choices {
                        let name = super::avatar_name(Some(slug));
                        spawn_portrait(
                            buttons,
                            Portrait {
                                title: &name,
                                id: format!("DraftAvatar-{slug}"),
                                action: DraftAction::Avatar(slug.to_owned()),
                                image: thumbnails.0.get(slug),
                                width: if compact { 94.0 } else { 116.0 },
                                height: if compact { 48.0 } else { 76.0 },
                            },
                            slug == selected,
                            false,
                            false,
                        );
                    }
                });
        });
}

fn spawn_weapons(
    parent: &mut ChildSpawnerCommands,
    local: &DraftPlayer,
    state: &DraftClient,
    scroll: &DraftScrollMemory,
    compact: bool,
) {
    let selected = state
        .choice
        .as_ref()
        .map(|choice| &choice.handheld)
        .unwrap_or(&local.handheld);
    parent
        .spawn((
            loadout_panel(if compact { 76.0 } else { 105.0 }),
            BackgroundColor(theme::PANEL_OPAQUE),
            BorderColor::all(theme::PANEL_EDGE),
            Name::new("RankedWeaponPanel"),
        ))
        .with_children(|weapons| {
            weapons.spawn(widgets::label(tr("collection.weapons"), 12.0, theme::GOLD));
            if let Some(status) = collection::handheld_status(selected) {
                weapons.spawn((
                    widgets::label(status, 11.0, theme::GOLD),
                    Name::new("DraftWeaponStatus"),
                ));
            }
            let choices = collection::handheld_choices(local.hero_class);
            if let Some(item) = choices.iter().find(|item| &item.value == selected)
                && let Some(credit) = item.credit.as_deref()
            {
                weapons.spawn((
                    widgets::label(credit, 10.0, theme::MUTED),
                    TextLayout::justify(Justify::Left).with_linebreak(LineBreak::NoWrap),
                    widgets::FittedLabel,
                    Name::new("DraftWeaponCredit"),
                ));
            }
            weapons
                .spawn(loadout_choices(15, scroll))
                .with_children(|options| {
                    for item in choices.into_iter().filter(|item| match &item.value {
                        HandheldSelection::Item(id) => omoba_passport::weapon_store::eligible(id),
                        value => value.allowed_in_match(),
                    }) {
                        action_button(
                            options,
                            &item.name,
                            DraftAction::Handheld(item.value.clone()),
                            &format!("Draft-{}", item.id), // i18n-allow: stable ECS/test identity
                            if compact { 108.0 } else { 138.0 },
                            false,
                            *selected == item.value,
                        );
                    }
                });
        });
}

fn spawn_footer(
    parent: &mut ChildSpawnerCommands,
    state: &DraftClient,
    loadout: bool,
    your_turn: bool,
    taken: bool,
    has_choice: bool,
) {
    parent
        .spawn(Node {
            height: Val::Px(44.0),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|footer| {
            let text = state.notice.as_deref().unwrap_or_else(|| {
                if taken && your_turn {
                    tr("draft.error.hero_taken_ranked")
                } else if loadout && state.pending.is_some() {
                    tr("draft.button.syncing")
                } else if loadout {
                    tr("team.gallery.temporary")
                } else {
                    ""
                }
            });
            footer.spawn((
                widgets::label(text, 12.0, theme::GOLD),
                Node {
                    flex_grow: 1.0,
                    min_width: Val::ZERO,
                    ..default()
                },
                Name::new("DraftNotice"),
            ));
            if loadout {
                super::face_controls(footer, state);
            } else {
                let button = action_button(
                    footer,
                    tr(if state.pending.is_some() || state.desired_lock.is_some() {
                        "draft.button.syncing"
                    } else {
                        "draft.button.lock_in"
                    }),
                    DraftAction::Lock,
                    "DraftLock",
                    144.0,
                    your_turn,
                    false,
                );
                footer.commands().entity(button).insert(Pressable {
                    disabled: !your_turn
                        || taken
                        || !has_choice
                        || state.pending.is_some()
                        || state.desired_lock.is_some(),
                    ..default()
                });
            }
        });
}
