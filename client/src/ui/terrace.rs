//! Layers shared with the clickable mirror (prototypes/ui-mirror/bake-skin.cjs).
//! Text, selection, preview gestures and hit boxes belong to the native widgets.
use super::Button;
use super::{Pressable, TestId, UiAction, action::UiActionT};
use bevy::prelude::*;
use shared::HeroClass;

pub(crate) const GOLD: Color = Color::srgb(1., 0.864, 0.553);
pub(crate) const PAPER: Color = Color::srgb(1., 0.964, 0.86);
pub(crate) const INK: Color = Color::srgb(0.027, 0.106, 0.165);
pub(crate) const MINT: Color = Color::srgb(0.455, 1., 0.89);

#[derive(Clone, Copy)]
pub(crate) enum Glyph {
    Heroes,
    Wardrobe,
    Book,
    Party,
    Rank,
    Arena,
    Swords,
    Signal,
    Gem,
    Coin,
    Recall,
    Star = 12,
    Next,
    Up,
    Account,
    Info,
    Menu,
    Face,
    Check,
    Back,
    Dense,
    Score = 23,
}

#[derive(Component, Clone, Copy, PartialEq)]
#[require(ImageNode)]
pub(crate) struct Art(&'static str, Option<Rect>, Color);

impl Art {
    pub(crate) fn layer(file: &'static str) -> Self {
        Self(file, None, Color::WHITE)
    }
    fn cell(
        file: &'static str,
        index: usize,
        columns: usize,
        width: f32,
        height: f32,
        tint: Color,
    ) -> Self {
        let min = Vec2::new(
            (index % columns) as f32 * width,
            (index / columns) as f32 * height,
        );
        Self(
            file,
            Some(Rect {
                min,
                max: min + Vec2::new(width, height),
            }),
            tint,
        )
    }
    pub(crate) fn combat(index: usize) -> Self {
        Self::cell("cast-discs.png", index, 6, 96., 96., Color::WHITE)
    }
    fn roster_index(class: HeroClass) -> usize {
        HeroClass::ALL
            .iter()
            .position(|c| *c == class)
            .expect("hero catalogue")
    }
    pub(crate) fn figure(class: HeroClass) -> Self {
        Self::cell(
            "roster-figures.png",
            Self::roster_index(class),
            4,
            368.,
            184.,
            Color::WHITE,
        )
    }
    pub(crate) fn portrait(class: HeroClass, selected: bool) -> Self {
        Self::cell(
            "portraits.png",
            Self::roster_index(class) + usize::from(selected) * HeroClass::ALL.len(),
            6,
            200.,
            184.,
            Color::WHITE,
        )
    }
    pub(crate) fn glyph(id: Glyph, tint: Color) -> Self {
        Self::cell("glyphs.png", id as usize, 8, 96., 96., tint)
    }
}

pub(super) fn resolve(
    assets: Option<Res<AssetServer>>,
    mut sprites: Query<(&Art, &mut ImageNode), Changed<Art>>,
) {
    let Some(assets) = assets else { return };
    for (art, mut image) in &mut sprites {
        image.image = assets.load(format!("ui/terrace/{}", art.0));
        image.image_mode = NodeImageMode::Stretch;
        image.rect = art.1;
        image.color = art.2;
    }
}

pub(crate) fn fill() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::ZERO,
        top: Val::ZERO,
        width: Val::Percent(100.),
        height: Val::Percent(100.),
        ..default()
    }
}
pub(crate) fn icon(glyph: Glyph, side: f32, color: Color) -> impl Bundle {
    (
        Node {
            width: Val::Px(side),
            height: Val::Px(side),
            flex_shrink: 0.,
            ..default()
        },
        Art::glyph(glyph, color),
        Pickable::IGNORE,
    )
}
pub(crate) fn layer(root: &mut ChildSpawnerCommands, file: &'static str) {
    root.spawn((fill(), Art::layer(file), Pickable::IGNORE));
}

/// Light from the top left like the mirror's --tc-window. Drawn natively
/// for panels whose contents drive the size (no image intrinsic dimensions).
pub(crate) fn window_wash() -> BackgroundGradient {
    use super::tokens::color;
    BackgroundGradient::from(LinearGradient::new(
        155f32.to_radians(),
        vec![
            ColorStop::percent(color::SURFACE_2, 0.),
            ColorStop::percent(color::SURFACE_1_OPAQUE, 48.),
            ColorStop::percent(color::SURFACE_0, 100.),
        ],
    ))
}

#[derive(Component)]
pub(crate) struct Enamel;
pub(crate) fn button<T: UiActionT>(node: Node, action: T, id: impl Into<TestId>) -> impl Bundle {
    (
        Button,
        node,
        UiAction(action),
        id.into(),
        Enamel,
        UiTransform::IDENTITY,
    )
}

pub(crate) fn disc(root: &mut ChildSpawnerCommands, glyph: Glyph, side: f32, tint: Color) {
    root.spawn((
        Node {
            width: Val::Px(side),
            height: Val::Px(side),
            border_radius: BorderRadius::MAX,
            border: UiRect::all(Val::Px(1.)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::percent(Color::srgb(0.08, 0.24, 0.31), 0.),
            ColorStop::percent(INK, 100.),
        ])),
        BorderColor::all(GOLD.with_alpha(0.84)),
        Pickable::IGNORE,
    ))
    .with_child(icon(glyph, side * 0.51, tint));
}
#[allow(clippy::type_complexity)]
pub(super) fn feedback(
    mut buttons: Query<
        (
            &Interaction,
            &Pressable,
            &mut UiTransform,
            Option<&mut ImageNode>,
        ),
        (With<Enamel>, Or<(Changed<Pressable>, Changed<Interaction>)>),
    >,
) {
    for (interaction, press, mut transform, art) in &mut buttons {
        transform.scale = Vec2::splat(match press.effective(*interaction) {
            Interaction::Pressed => 0.96,
            Interaction::Hovered => 1.02,
            Interaction::None => 1.,
        });
        if let Some(mut art) = art {
            art.color = if press.disabled {
                Color::srgb(0.62, 0.64, 0.68)
            } else {
                Color::WHITE
            };
        }
    }
}
