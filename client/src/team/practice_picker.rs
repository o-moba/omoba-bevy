//! Hero gallery for favorites, practice and direct entry.
// i18n-strict

use super::{
    AvatarThumbnails, HeroSelectAction, HeroSelectBackButton, HeroSelectNotice,
    PracticePickerState, Team, TeamSelectRoot, TeamSelection, class_keys,
};
use bevy::{prelude::*, text::LineBreak, window::PrimaryWindow};
use shared::{HeroClass, prematch::Role};

use crate::frontend::AppScreen;
use crate::frontend::preview::{InteractivePreview, MousePreviewOnly};
use crate::i18n::{Locale, Localized, data, locale_changed, tr};
use crate::mobile_controls::MobileControls;
use crate::ui::kit_assets::{Background, CoverImage, Icon, KitImage};
use crate::ui::living_background::{self, LivingBands, LivingScene};
use crate::ui::theme::{self, ButtonKind, Form, TextStyle};
use crate::ui::tokens::TextRole;
use crate::ui::widgets::{self, ButtonSize, ButtonStyle, KitParts, KitSkin};
use crate::ui::{FocusEntry, Pressable, ScrollArea, TestId};

const PREVIEW_ASPECT: f32 = 460.0 / 620.0;
const HEADER_HEIGHT: f32 = 60.0;
const START_HEIGHT: f32 = 54.0;
const COMPACT_START_WIDTH: f32 = 190.0;
const CARD_WIDTH: f32 = 106.0;
const PHONE_CARD_WIDTH: f32 = 102.0;
const PHONE_CARD_HEIGHT: f32 = 92.0;

#[derive(Component)]
pub(super) struct PracticeRoster;
#[derive(Component)]
pub(super) struct PracticeHeroCard(HeroClass);
#[derive(Component)]
pub(super) struct SelectedMark(HeroClass);

pub(crate) fn selection_mark(card: &mut ChildSpawnerCommands, selected: bool) -> Entity {
    card.spawn((
        Node {
            display: if selected {
                Display::Flex
            } else {
                Display::None
            },
            position_type: PositionType::Absolute,
            top: Val::Px(2.),
            right: Val::Px(2.),
            padding: UiRect::all(Val::Px(2.)),
            border_radius: BorderRadius::all(Val::Px(10.)),
            ..default()
        },
        ZIndex(1),
        BackgroundColor(theme::PANEL_OPAQUE),
        Pickable::IGNORE,
    ))
    .with_child(widgets::icon_node(Icon::NavCheck, 14., theme::JADE))
    .id()
}

/// Reveal the initial favorite once, and again when a filter is cleared.
/// Subsequent frames must respect the player's manual scrolling.
pub(super) fn reveal_pick(
    state: Res<PracticePickerState>,
    selection: Res<TeamSelection>,
    mut last: Local<Option<(Entity, Option<Role>)>>,
    mut area: Query<
        (
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            &mut ScrollPosition,
        ),
        With<PracticeRoster>,
    >,
    cards: Query<(&PracticeHeroCard, &ComputedNode, &UiGlobalTransform)>,
) {
    use crate::ui::focus::{node_rect, reveal_delta};
    let Ok((id, node, transform, mut scroll)) = area.single_mut() else {
        return;
    };
    if *last == Some((id, state.filter)) || node.size().y <= 0. {
        return;
    }
    let class = state.favorite.unwrap_or(selection.hero_class);
    if let Some((_, target, pos)) = cards.iter().find(|(hero, _, _)| hero.0 == class) {
        if target.size().y > 0. {
            let delta = reveal_delta(
                node_rect(node, transform),
                node_rect(target, pos),
                node.inverse_scale_factor(),
            );
            scroll.y = (scroll.y + delta).clamp(0., crate::ui::scroll::max_offset(node));
        }
        *last = Some((id, state.filter));
    }
}
#[derive(Component)]
pub(super) struct PracticeRoleTab(Option<Role>);
#[derive(Component)]
pub(super) struct PracticeSkinControl;

/// The swipe hit area is the actual model image. The roster and the skin
/// buttons handle their own input independently.
#[derive(Component)]
pub(super) struct PracticePreview;

#[derive(Component)]
pub(super) enum PracticeLabel {
    Hero,
    Role,
    Skin,
    Details,
}

#[derive(Component)]
pub(super) enum PracticeLayoutTarget {
    Root,
    Body,
    Stage,
    StageHeading,
    Preview,
    SkinRow,
    Notice,
    Start,
}

#[derive(Clone, Copy)]
struct PracticeLayout {
    padding: UiRect,
    gap: f32,
    stage_width: f32,
    stage_footer: f32,
    stage_heading_height: f32,
    skin_row_height: f32,
    preview_height: f32,
    compact: bool,
}

impl PracticeLayout {
    fn new(size: Vec2, compact: bool, safe: [f32; 4]) -> Self {
        let outer = if compact { 12.0 } else { 28.0 };
        let gap = if compact { 12.0 } else { 20.0 };
        let [left, right, top, bottom] = safe;
        let available = size.x - left - right - 2.0 * outer;
        let centering = ((available - 1456.0) / 2.0).max(0.0);
        let padding = UiRect {
            left: Val::Px(left + outer + centering),
            right: Val::Px(right + outer + centering),
            top: Val::Px(top + outer),
            bottom: Val::Px(bottom + outer),
        };
        let stage_share = if compact { 0.38 } else { 0.41 };
        let stage_width = ((available.min(1456.0) - gap) * stage_share).max(1.0);
        let body_height = size.y - top - bottom - 2.0 * outer - HEADER_HEIGHT - gap;
        let stage_footer = if compact { 0.0 } else { START_HEIGHT + 8.0 };
        let stage_heading_height = if compact { 42.0 } else { 68.0 };
        let skin_row_height = if compact { 52.0 } else { 64.0 };
        let preview_height =
            (body_height - stage_heading_height - skin_row_height - stage_footer - 2.0) // preview frame border
                .min((stage_width - 2.0) / PREVIEW_ASPECT)
                .max(1.0);
        Self {
            padding,
            gap,
            stage_width,
            stage_footer,
            stage_heading_height,
            skin_row_height,
            preview_height,
            compact,
        }
    }

    fn start_position(self) -> (Val, Val, Val) {
        if self.compact {
            (self.padding.top, Val::Auto, Val::Px(COMPACT_START_WIDTH))
        } else {
            (Val::Auto, self.padding.bottom, Val::Px(self.stage_width))
        }
    }
}

pub(super) fn spawn(
    commands: &mut Commands,
    initial: HeroClass,
    thumbnails: &AvatarThumbnails,
    preview_image: Handle<Image>,
    compact: bool,
    labels: (&'static str, &'static str),
    favorite: Option<HeroClass>,
) {
    let layout = PracticeLayout::new(Vec2::new(1280.0, 720.0), compact, [0.0; 4]);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                right: Val::ZERO,
                top: Val::ZERO,
                bottom: Val::ZERO,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(layout.gap),
                padding: layout.padding,
                ..default()
            },
            BackgroundColor(theme::BACKDROP),
            ZIndex(theme::SCREEN_Z),
            bevy::state::state_scoped::DespawnOnExit(AppScreen::HeroSelect),
            TeamSelectRoot,
            PracticeLayoutTarget::Root,
            TestId::new("PracticePickerRoot"),
        ))
        .with_children(|root| {
            living_background::spawn(
                root,
                LivingScene::Arena,
                LivingBands {
                    header: Some(96.0),
                    footer: None,
                },
                Form::of(compact),
            );
            spawn_header(root, compact, labels.0);
            root.spawn((
                Node {
                    flex_grow: 1.0,
                    min_height: Val::ZERO,
                    column_gap: Val::Px(layout.gap),
                    ..default()
                },
                PracticeLayoutTarget::Body,
                Name::new("PracticePickerBody"),
            ))
            .with_children(|body| {
                spawn_roster(body, initial, thumbnails, compact, favorite);
                spawn_stage(body, initial, preview_image, layout, compact);
            });
            spawn_start(root, layout, compact, labels.1);
        });
}

fn spawn_header(root: &mut ChildSpawnerCommands, compact: bool, title: &'static str) {
    root.spawn(Node {
        height: Val::Px(HEADER_HEIGHT),
        flex_shrink: 0.0,
        column_gap: Val::Px(16.0),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|header| {
        let back = widgets::spawn_button(
            header,
            widgets::button_node(
                ButtonSize::Regular,
                ButtonKind::Secondary,
                Form::of(compact),
            ),
            Localized::new("team.back"),
            TextStyle::new(TextRole::Button),
            ButtonKind::Secondary,
            Some(Icon::NavChevronLeft),
            HeroSelectAction::Back,
            TestId::new("HeroSelectBack"),
            (),
        );
        header.commands().entity(back).insert(HeroSelectBackButton);
        header
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|heading| {
                heading.spawn((
                    Localized::new(title).into_text(),
                    theme::role_text(TextRole::Caption),
                    TextColor(theme::GOLD),
                ));
                heading.spawn((
                    Localized::new("team.title").into_text(),
                    theme::role_text(TextRole::Title),
                    TextColor(theme::IVORY),
                ));
            });
    });
}

fn spawn_roster(
    body: &mut ChildSpawnerCommands,
    initial: HeroClass,
    thumbnails: &AvatarThumbnails,
    compact: bool,
    favorite: Option<HeroClass>,
) {
    body.spawn(Node {
        flex_direction: FlexDirection::Column,
        flex_grow: 1.0,
        min_width: Val::ZERO,
        row_gap: Val::Px(10.0),
        ..default()
    })
    .with_children(|picker| {
        picker
            .spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                flex_shrink: 0.0,
                column_gap: Val::Px(6.0),
                row_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|roles| {
                for role in std::iter::once(None).chain(Role::ALL.into_iter().map(Some)) {
                    let id = match role {
                        Some(role) => format!("PracticeRole-{}", role.label()),
                        None => "PracticeRole-All".to_owned(),
                    };
                    let filter = widgets::compact_screen_tile(
                        roles,
                        Localized::new(role_key(role)),
                        role.is_none(),
                        HeroSelectAction::PracticeFilter(role),
                        id,
                        true,
                    );
                    let mut commands = roles.commands();
                    let mut button = commands.entity(filter);
                    button.insert(PracticeRoleTab(role));
                    if compact {
                        // Fit localized labels by content while retaining a full touch target.
                        button.insert(Node {
                            height: Val::Px(theme::metric::TOUCH_MIN),
                            min_width: Val::Px(theme::metric::TOUCH_MIN),
                            flex_grow: 1.0,
                            padding: UiRect::horizontal(Val::Px(5.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        });
                    }
                }
            });
        picker
            .spawn((
                Node {
                    flex_grow: 1.0,
                    min_height: Val::ZERO,
                    flex_wrap: FlexWrap::Wrap,
                    align_content: AlignContent::FlexStart,
                    align_items: AlignItems::FlexStart,
                    overflow: Overflow::scroll_y(),
                    column_gap: Val::Px(8.0),
                    row_gap: Val::Px(8.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(theme::PANEL),
                BorderColor::all(theme::EDGE),
                ScrollArea::wheel(56.0)
                    .page_keys(200.0)
                    .hover_only()
                    .touch_drag(crate::ui::gesture::TAP_SLOP),
                PracticeRoster,
                TestId::new("PracticeRoster"),
            ))
            .with_children(|roster| {
                for class in HeroClass::ALL {
                    spawn_card(
                        roster,
                        class,
                        initial == class,
                        favorite == Some(class),
                        thumbnails.0.get(class.default_avatar_slug()).cloned(),
                        compact,
                    );
                }
            });
    });
}

fn spawn_card(
    roster: &mut ChildSpawnerCommands,
    class: HeroClass,
    selected: bool,
    favorite: bool,
    portrait: Option<Handle<Image>>,
    compact: bool,
) {
    roster
        .spawn((
            widgets::button_bundle(
                Node {
                    width: Val::Px(if compact {
                        PHONE_CARD_WIDTH
                    } else {
                        CARD_WIDTH
                    }),
                    height: Val::Px(if compact { PHONE_CARD_HEIGHT } else { 126.0 }),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip(),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(9.0)),
                    ..default()
                },
                ButtonKind::Tile,
                HeroSelectAction::Class(class),
                TestId::new(format!("ClassButton-{}", class.id())),
            ),
            KitSkin::Native,
            KitParts::default(),
            FocusEntry::Preserve,
            PracticeHeroCard(class),
            AccessibleLabel(data::hero_name(class).into()),
        ))
        .insert(ButtonStyle {
            kind: ButtonKind::Tile,
            selected,
        })
        .with_children(|card| {
            let mark = selection_mark(card, selected);
            card.commands().entity(mark).insert(SelectedMark(class));
            if favorite {
                card.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(2.),
                        left: Val::Px(2.),
                        padding: UiRect::all(Val::Px(2.)),
                        ..default()
                    },
                    ZIndex(1),
                    BackgroundColor(theme::PANEL_OPAQUE),
                    Pickable::IGNORE,
                ))
                .with_child(widgets::icon_node(Icon::NavStar, 14., theme::GOLD));
            }
            let art = Node {
                width: Val::Percent(100.0),
                height: Val::Px(if compact {
                    PHONE_CARD_HEIGHT - 34.0
                } else {
                    88.0
                }),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                ..default()
            };
            if let Some(portrait) = portrait {
                card.spawn((
                    art,
                    ImageNode::new(portrait),
                    CoverImage { anchor_y: 0.34 },
                    Pickable::IGNORE,
                ));
            } else {
                card.spawn((art, BackgroundColor(theme::PANEL_OPAQUE), Pickable::IGNORE))
                    .with_child(widgets::icon_node(
                        widgets::game::class_icon(class),
                        32.0,
                        theme::MUTED,
                    ));
            }
            card.spawn((
                Node {
                    flex_grow: 1.0,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::horizontal(Val::Px(4.0)),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_child((
                Localized::new(class_keys(class).0).into_text(),
                theme::styled_text(TextStyle::keep_case(TextRole::Caption)),
                TextLayout::new(Justify::Center, LineBreak::WordBoundary),
                TextColor(theme::IVORY),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_stage(
    body: &mut ChildSpawnerCommands,
    class: HeroClass,
    preview_image: Handle<Image>,
    layout: PracticeLayout,
    compact: bool,
) {
    body.spawn((
        Node {
            width: Val::Px(layout.stage_width),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            padding: UiRect::bottom(Val::Px(layout.stage_footer)),
            ..default()
        },
        PracticeLayoutTarget::Stage,
        TestId::new("PracticeStage"),
    ))
    .with_children(|stage| {
        stage
            .spawn((
                Node {
                    flex_grow: 1.0,
                    min_height: Val::ZERO,
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip(),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(theme::PANEL_OPAQUE),
                BorderColor::all(theme::EDGE),
            ))
            .with_children(|frame| {
                frame.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::ZERO,
                        right: Val::ZERO,
                        top: Val::ZERO,
                        bottom: Val::ZERO,
                        ..default()
                    },
                    KitImage::background(Background::LivingStagePlate),
                    CoverImage { anchor_y: 0.65 },
                    Pickable::IGNORE,
                ));
                frame
                    .spawn((
                        Node {
                            height: Val::Px(layout.stage_heading_height),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(theme::PANEL_OPAQUE),
                        PracticeLayoutTarget::StageHeading,
                    ))
                    .with_children(|heading| {
                        heading.spawn((
                            Text::new(data::hero_name(class)),
                            theme::styled_text(TextStyle::keep_case(TextRole::Heading)),
                            TextColor(theme::IVORY),
                            PracticeLabel::Hero,
                            TestId::new("PracticeHeroName"),
                        ));
                        heading.spawn((
                            Text::new(tr(role_key(Some(class.primary_role())))),
                            theme::role_text(TextRole::Caption),
                            TextColor(theme::GOLD),
                            PracticeLabel::Role,
                            TestId::new("PracticeHeroRole"),
                        ));
                    });
                frame
                    .spawn(Node {
                        flex_grow: 1.0,
                        min_height: Val::ZERO,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_child((
                        preview_node(layout.preview_height),
                        ImageNode::new(preview_image),
                        PracticePreview,
                        InteractivePreview,
                        MousePreviewOnly,
                        PracticeLayoutTarget::Preview,
                        TestId::new("PracticePreview"),
                        Pickable::IGNORE,
                    ));
                spawn_skin_row(frame, layout, compact, class.default_avatar_slug());
                spawn_abilities(frame, layout, class);
                frame.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(8.0),
                        right: Val::Px(8.0),
                        bottom: Val::Px(layout.skin_row_height + 4.0),
                        ..default()
                    },
                    Text::new(""),
                    theme::role_text(TextRole::Caption),
                    TextColor(theme::GOLD),
                    TextLayout::justify(Justify::Center),
                    HeroSelectNotice,
                    PracticeLayoutTarget::Notice,
                    Name::new("HeroSelectNotice"),
                    Pickable::IGNORE,
                ));
            });
    });
}

fn spawn_start(
    root: &mut ChildSpawnerCommands,
    layout: PracticeLayout,
    compact: bool,
    label: &'static str,
) {
    let (top, bottom, width) = layout.start_position();
    let button = widgets::spawn_button(
        root,
        Node {
            position_type: PositionType::Absolute,
            top,
            bottom,
            right: layout.padding.right,
            width,
            height: Val::Px(START_HEIGHT),
            min_width: Val::ZERO,
            ..widgets::button_node(ButtonSize::Large, ButtonKind::Primary, Form::of(compact))
        },
        Localized::new(label),
        TextStyle::new(TextRole::ButtonLg),
        ButtonKind::Primary,
        None,
        HeroSelectAction::LockIn(Team::Green),
        TestId::new("FindMatchButton"),
        (),
    );
    root.commands()
        .entity(button)
        .insert(PracticeLayoutTarget::Start);
}

#[derive(Component)]
pub(super) struct Skills;
#[derive(Component)]
pub(super) struct SkillSlot(usize);
#[derive(Component)]
pub(super) struct SkinRow;

fn spawn_abilities(frame: &mut ChildSpawnerCommands, layout: PracticeLayout, class: HeroClass) {
    use widgets::game::{AbilityView, ability_button};
    frame
        .spawn((
            Node {
                height: Val::Px(layout.skin_row_height),
                flex_shrink: 0.,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceEvenly,
                ..default()
            },
            Skills,
            BackgroundColor(theme::PANEL_OPAQUE),
        ))
        .with_children(|row| {
            for (index, ability) in class.abilities().iter().enumerate() {
                let view = AbilityView {
                    ability: Some(ability.id),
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
                let button = ability_button(
                    row,
                    view,
                    44.,
                    HeroSelectAction::Inspect(index),
                    format!("HeroSkill-{index}"),
                );
                row.commands().entity(button).insert((
                    SkillSlot(index),
                    AccessibleLabel(data::ability_name(ability).into()),
                ));
            }
            let info = widgets::controls::sized_icon_button(
                row,
                Icon::NavHelpCircle,
                Form::of(layout.compact),
                ButtonKind::Secondary,
                HeroSelectAction::Inspect(4),
                "HeroInfo",
            );
            row.commands()
                .entity(info)
                .insert(AccessibleLabel(data::hero_tagline(class).into()));
        });
    frame.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(4.),
            right: Val::Px(4.),
            bottom: Val::Px(layout.skin_row_height + 4.),
            padding: UiRect::all(Val::Px(8.)),
            border_radius: BorderRadius::all(Val::Px(8.)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(theme::PANEL_OPAQUE),
        Text::new(""),
        theme::role_text(TextRole::Caption),
        TextColor(theme::IVORY),
        PracticeLabel::Details,
        Name::new("HeroSkillDetail"),
        Pickable::IGNORE,
    ));
}

pub(super) fn sync_abilities(
    state: Res<PracticePickerState>,
    selection: Res<TeamSelection>,
    locale: Option<Res<Locale>>,
    mut commands: Commands,
    previews: Query<Entity, With<PracticePreview>>,
    mut buttons: Query<(Entity, &SkillSlot, &mut widgets::game::AbilityView)>,
    info: Query<(Entity, &super::UiAction<HeroSelectAction>), Without<SkillSlot>>,
    mut panels: Query<
        (
            &mut Node,
            Option<&Skills>,
            Option<&SkinRow>,
            Option<&PracticeLabel>,
        ),
        Or<(With<Skills>, With<SkinRow>, With<PracticeLabel>)>,
    >,
) {
    if !state.active || (!state.is_changed() && !selection.is_changed() && !locale_changed(&locale))
    {
        return;
    }
    let class = state.favorite.unwrap_or(selection.hero_class);
    for preview in &previews {
        if state.skin_count() > 1 {
            commands.entity(preview).insert(MousePreviewOnly);
        } else {
            commands.entity(preview).remove::<MousePreviewOnly>();
        }
    }
    for (entity, slot, mut view) in &mut buttons {
        let ability = &class.abilities()[slot.0];
        view.ability = Some(ability.id);
        commands
            .entity(entity)
            .insert(AccessibleLabel(data::ability_name(ability).into()));
    }
    for (entity, action) in &info {
        if action.0 == HeroSelectAction::Inspect(4) {
            commands
                .entity(entity)
                .insert(AccessibleLabel(data::hero_tagline(class).into()));
        }
    }
    for (mut node, skills, skins, label) in &mut panels {
        let show = if skills.is_some() {
            state.skin_count() < 2
        } else if skins.is_some() {
            state.skin_count() > 1
        } else if matches!(label, Some(PracticeLabel::Details)) {
            state.inspect.is_some()
        } else {
            continue;
        };
        node.display = if show { Display::Flex } else { Display::None };
    }
}

fn spawn_skin_row(
    frame: &mut ChildSpawnerCommands,
    layout: PracticeLayout,
    compact: bool,
    slug: &str,
) {
    frame
        .spawn((
            Node {
                height: Val::Px(layout.skin_row_height),
                flex_shrink: 0.0,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(12.0)),
                border: UiRect::top(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(theme::PANEL_OPAQUE),
            BorderColor::all(theme::EDGE),
            PracticeLayoutTarget::SkinRow,
            SkinRow,
        ))
        .with_children(|row| {
            spawn_skin_button(row, -1, compact);
            row.spawn(Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                min_width: Val::ZERO,
                ..default()
            })
            .with_children(|copy| {
                copy.spawn((
                    Localized::new("team.practice.skin").into_text(),
                    theme::role_text(TextRole::Caption),
                    TextColor(theme::MUTED),
                ));
                copy.spawn((
                    Text::new(skin_name(Some(slug))),
                    theme::styled_text(TextStyle::keep_case(TextRole::Label)),
                    TextColor(theme::IVORY),
                    TextLayout::justify(Justify::Center),
                    PracticeLabel::Skin,
                    TestId::new("PracticeSkinName"),
                ));
            });
            spawn_skin_button(row, 1, compact);
        });
}

fn spawn_skin_button(row: &mut ChildSpawnerCommands, direction: i8, compact: bool) {
    let (icon, key, id) = if direction < 0 {
        (
            Icon::NavChevronLeft,
            "team.practice.previous_skin",
            "PracticePreviousSkin",
        )
    } else {
        (
            Icon::NavChevronRight,
            "team.practice.next_skin",
            "PracticeNextSkin",
        )
    };
    let button = widgets::controls::sized_icon_button(
        row,
        icon,
        Form::of(compact),
        ButtonKind::Secondary,
        HeroSelectAction::PracticeSkin(direction),
        id,
    );
    row.commands().entity(button).insert((
        Pressable {
            disabled: true,
            ..default()
        },
        PracticeSkinControl,
        AccessibleLabel(tr(key).into()),
    ));
}

fn role_key(role: Option<Role>) -> &'static str {
    match role {
        None => "team.practice.all",
        Some(Role::Solo) => "role.solo",
        Some(Role::Jungle) => "role.jungle",
        Some(Role::Mid) => "role.mid",
        Some(Role::Carry) => "team.practice.adc",
        Some(Role::Support) => "role.support",
    }
}

fn skin_name(slug: Option<&str>) -> &'static str {
    slug.and_then(omoba_passport::avatars::avatar_definition)
        .map(|avatar| avatar.display_name.as_str())
        .unwrap_or_else(|| tr("team.practice.skin_default"))
}

pub(super) fn sync_selection(
    selection: Res<TeamSelection>,
    state: Res<PracticePickerState>,
    locale: Option<Res<Locale>>,
    mut last_filter: Local<Option<Role>>,
    mut roster: Query<&mut ScrollPosition, With<PracticeRoster>>,
    mut marks: Query<
        (&SelectedMark, &mut Node),
        (Without<PracticeHeroCard>, Without<PracticeSkinControl>),
    >,
    mut cards: Query<(&PracticeHeroCard, &mut Node, &mut ButtonStyle)>,
    mut tabs: Query<(&PracticeRoleTab, &mut ButtonStyle), Without<PracticeHeroCard>>,
    mut labels: Query<(&PracticeLabel, &mut Text)>,
    mut skin_buttons: Query<
        (&mut Pressable, &mut Node),
        (With<PracticeSkinControl>, Without<PracticeHeroCard>),
    >,
) {
    if !state.active || (!state.is_changed() && !selection.is_changed() && !locale_changed(&locale))
    {
        return;
    }
    if *last_filter != state.filter {
        for mut scroll in &mut roster {
            scroll.y = 0.0;
        }
        *last_filter = state.filter;
    }
    let class = state.favorite.unwrap_or(selection.hero_class);
    for (mark, mut node) in &mut marks {
        node.display = if mark.0 == class {
            Display::Flex
        } else {
            Display::None
        };
    }
    for (card, mut node, mut style) in &mut cards {
        let display = if state
            .filter
            .is_none_or(|role| role == card.0.primary_role())
        {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        ButtonStyle::set_selected(&mut style, card.0 == class);
    }
    for (tab, mut style) in &mut tabs {
        ButtonStyle::set_selected(&mut style, tab.0 == state.filter);
    }
    let skin_name = skin_name(state.selected_skin());
    for (label, mut text) in &mut labels {
        let value = match label {
            PracticeLabel::Hero => data::hero_name(class),
            PracticeLabel::Role => tr(role_key(Some(class.primary_role()))),
            PracticeLabel::Skin => skin_name,
            PracticeLabel::Details => {
                let next = state
                    .inspect
                    .and_then(|index| class.abilities().get(index))
                    .map(|skill| {
                        format!(
                            "{}\n{}",
                            data::ability_name(skill),
                            data::ability_desc(skill)
                        )
                    })
                    .unwrap_or_else(|| {
                        format!(
                            "{}\n{} · {}",
                            data::hero_tagline(class),
                            tr("team.practice.skin"),
                            skin_name
                        )
                    });
                if text.0 != next {
                    text.0 = next;
                }
                continue;
            }
        };
        if text.0 != value {
            text.0 = value.into();
        }
    }
    let disabled = state.skin_count() < 2;
    let display = if disabled {
        Display::None
    } else {
        Display::Flex
    };
    for (mut button, mut node) in &mut skin_buttons {
        if node.display != display {
            node.display = display;
        }
        if button.disabled != disabled {
            button.disabled = disabled;
        }
    }
}

fn preview_node(height: f32) -> Node {
    Node {
        width: Val::Px(height * PREVIEW_ASPECT),
        height: Val::Px(height),
        flex_shrink: 0.0,
        ..default()
    }
}

pub(super) fn layout(
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    mobile: Option<Res<MobileControls>>,
    mut nodes: Query<(&PracticeLayoutTarget, &mut Node)>,
) {
    let Ok(window) = windows.single() else { return };
    let ui_scale = scale.0.max(0.1);
    let safe = mobile
        .as_deref()
        .filter(|m| m.enabled)
        .map(|m| [m.safe.left, m.safe.right, m.safe.top, m.safe.bottom])
        .unwrap_or([0.0; 4])
        .map(|value| value / ui_scale);
    let dimensions = PracticeLayout::new(
        window.resolution.size() / ui_scale,
        window.height() < 600.0,
        safe,
    );
    let gap = Val::Px(dimensions.gap);
    let stage_width = Val::Px(dimensions.stage_width);
    let stage_bottom = Val::Px(dimensions.stage_footer);
    let stage_heading_height = Val::Px(dimensions.stage_heading_height);
    let skin_row_height = Val::Px(dimensions.skin_row_height);
    let notice_bottom = Val::Px(dimensions.skin_row_height + 4.0);
    let (start_top, start_bottom, start_width) = dimensions.start_position();
    let preview = preview_node(dimensions.preview_height);
    for (target, mut node) in &mut nodes {
        match target {
            PracticeLayoutTarget::Root
                if node.padding != dimensions.padding || node.row_gap != gap =>
            {
                node.padding = dimensions.padding;
                node.row_gap = gap;
            }
            PracticeLayoutTarget::Body if node.column_gap != gap => node.column_gap = gap,
            PracticeLayoutTarget::Stage
                if node.width != stage_width || node.padding.bottom != stage_bottom =>
            {
                node.width = stage_width;
                node.padding.bottom = stage_bottom;
            }
            PracticeLayoutTarget::StageHeading if node.height != stage_heading_height => {
                node.height = stage_heading_height;
            }
            PracticeLayoutTarget::Preview
                if node.width != preview.width || node.height != preview.height =>
            {
                node.width = preview.width;
                node.height = preview.height;
            }
            PracticeLayoutTarget::SkinRow if node.height != skin_row_height => {
                node.height = skin_row_height;
            }
            PracticeLayoutTarget::Notice if node.bottom != notice_bottom => {
                node.bottom = notice_bottom;
            }
            PracticeLayoutTarget::Start
                if node.top != start_top
                    || node.bottom != start_bottom
                    || node.width != start_width
                    || node.right != dimensions.padding.right =>
            {
                node.top = start_top;
                node.bottom = start_bottom;
                node.width = start_width;
                node.right = dimensions.padding.right;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_layout_preserves_the_full_hero_cards_and_back_button() {
        for (width, height) in [(852.0, 393.0), (1180.0, 820.0)] {
            let mut app = App::new();
            let mut mobile = MobileControls::default();
            mobile.enabled = true;
            mobile.landscape = true;
            mobile.viewport = Vec2::new(width, height);
            app.insert_resource(mobile)
                .init_resource::<crate::net::ClientSession>()
                .add_systems(Startup, move |mut commands: Commands| {
                    spawn(
                        &mut commands,
                        TeamSelection::default().hero_class,
                        &AvatarThumbnails::default(),
                        Handle::default(),
                        height < 600.0,
                        ("team.practice.title", "team.join.practice"),
                        None,
                    );
                });
            crate::mobile_ui::add_pause_layout_test_systems(&mut app);
            app.update();
            let mut cards = app
                .world_mut()
                .query_filtered::<&Node, With<PracticeHeroCard>>();
            assert_eq!(cards.iter(app.world()).count(), HeroClass::ALL.len());
            for card in cards.iter(app.world()) {
                let expected = if height < 600.0 {
                    (Val::Px(PHONE_CARD_WIDTH), Val::Px(PHONE_CARD_HEIGHT))
                } else {
                    (Val::Px(CARD_WIDTH), Val::Px(126.0))
                };
                assert_eq!((card.width, card.height), expected);
            }
            let mut back = app
                .world_mut()
                .query_filtered::<&Node, With<HeroSelectBackButton>>();
            assert_eq!(back.single(app.world()).unwrap().width, Val::Auto);
        }
    }

    #[test]
    fn roster_filter_repaints_cards_without_changing_the_hero() {
        let mut app = App::new();
        let mut state = PracticePickerState {
            active: true,
            ..default()
        };
        state.select_hero(HeroClass::Warrior);
        app.insert_resource(state)
            .insert_resource(TeamSelection {
                hero_class: HeroClass::Warrior,
                ..default()
            })
            .add_systems(
                Startup,
                |mut commands: Commands, selection: Res<TeamSelection>| {
                    spawn(
                        &mut commands,
                        selection.hero_class,
                        &AvatarThumbnails::default(),
                        Handle::default(),
                        true,
                        ("team.practice.title", "team.join.practice"),
                        None,
                    );
                },
            )
            .add_systems(Update, sync_selection);
        app.update();

        let mut cards = app
            .world_mut()
            .query::<(&PracticeHeroCard, &Node, &ButtonStyle)>();
        let visible = |classes: &mut QueryState<(&PracticeHeroCard, &Node, &ButtonStyle)>,
                       world: &World| {
            classes
                .iter(world)
                .filter_map(|(card, node, _)| (node.display == Display::Flex).then_some(card.0))
                .collect::<Vec<_>>()
        };
        assert_eq!(visible(&mut cards, app.world()).len(), HeroClass::ALL.len());

        let mut roster = app
            .world_mut()
            .query_filtered::<&mut ScrollPosition, With<PracticeRoster>>();
        roster.single_mut(app.world_mut()).unwrap().y = 100.0;
        app.world_mut().resource_mut::<PracticePickerState>().filter = Some(Role::Support);
        app.update();

        assert_eq!(roster.single(app.world()).unwrap().y, 0.0);
        let filtered = visible(&mut cards, app.world());
        assert!(filtered.contains(&HeroClass::Cleric));
        assert!(
            filtered
                .iter()
                .all(|class| class.primary_role() == Role::Support)
        );
        assert_eq!(
            app.world().resource::<TeamSelection>().hero_class,
            HeroClass::Warrior
        );
        assert!(
            cards
                .iter(app.world())
                .any(|(card, _, style)| { card.0 == HeroClass::Warrior && style.selected })
        );
        let mut controls = app
            .world_mut()
            .query_filtered::<(&Pressable, &Node), With<PracticeSkinControl>>();
        assert_eq!(
            controls
                .iter(app.world())
                .filter(|(control, node)| control.disabled && node.display == Display::None)
                .count(),
            2
        );
        app.world_mut()
            .resource_mut::<PracticePickerState>()
            .skins
            .push("test-skin");
        app.update();
        assert!(
            controls
                .iter(app.world())
                .all(|(control, node)| { !control.disabled && node.display == Display::Flex })
        );
    }

    #[test]
    fn compact_layout_keeps_roster_preview_and_start_inside_landscape_safe_area() {
        // Touch Hero Select uses unscaled logical window pixels.
        let size = Vec2::new(844.0, 390.0);
        let safe = [38.0, 38.0, 0.0, 21.0];
        let layout = PracticeLayout::new(size, true, safe);
        let Val::Px(left) = layout.padding.left else {
            panic!("pixel padding")
        };
        let Val::Px(right) = layout.padding.right else {
            panic!("pixel padding")
        };
        let Val::Px(top) = layout.padding.top else {
            panic!("pixel padding")
        };
        let Val::Px(bottom) = layout.padding.bottom else {
            panic!("pixel padding")
        };
        let roster_width = size.x - left - right - layout.gap - layout.stage_width;
        assert!(roster_width >= 4.0 * PHONE_CARD_WIDTH + 3.0 * 8.0 + 18.0);
        let grid_height =
            size.y - top - bottom - HEADER_HEIGHT - layout.gap - theme::metric::TOUCH_MIN - 10.0;
        assert!(grid_height >= 2.0 * PHONE_CARD_HEIGHT + 8.0 + 18.0);
        assert!(layout.preview_height >= 170.0);
        assert!(layout.preview_height * PREVIEW_ASPECT <= layout.stage_width - 2.0);
        assert!(top >= safe[2] && bottom >= safe[3]);
        assert_eq!(
            layout.start_position(),
            (Val::Px(top), Val::Auto, Val::Px(COMPACT_START_WIDTH))
        );
        const { assert!(START_HEIGHT <= HEADER_HEIGHT) }
        assert!(
            top + HEADER_HEIGHT
                + layout.gap
                + layout.stage_heading_height
                + layout.preview_height
                + layout.skin_row_height
                + layout.stage_footer
                + 2.0
                + bottom
                <= size.y + 0.01
        );
    }
}
