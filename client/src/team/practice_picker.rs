//! Hero gallery for favorites, practice and direct entry.
// i18n-strict

use super::{
    HeroSelectAction, HeroSelectBackButton, HeroSelectNotice, PracticePickerState, Team,
    TeamSelectRoot, TeamSelection, class_keys,
};
use bevy::{prelude::*, text::LineBreak, window::PrimaryWindow};
use shared::{HeroClass, prematch::Role};

use crate::frontend::AppScreen;
use crate::frontend::preview::{
    InteractivePreview, MousePreviewOnly, PORTRAIT_ASPECT, PREVIEW_GROUND_ANCHOR, portrait_image,
};
use crate::frontend::stage_art;
use crate::i18n::{Locale, Localized, data, locale_changed, tr};
use crate::mobile_controls::MobileControls;
use crate::ui::kit_assets::Icon;
use crate::ui::terrace::{self, Art, GOLD, Glyph, INK, MINT, PAPER};
use crate::ui::theme::{self, ButtonKind, Form, TextStyle};
use crate::ui::tokens::TextRole;
use crate::ui::widgets::{self, ButtonStyle, KitParts, KitSkin};
use crate::ui::{FocusEntry, Pressable, ScrollArea, TestId};

use crate::i18n::trf;
use crate::ui::portrait_grid::PortraitGrid;

pub(super) const GAP: f32 = 8.;
const HIT: f32 = 44.;

#[derive(Clone, Copy, PartialEq, Eq, Component)]
pub(super) enum Mode {
    Favorite,
    Practice,
    Shard,
    Join,
}

impl Mode {
    fn title(self) -> &'static str {
        match self {
            Self::Favorite => "team.gallery.heroes",
            Self::Practice => "team.practice.title",
            Self::Shard => "home.button.aram",
            Self::Join => "team.title",
        }
    }
    fn action(self) -> &'static str {
        match self {
            Self::Favorite => "team.gallery.save",
            Self::Practice => "team.join.practice",
            Self::Shard => "team.join.aram",
            Self::Join => "team.join.find_match",
        }
    }
}

#[derive(Component)]
pub(super) struct PracticeRoster;
#[derive(Component)]
pub(super) struct PracticeHeroCard(HeroClass);
#[derive(Component)]
pub(super) struct PracticeRoleTab(Option<Role>);
#[derive(Component)]
pub(super) struct PracticeSkinControl;
#[derive(Component)]
pub(crate) struct PracticePreview;
#[derive(Component)]
pub(super) struct PortraitOf(HeroClass);
#[derive(Component)]
pub(super) struct SkillSlot(usize);

#[derive(Component)]
pub(super) enum PracticeLabel {
    Hero,
    Role,
    Skin,
    Style,
    Count,
    Show,
    Details,
}

#[derive(Component)]
pub(super) enum Part {
    Root,
    Backdrop,
    Stage,
    Preview,
    Illustration,
    Skills,
    SkinRow,
    Details,
    Filtered,
    Legend,
    Mark(HeroClass),
    Saved,
    Overview,
    Page(i8),
    Range,
    Count,
    Caption(HeroClass),
    Empty,
}

#[derive(Clone, Copy)]
struct PracticeLayout {
    padding: UiRect,
    stage_width: f32,
    preview_height: f32,
    art_height: f32,
    height: f32,
    scene: Vec2,
    offset: Vec2,
}

impl PracticeLayout {
    fn new(size: Vec2, compact: bool, safe: [f32; 4]) -> Self {
        let [left, right, top, bottom] = safe;
        let margin = if compact {
            (size.x * 0.055).clamp(12., 44.)
        } else {
            32.
        };
        let left = margin.max(left + 8.);
        let right = margin.max(right + 8.);
        let top = if compact {
            12.0_f32.max(top + 4.)
        } else {
            top + 28.
        };
        let bottom = if compact {
            24.0_f32.max(bottom + 4.)
        } else {
            bottom + 28.
        };
        let available = (size.x - left - right).clamp(1., 1456.);
        let center = ((size.x - left - right - available) * 0.5).max(0.);
        let height = (size.y - top - bottom).max(1.);
        let stage_width = ((available - 12.) * if compact { 0.38 } else { 0.41 }).max(1.);
        let preview_height = ((height - 56.) / PREVIEW_GROUND_ANCHOR)
            .min((stage_width - HIT - 4.) / PORTRAIT_ASPECT)
            .max(1.);
        let ground = top + height - 52. - preview_height * (1. - PREVIEW_GROUND_ANCHOR);
        // Reserve the ability rail in both modes. The square illustration
        // used to spill behind the buttons and shrink abruptly on inspection.
        let art_height = (ground - top - 2.).min(preview_height * PORTRAIT_ASPECT * 0.92);
        let scene_height = size.y.max(ground / 0.763);
        let scene = Vec2::new(scene_height * 1860. / 845., scene_height);
        let anchor_x = size.x - right - center - (stage_width + HIT + 4.) * 0.5;
        let offset = Vec2::new(anchor_x - scene.x * 0.5, ground - scene.y * 0.763);
        Self {
            padding: UiRect {
                left: Val::Px(left + center),
                right: Val::Px(right + center),
                top: Val::Px(top),
                bottom: Val::Px(bottom),
            },
            stage_width,
            preview_height,
            art_height,
            height,
            scene,
            offset,
        }
    }
}

pub(super) fn spawn(
    commands: &mut Commands,
    initial: HeroClass,
    image: Handle<Image>,
    compact: bool,
    mode: Mode,
    favorite: Option<HeroClass>,
) {
    let layout = PracticeLayout::new(Vec2::new(1280., 720.), compact, [0.; 4]);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                right: Val::ZERO,
                top: Val::ZERO,
                bottom: Val::ZERO,
                overflow: Overflow::clip(),
                padding: layout.padding,
                column_gap: Val::Px(12.),
                ..default()
            },
            BackgroundColor(INK),
            ZIndex(theme::SCREEN_Z),
            bevy::state::state_scoped::DespawnOnExit(AppScreen::HeroSelect),
            TeamSelectRoot,
            Part::Root,
            TestId::new("PracticePickerRoot"),
        ))
        .with_children(|root| {
            root.spawn((
                terrace::fill(),
                Art::layer("terrace.webp"),
                Part::Backdrop,
                Pickable::IGNORE,
            ));
            terrace::layer(root, "gallery.png");
            root.spawn((
                terrace::fill(),
                BackgroundGradient::from(LinearGradient::to_right(vec![
                    ColorStop::percent(INK.with_alpha(0.), 39.),
                    ColorStop::percent(INK.with_alpha(0.54), 56.),
                    ColorStop::percent(INK.with_alpha(0.), 66.),
                ])),
                Pickable::IGNORE,
            ));
            root.spawn((Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.,
                flex_basis: Val::ZERO,
                min_width: Val::ZERO,
                padding: UiRect::right(Val::Px(6.)),
                border_radius: BorderRadius::all(Val::Px(10.)),
                ..default()
            },))
                .with_children(|picker| {
                    spawn_header(picker, mode);
                    spawn_roster(picker, initial, compact, favorite);
                    spawn_footer(picker);
                });
            spawn_stage(root, initial, image, layout, compact, mode);
        });
}

fn icon_action(
    parent: &mut ChildSpawnerCommands,
    icon: Icon,
    action: HeroSelectAction,
    id: &'static str,
    key: &'static str,
) -> Entity {
    if matches!(
        icon,
        Icon::NavChevronLeft | Icon::NavChevronRight | Icon::NavEye | Icon::NavStar | Icon::NavPlay
    ) {
        let glyph = match icon {
            Icon::NavChevronRight => Glyph::Next,
            Icon::NavChevronLeft => Glyph::Back,
            Icon::NavEye => Glyph::Dense,
            Icon::NavStar => Glyph::Star,
            _ => Glyph::Swords,
        };
        return parent
            .spawn((
                terrace::button(
                    Node {
                        width: Val::Px(HIT),
                        height: Val::Px(HIT),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    action,
                    id,
                ),
                ButtonStyle::new(ButtonKind::Tile),
                KitSkin::Tertiary,
                AccessibleLabel(tr(key).into()),
            ))
            .with_children(|b| {
                terrace::disc(
                    b,
                    glyph,
                    if matches!(icon, Icon::NavStar | Icon::NavPlay) {
                        44.
                    } else {
                        35.
                    },
                    GOLD,
                )
            })
            .id();
    }
    let id = widgets::controls::sized_icon_button(
        parent,
        icon,
        Form::Phone,
        ButtonKind::Secondary,
        action,
        id,
    );
    parent
        .commands()
        .entity(id)
        .insert(AccessibleLabel(tr(key).into()));
    id
}

fn line() -> Node {
    Node {
        height: Val::Px(HIT),
        flex_shrink: 0.,
        align_items: AlignItems::Center,
        column_gap: Val::Px(6.),
        ..default()
    }
}

fn spawn_header(parent: &mut ChildSpawnerCommands, mode: Mode) {
    parent.spawn(line()).with_children(|row| {
        let back = icon_action(
            row,
            Icon::NavChevronLeft,
            HeroSelectAction::Back,
            "HeroSelectBack",
            "team.back",
        );
        row.commands().entity(back).insert(HeroSelectBackButton);
        row.spawn((
            Localized::new(mode.title()).into_text(),
            theme::styled_text(
                TextStyle::keep_case(TextRole::Heading)
                    .sized(crate::ui::tokens::Metric::new(30., 24.)),
            ),
            TextColor(PAPER),
            Node {
                min_width: Val::ZERO,
                flex_grow: 1.,
                ..default()
            },
        ));
        row.spawn((
            Text::new(""),
            theme::text(12.),
            TextColor(theme::MUTED),
            PracticeLabel::Count,
            Part::Count,
        ));
        let toggle = icon_action(
            row,
            Icon::NavEye,
            HeroSelectAction::ToggleOverview,
            "PracticeOverview",
            "team.gallery.overview",
        );
        row.commands().entity(toggle).insert(Part::Overview);
    });
}

fn spawn_roster(
    picker: &mut ChildSpawnerCommands,
    initial: HeroClass,
    compact: bool,
    favorite: Option<HeroClass>,
) {
    picker
        .spawn(Node {
            column_gap: Val::Px(2.),
            ..line()
        })
        .with_children(|roles| {
            for role in std::iter::once(None).chain(Role::ALL.into_iter().map(Some)) {
                let id = match role {
                    Some(role) => format!("PracticeRole-{}", role.label()),
                    None => "PracticeRole-All".to_owned(),
                };
                let key = match role {
                    Some(Role::Carry) => "team.gallery.carry",
                    Some(Role::Support) => "team.gallery.support",
                    _ => role_key(role),
                };
                let tab = widgets::controls::tab(
                    roles,
                    Localized::new(key),
                    None,
                    widgets::controls::TabPlacement::Filter,
                    Form::of(compact),
                    role.is_none(),
                    HeroSelectAction::PracticeFilter(role),
                    id,
                );
                roles.commands().entity(tab).insert((
                    PracticeRoleTab(role),
                    Node {
                        height: Val::Px(HIT),
                        min_width: Val::Px(HIT),
                        flex_grow: 1.,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                ));
            }
        });
    picker
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: Val::ZERO,
                min_height: Val::ZERO,
                flex_wrap: FlexWrap::Wrap,
                align_content: AlignContent::FlexStart,
                align_items: AlignItems::FlexStart,
                overflow: Overflow::scroll_y(),
                column_gap: Val::Px(GAP),
                row_gap: Val::Px(GAP),
                margin: UiRect::top(Val::Px(GAP)),
                ..default()
            },
            ScrollArea::wheel(48.)
                .page_keys(192.)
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
                    compact,
                );
            }
            roster.spawn((
                Node {
                    display: Display::None,
                    ..default()
                },
                Part::Empty,
                Localized::new("team.gallery.empty").into_text(),
                theme::text(13.),
                TextColor(theme::MUTED),
            ));
        });
}

fn spawn_footer(picker: &mut ChildSpawnerCommands) {
    picker.spawn(line()).with_children(|row| {
        row.spawn((
            Node {
                column_gap: Val::Px(5.),
                align_items: AlignItems::Center,
                ..default()
            },
            Part::Legend,
        ))
        .with_children(|legend| {
            for (icon, key, ink) in [
                (Icon::NavStar, "team.gallery.marker", theme::GOLD),
                (Icon::NavCheck, "team.gallery.selected", theme::JADE),
            ] {
                legend.spawn(widgets::icon_node(icon, 15., ink));
                legend.spawn((
                    Localized::new(key).into_text(),
                    theme::text(12.),
                    TextColor(theme::MUTED),
                ));
            }
        });
        row.spawn((
            widgets::button_bundle(
                Node {
                    height: Val::Px(HIT),
                    display: Display::None,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(6.)),
                    ..default()
                },
                ButtonKind::Link,
                HeroSelectAction::PracticeFilter(None),
                TestId::new("PracticeShowAll"),
            ),
            Part::Filtered,
            KitSkin::Tertiary,
            widgets::NoSlab,
        ))
        .with_child((
            Text::new(""),
            PracticeLabel::Show,
            theme::text(13.),
            TextColor(theme::GOLD),
            Pickable::IGNORE,
        ));
        row.spawn(Node {
            flex_grow: 1.,
            ..default()
        });
        for (direction, icon, id, key) in [
            (
                -1,
                Icon::NavChevronLeft,
                "PracticePrevious",
                "team.gallery.previous",
            ),
            (
                1,
                Icon::NavChevronRight,
                "PracticeMore",
                "team.gallery.next",
            ),
        ] {
            let button = icon_action(row, icon, HeroSelectAction::Page(direction), id, key);
            row.commands().entity(button).insert(Part::Page(direction));
            if direction < 0 {
                row.spawn((
                    Part::Range,
                    Text::new(""),
                    theme::text(12.),
                    TextColor(theme::MUTED),
                ));
            }
        }
    });
}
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

fn spawn_card(
    roster: &mut ChildSpawnerCommands,
    class: HeroClass,
    selected: bool,
    favorite: bool,
    compact: bool,
) {
    roster
        .spawn((
            widgets::button_bundle(
                Node {
                    width: Val::Px(if compact { 92. } else { 112. }),
                    height: Val::Px(if compact { 88. } else { 126. }),
                    min_width: Val::ZERO,
                    flex_grow: 1.,
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip(),
                    justify_content: JustifyContent::FlexEnd,
                    ..default()
                },
                ButtonKind::Tile,
                HeroSelectAction::Class(class),
                TestId::new(format!("ClassButton-{}", class.id())),
            ),
            KitSkin::Tertiary,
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
            card.spawn((
                terrace::fill(),
                Art::portrait(class, selected),
                PortraitOf(class),
                Pickable::IGNORE,
            ));
            // Preserve the aspect of the model even in a short or filtered
            // row. The frame fills its slot while the sides of the art crop.
            card.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(2.),
                    right: Val::Px(2.),
                    top: Val::Px(2.),
                    bottom: Val::Px(2.),
                    overflow: Overflow::clip(),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_child((
                Node {
                    height: Val::Percent(100.),
                    aspect_ratio: Some(2.),
                    flex_shrink: 0.,
                    ..default()
                },
                Art::figure(class),
                Pickable::IGNORE,
            ));
            let ribbon = |right: bool| Node {
                position_type: PositionType::Absolute,
                top: Val::Px(1.),
                left: if right { Val::Auto } else { Val::Px(4.) },
                right: if right { Val::Px(4.) } else { Val::Auto },
                width: Val::Px(17.),
                height: Val::Px(21.),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::bottom(Val::Px(5.)),
                ..default()
            };
            card.spawn((
                Node {
                    display: display(selected),
                    ..ribbon(true)
                },
                Part::Mark(class),
                ZIndex(1),
                BackgroundColor(MINT),
                Pickable::IGNORE,
            ))
            .with_child(terrace::icon(Glyph::Check, 13., INK));
            if favorite {
                card.spawn((
                    ribbon(false),
                    ZIndex(1),
                    BackgroundColor(GOLD),
                    Pickable::IGNORE,
                ))
                .with_child(terrace::icon(Glyph::Star, 13., INK));
            }
            card.spawn((
                Node {
                    height: Val::Px(25.),
                    flex_shrink: 0.,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::horizontal(Val::Px(4.0)),
                    ..default()
                },
                Part::Caption(class),
                Pickable::IGNORE,
                BackgroundColor(Color::NONE),
            ))
            .with_child((
                Localized::new(class_keys(class).0).into_text(),
                theme::styled_text(
                    TextStyle::keep_case(TextRole::Label)
                        .sized(crate::ui::tokens::Metric::new(14., 12.)),
                ),
                TextLayout::new(Justify::Center, LineBreak::WordBoundary),
                TextColor(PAPER),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_stage(
    body: &mut ChildSpawnerCommands,
    class: HeroClass,
    image: Handle<Image>,
    layout: PracticeLayout,
    compact: bool,
    mode: Mode,
) {
    body.spawn((
        Node {
            width: Val::Px(layout.stage_width),
            flex_shrink: 0.,
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexEnd,
            ..default()
        },
        Part::Stage,
        TestId::new("PracticeStage"),
    ))
    .with_children(|stage| {
        stage
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::ZERO,
                    right: Val::Px(HIT + 4.),
                    top: Val::ZERO,
                    bottom: Val::Px(52.),
                    align_items: AlignItems::FlexEnd,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|frame| {
                frame.spawn((
                    preview_node(layout.preview_height),
                    portrait_image(image),
                    PracticePreview,
                    stage_art::StageModel,
                    InteractivePreview,
                    Part::Preview,
                    TestId::new("PracticePreview"),
                    Pickable::IGNORE,
                ));
                frame
                    .spawn((
                        illustration_box(layout),
                        Part::Illustration,
                        Pickable::IGNORE,
                    ))
                    .with_children(stage_art::poster);
            });
        stage
            .spawn((
                Node {
                    height: Val::Px(if compact { 68. } else { 88. }),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.),
                    padding: UiRect::horizontal(Val::Px(6.)),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|copy| {
                copy.spawn(Node {
                    column_gap: Val::Px(8.),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|line| {
                    line.spawn((
                        Text::new(data::hero_name(class)),
                        theme::styled_text(
                            TextStyle::keep_case(TextRole::Heading)
                                .sized(crate::ui::tokens::Metric::new(28., 22.)),
                        ),
                        TextColor(PAPER),
                        PracticeLabel::Hero,
                        TestId::new("PracticeHeroName"),
                    ));
                    line.spawn((
                        Text::new(tr(role_key(Some(class.primary_role())))),
                        theme::text(12.),
                        TextColor(theme::JADE),
                        PracticeLabel::Role,
                        TestId::new("PracticeHeroRole"),
                    ));
                });
                copy.spawn((
                    Text::new(data::gallery_summary(class)),
                    theme::text(13.),
                    TextColor(PAPER),
                    PracticeLabel::Style,
                ));
            });
        spawn_skin_row(stage, compact, class.default_avatar_slug());
        stage
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::ZERO,
                    right: Val::ZERO,
                    width: Val::Px(HIT),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                Part::Skills,
            ))
            .with_children(|row| {
                use widgets::game::{AbilityView, ability_button};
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

                row.spawn((
                    Node {
                        height: Val::Px(1.),
                        width: Val::Px(30.),
                        ..default()
                    },
                    BackgroundColor(theme::GOLD),
                ));
                let (icon, action, id) = if mode == Mode::Favorite {
                    (
                        Icon::NavStar,
                        HeroSelectAction::SaveFavorite,
                        "SaveFavorite",
                    )
                } else {
                    (
                        Icon::NavPlay,
                        HeroSelectAction::LockIn(Team::Green),
                        "FindMatchButton",
                    )
                };
                let action = icon_action(row, icon, action, id, mode.action());
                let mut button = row.commands();
                let mut action = button.entity(action);
                action.insert(mode);
                if mode == Mode::Favorite {
                    action.with_children(|children| {
                        let badge = selection_mark(children, false);
                        children.commands().entity(badge).insert(Part::Saved);
                    });
                }
            });
        stage.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                right: Val::Px(HIT + 6.),
                bottom: Val::Px(72.),
                padding: UiRect::all(Val::Px(10.)),
                border: UiRect::all(Val::Px(1.)),
                border_radius: BorderRadius::all(Val::Px(8.)),
                display: Display::None,
                ..default()
            },
            ZIndex(3),
            BackgroundColor(theme::PANEL_OPAQUE),
            BorderColor::all(theme::EDGE),
            Text::new(""),
            theme::text(13.),
            TextColor(PAPER),
            PracticeLabel::Details,
            Part::Details,
            TestId::new("HeroSkillDetail"),
            Pickable::IGNORE,
        ));
        stage.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                right: Val::Px(HIT + 6.),
                top: Val::ZERO,
                ..default()
            },
            BackgroundColor(theme::PANEL_OPAQUE),
            Text::new(""),
            theme::text(13.),
            TextColor(theme::GOLD),
            HeroSelectNotice,
            Name::new("HeroSelectNotice"),
            ZIndex(4),
            Pickable::IGNORE,
        ));
    });
}

pub(super) fn sync_abilities(
    state: Res<PracticePickerState>,
    selection: Res<TeamSelection>,
    locale: Option<Res<Locale>>,
    mut commands: Commands,
    previews: Query<Entity, With<PracticePreview>>,
    mut buttons: Query<(
        &SkillSlot,
        &mut widgets::game::AbilityView,
        Entity,
        &mut ButtonStyle,
    )>,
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
    for (slot, mut view, label, mut style) in &mut buttons {
        let ability = &class.abilities()[slot.0];
        if view.ability != Some(ability.id) {
            view.ability = Some(ability.id);
        }
        commands
            .entity(label)
            .insert(AccessibleLabel(data::ability_name(ability).into()));
        ButtonStyle::set_selected(&mut style, state.inspect == Some(slot.0));
    }
}

fn spawn_skin_row(frame: &mut ChildSpawnerCommands, compact: bool, slug: &str) {
    frame
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(70.),
                left: Val::ZERO,
                right: Val::Px(HIT + 6.),
                height: Val::Px(HIT),
                flex_shrink: 0.0,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(12.0)),
                border: UiRect::top(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(theme::PANEL_OPAQUE),
            BorderColor::all(theme::EDGE),
            Part::SkinRow,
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
                    TextColor(PAPER),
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

fn display(visible: bool) -> Display {
    if visible {
        Display::Flex
    } else {
        Display::None
    }
}

fn included(class: HeroClass, filter: Option<Role>) -> bool {
    filter.is_none_or(|role| role == class.primary_role())
}

pub(super) fn sync_selection(
    mut commands: Commands,
    selection: Res<TeamSelection>,
    state: Res<PracticePickerState>,
    locale: Option<Res<Locale>>,
    profile: Option<Res<crate::frontend::card::ProfileCard>>,
    mut portraits: Query<(&PortraitOf, &mut Art)>,
    mut last_filter: Local<Option<Role>>,
    mut roster: Query<&mut ScrollPosition, With<PracticeRoster>>,
    mut cards: Query<(&PracticeHeroCard, &mut Node, &mut ButtonStyle)>,
    mut tabs: Query<(&PracticeRoleTab, &mut ButtonStyle), Without<PracticeHeroCard>>,
    mut labels: Query<(&PracticeLabel, &mut Text)>,
    mut skin_buttons: Query<
        (&mut Pressable, &mut Node),
        (With<PracticeSkinControl>, Without<PracticeHeroCard>),
    >,
    mut actions: Query<
        (&Mode, &mut Pressable, Entity, &mut ButtonStyle),
        (
            Without<PracticeSkinControl>,
            Without<PracticeHeroCard>,
            Without<PracticeRoleTab>,
        ),
    >,
    mut parts: Query<(&Part, &mut Node), (Without<PracticeHeroCard>, Without<PracticeSkinControl>)>,
) {
    if !state.active || (!state.is_changed() && !selection.is_changed() && !locale_changed(&locale))
    {
        return;
    }
    if *last_filter != state.filter {
        for mut scroll in &mut roster {
            scroll.y = 0.;
        }
        *last_filter = state.filter;
    }
    let class = state.favorite.unwrap_or(selection.hero_class);
    let hidden = !included(class, state.filter);
    let mut count = 0;
    for (card, mut node, mut style) in &mut cards {
        let visible = included(card.0, state.filter);
        count += usize::from(visible);
        if node.display != display(visible) {
            node.display = display(visible);
        }
        ButtonStyle::set_selected(&mut style, card.0 == class);
    }
    for (hero, mut art) in &mut portraits {
        art.set_if_neq(Art::portrait(hero.0, hero.0 == class));
    }
    for (tab, mut style) in &mut tabs {
        ButtonStyle::set_selected(&mut style, tab.0 == state.filter);
    }
    for (label, mut text) in &mut labels {
        let value = match label {
            PracticeLabel::Hero => data::hero_name(class).to_owned(),
            PracticeLabel::Role => tr(role_key(Some(class.primary_role()))).to_owned(),
            PracticeLabel::Skin => skin_name(state.selected_skin()).to_owned(),
            PracticeLabel::Style => data::gallery_summary(class).to_owned(),
            PracticeLabel::Count => trf("team.gallery.count", &[("n", &count)]),
            PracticeLabel::Show => trf("team.gallery.show", &[("hero", &data::hero_name(class))]),
            PracticeLabel::Details => state
                .inspect
                .and_then(|i| class.abilities().get(i))
                .map(|skill| {
                    format!(
                        "{}\n{}",
                        data::ability_name(skill),
                        data::ability_desc(skill)
                    )
                })
                .unwrap_or_default(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
    let has_skins = state.skin_count() > 1;
    for (mut button, mut node) in &mut skin_buttons {
        button.disabled = !has_skins;
        node.display = display(has_skins);
    }
    let current_favorite = profile
        .as_ref()
        .is_some_and(|card| card.main_class == class);
    for (mode, mut button, name, mut style) in &mut actions {
        let saved = *mode == Mode::Favorite && current_favorite;
        button.disabled = saved;
        ButtonStyle::set_selected(&mut style, saved || *mode != Mode::Favorite);
        let key = if saved {
            "team.gallery.current_favorite"
        } else {
            mode.action()
        };
        commands.entity(name).insert(AccessibleLabel(format!(
            "{} · {}",
            tr(key),
            data::hero_name(class)
        )));
    }
    for (part, mut node) in &mut parts {
        let visible = match part {
            Part::Mark(hero) => *hero == class,
            Part::Saved => current_favorite,
            Part::Details => state.inspect.is_some(),
            Part::SkinRow => has_skins,
            Part::Filtered => hidden,
            Part::Empty => count == 0,
            _ => continue,
        };
        node.display = display(visible);
    }
}

fn illustration_box(layout: PracticeLayout) -> Node {
    Node {
        position_type: PositionType::Absolute,
        bottom: Val::Px(
            layout.preview_height * (1. - PREVIEW_GROUND_ANCHOR) - layout.art_height * 0.025,
        ),
        width: Val::Px(layout.art_height),
        height: Val::Px(layout.art_height),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn preview_node(height: f32) -> Node {
    Node {
        width: Val::Px(height * PORTRAIT_ASPECT),
        height: Val::Px(height),
        flex_shrink: 0.,
        ..default()
    }
}

pub(super) fn layout(
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    mobile: Option<Res<MobileControls>>,
    mut nodes: Query<(&Part, &mut Node)>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let factor = scale.0.max(0.1);
    let safe = mobile
        .as_deref()
        .filter(|m| m.enabled)
        .map(|m| [m.safe.left, m.safe.right, m.safe.top, m.safe.bottom])
        .unwrap_or([0.; 4])
        .map(|v| v / factor);
    let size = window.resolution.size() / factor;
    let plan = PracticeLayout::new(size, size.y < 600., safe);
    for (part, mut node) in &mut nodes {
        match part {
            Part::Root if node.padding != plan.padding => node.padding = plan.padding,
            Part::Backdrop => {
                let left = Val::Px(plan.offset.x);
                let top = Val::Px(plan.offset.y);
                let width = Val::Px(plan.scene.x);
                let height = Val::Px(plan.scene.y);
                if (node.left, node.top, node.width, node.height) != (left, top, width, height) {
                    node.left = left;
                    node.top = top;
                    node.width = width;
                    node.height = height;
                    node.bottom = Val::Auto;
                    node.right = Val::Auto;
                }
            }
            Part::Stage if node.width != Val::Px(plan.stage_width) => {
                node.width = Val::Px(plan.stage_width)
            }
            Part::Preview if node.height != Val::Px(plan.preview_height) => {
                *node = preview_node(plan.preview_height)
            }
            Part::Illustration => {
                node.set_if_neq(illustration_box(plan));
            }
            Part::Skills => {
                let h = Val::Px((plan.height - 72.).clamp(
                    5. * HIT + 1.,
                    if size.y < 600. {
                        286.
                    } else {
                        plan.height * 0.72
                    },
                ));
                if node.height != h {
                    node.height = h;
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct GridKey(Entity, Vec2, Option<Role>, bool, u32);

/// Use the laid-out viewport, not the root window. It already excludes
/// safe areas, the stage, heading, filters and pager.
pub(super) fn reveal_pick(
    mut commands: Commands,
    state: Res<PracticePickerState>,
    selection: Res<TeamSelection>,
    locale: Option<Res<Locale>>,
    mut last: Local<Option<GridKey>>,
    mut reveal: Local<bool>,
    mut area: Query<
        (
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            &mut ScrollPosition,
            &Children,
        ),
        With<PracticeRoster>,
    >,
    mut cards: Query<(
        &PracticeHeroCard,
        &mut Node,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    mut parts: Query<
        (
            &Part,
            &mut Node,
            Option<&mut Pressable>,
            Option<&mut Text>,
            Entity,
            Option<&mut ButtonStyle>,
        ),
        Without<PracticeHeroCard>,
    >,
) {
    use crate::ui::focus::{node_rect, reveal_delta};
    let Ok((id, node, transform, mut scroll, children)) = area.single_mut() else {
        return;
    };
    let size = node.unrounded_size() * node.inverse_scale_factor();
    if size.min_element() <= 0. {
        return;
    }
    let key = GridKey(
        id,
        size,
        state.filter,
        state.overview,
        locale.as_deref().map_or(0, Locale::generation),
    );
    let changed = *last != Some(key);
    if !changed
        && !*reveal
        && !scroll.is_changed()
        && !state.is_changed()
        && !selection.is_changed()
    {
        return;
    }
    let class = state.favorite.unwrap_or(selection.hero_class);
    let visible = |hero: HeroClass| included(hero, state.filter);
    let count = HeroClass::ALL
        .into_iter()
        .filter(|hero| visible(*hero))
        .count();
    let can_pack = state.filter.is_none()
        && count > 6
        && size.x >= 6. * HIT + 5. * GAP
        && size.y >= 3. * HIT + 2. * GAP;
    let dense = can_pack && state.overview;
    let compact = size.y < 360.;
    let min = if dense {
        HIT
    } else if compact {
        92.
    } else {
        // A tall stage has room for four rows. Choose the width before
        // balancing, so a 4:3 tablet can display the complete named roster.
        ((size.x - 4. * GAP) / 5.).clamp(94., 112.)
    };
    let plan = PortraitGrid::new(size.x, GAP, min, count, if dense { 6 } else { usize::MAX });
    let per_page = if dense {
        3
    } else if plan.rows == 1 && compact {
        1
    } else if compact {
        2
    } else if plan.rows == 4 && size.y >= 424. {
        4
    } else {
        ((size.y + GAP) / 134.).round().max(2.) as usize
    };
    let stride = ((size.y + GAP) / per_page as f32).max(HIT + GAP);
    let row_height = if plan.rows == 1 && compact {
        (stride - GAP).min(158.)
    } else {
        stride - GAP
    };
    let max = (plan.rows as f32 * stride - GAP - size.y).max(0.);
    if changed {
        *last = Some(key);
        *reveal = true;
        let mut i = 0;
        for child in children.iter() {
            if let Ok((hero, mut card, ..)) = cards.get_mut(child)
                && visible(hero.0)
            {
                plan.fit(&mut card, i, row_height);
                i += 1;
            }
        }
    } else if *reveal {
        if visible(class)
            && let Some((_, _, card, pos)) = cards.iter().find(|(hero, ..)| hero.0 == class)
        {
            scroll.y = (scroll.y
                + reveal_delta(
                    node_rect(node, transform),
                    node_rect(card, pos),
                    node.inverse_scale_factor(),
                ))
            .clamp(0., max);
        }
        *reveal = false;
    }
    if scroll.y > max {
        scroll.y = max;
    }
    let row = (scroll.y / stride).round() as usize;
    let paging = max > 0.5;
    for (part, mut node, press, text, label, style) in &mut parts {
        match part {
            Part::Count if changed => node.display = display(size.x >= 344.),
            Part::Caption(hero) if changed => {
                node.display = display(!dense);
                node.height = Val::Px(if compact && data::hero_name(*hero).chars().count() <= 12 {
                    25.
                } else {
                    32.
                });
            }
            Part::Overview if changed => {
                node.display = display(can_pack);
                commands.entity(label).insert(AccessibleLabel(
                    tr(if dense {
                        "team.gallery.large"
                    } else {
                        "team.gallery.overview"
                    })
                    .into(),
                ));
                if let Some(mut style) = style {
                    ButtonStyle::set_selected(&mut style, dense);
                }
            }
            Part::Legend => node.display = display(visible(class) && (!paging || size.x >= 344.)),
            Part::Range => {
                node.display = display(paging);
                if let Some(mut text) = text {
                    let value = format!(
                        "{}–{} / {}",
                        plan.before_row(row) + 1,
                        plan.before_row(row + per_page),
                        count
                    );
                    if text.0 != value {
                        text.0 = value;
                    }
                }
            }
            Part::Page(dir) => {
                node.display = display(paging);
                if let Some(mut button) = press {
                    let disabled = if *dir < 0 {
                        scroll.y < 0.5
                    } else {
                        scroll.y >= max - 0.5
                    };
                    if button.disabled != disabled {
                        button.disabled = disabled;
                    }
                }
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
                        Handle::default(),
                        height < 600.0,
                        Mode::Practice,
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
                assert_eq!(card.flex_grow, 1.);
                assert_eq!(card.flex_shrink, 0.);
                assert_ne!(card.height, Val::Px(48.));
            }
            let mut back = app
                .world_mut()
                .query_filtered::<&Node, With<HeroSelectBackButton>>();
            assert_eq!(back.single(app.world()).unwrap().width, Val::Px(HIT));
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
                        Handle::default(),
                        true,
                        Mode::Practice,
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
        let safe = [38., 38., 0., 21.];
        let layout = PracticeLayout::new(Vec2::new(844., 390.), true, safe);
        assert!(layout.preview_height >= 245.);
        assert!(layout.preview_height * PORTRAIT_ASPECT + HIT <= layout.stage_width);
        assert!(layout.art_height <= layout.preview_height * PORTRAIT_ASPECT);
        assert!(layout.height >= 5. * HIT + 72.);
        let reference = PracticeLayout::new(Vec2::new(2374. / 3., 360.), true, [0.; 4]);
        assert_eq!(reference.height, 324.);
        assert!(reference.preview_height >= 251.);
    }
}
