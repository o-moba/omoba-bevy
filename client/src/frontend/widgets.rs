//! Layout nodes shared by the front-end screens: the screen root, panel
//! strips, headings and labels, and the phone readability pass.
//!
//! Buttons and tiles are kit widgets (`crate::ui::widgets::{screen_button,
//! screen_tile}`) carrying a typed `UiAction`; the palette is
//! `crate::ui::theme`.
// i18n-strict

use bevy::prelude::*;

use super::AppScreen;
use crate::ui::theme::{BACKDROP, IVORY, SCREEN_Z};
use crate::ui::widgets::{MenuControl, MenuTypography};

pub struct FrontendWidgetsPlugin;

impl Plugin for FrontendWidgetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (
                adapt_phone_menu_readability.before(bevy::ui::UiSystems::Layout),
                fit_single_line_labels
                    .after(adapt_phone_menu_readability)
                    .after(crate::i18n::I18nSystems::Font)
                    .before(bevy::ui::UiSystems::Layout),
            ),
        );
    }
}

/// Single-span text. Keep the original only while it is elided. On a wider
/// layout (or new font), the shaper gets the full source again.
#[derive(Component)]
#[require(LabelFit)]
pub(crate) struct FittedLabel;

#[derive(Component, Default)]
struct LabelFit {
    original: Option<String>,
    width: f32,
    scale: f32,
}

fn fit_single_line_labels(
    mut labels: Query<(
        &mut Text,
        &mut LabelFit,
        Ref<TextFont>,
        Ref<bevy::text::TextLayoutInfo>,
        &bevy::text::ComputedTextBlock,
        Ref<ComputedNode>,
    )>,
) {
    for (mut text, mut fit, font, layout, block, node) in &mut labels {
        // A data or locale writer has replaced the source. The glyphs still
        // describe the previous frame, so wait for the new shaped line.
        if text.is_changed() {
            fit.original = None;
            continue;
        }
        if !layout.is_changed() && !node.is_changed() && !font.is_changed() {
            continue;
        }
        let width = node.size().x;
        if fit.original.is_some()
            && (width > fit.width + 0.5 || font.is_changed() || layout.scale_factor != fit.scale)
        {
            text.0 = fit.original.take().unwrap();
            continue;
        }
        if width <= 2. || layout.glyphs.is_empty() {
            continue;
        }
        let shaped = block.buffer();
        let available = width - 2.;
        if shaped.width() <= available {
            continue;
        }

        // Measure clusters in the actual typeface. Reserve one em for the
        // ellipsis. Never guess width from script or drop a byte of UTF-8.
        let Some(line) = shaped.lines().next() else {
            continue;
        };
        let mut end = 0;
        let mut used = 0.;
        'runs: for run in line.runs() {
            for cluster in run.clusters() {
                used += cluster.advance();
                if used + run.font_size() > available {
                    break 'runs;
                }
                end = cluster.text_range().end;
            }
        }
        let source = text.0.strip_suffix('…').unwrap_or(&text.0);
        if end >= source.len() || !source.is_char_boundary(end) {
            continue;
        }
        let mut short = source[..end].trim_end().to_owned();
        short.push('…');
        if fit.original.is_none() {
            fit.original = Some(std::mem::replace(&mut text.0, short));
        } else {
            text.0 = short;
        }
        fit.width = width;
        fit.scale = layout.scale_factor;
    }
}

/// Applies the `metric` policy to front-end labels and controls: phone
/// minimums for fonts and touch targets, the designed sizes on desktop.
fn adapt_phone_menu_readability(
    mobile: Option<Res<crate::mobile_controls::MobileControls>>,
    scale: Res<UiScale>,
    mut labels: Query<(&MenuTypography, &mut TextFont)>,
    mut buttons: Query<(&MenuControl, &mut Node)>,
) {
    use crate::ui::theme::metric;
    let form = metric::Form::from_mobile(mobile.as_deref());
    for (typography, mut font) in &mut labels {
        let size = metric::menu_font(form, typography.size, typography.heading, scale.0);
        if font.font_size != size.into() {
            font.font_size = size.into();
        }
    }
    for (control, mut node) in &mut buttons {
        let height = metric::menu_control_height(form, control.height, scale.0);
        if node.height != Val::Px(height) {
            node.height = Val::Px(height);
        }
        if node.min_height != Val::Px(height) {
            node.min_height = Val::Px(height);
        }
        if node.flex_shrink != 0.0 {
            node.flex_shrink = 0.0;
        }
    }
}

/// Full-screen opaque root for a menu screen. Despawned automatically when the
/// screen is left.
pub fn screen_root(screen: AppScreen, name: &str) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            bottom: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(28.0)),
            row_gap: Val::Px(16.0),
            ..default()
        },
        BackgroundColor(BACKDROP),
        ZIndex(SCREEN_Z),
        bevy::state::state_scoped::DespawnOnExit(screen),
        Name::new(name.to_owned()),
    )
}

/// A front-end heading; `text` is a literal or a `crate::i18n::Localized` key.
pub fn heading(text: impl crate::i18n::UiLabel, size: f32) -> impl Bundle {
    (
        text.into_text(),
        TextFont {
            font_size: (size).into(),
            ..default()
        },
        crate::ui::theme::TextStyle::keep_case(crate::ui::tokens::TextRole::Heading),
        crate::ui::theme::PhoneSized,
        TextColor(IVORY),
        MenuTypography {
            size,
            heading: true,
        },
    )
}

/// A front-end label; `text` is a literal or a `crate::i18n::Localized` key.
pub fn label(text: impl crate::i18n::UiLabel, size: f32, color: Color) -> impl Bundle {
    crate::ui::widgets::screen_label(text, size, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_names_recover_on_resize_and_never_restore_stale_player_text() {
        let mut app = App::new();
        crate::ui::test_id::harness::install_layout(&mut app, 791., 360.);
        app.add_plugins(FrontendWidgetsPlugin);
        let font = app
            .world_mut()
            .resource_mut::<Assets<Font>>()
            .add(Font::from_bytes(
                include_bytes!("../../assets/ui/Inter.ttf").to_vec(),
            ));
        let full = "WWWWWWWWWWWWWW#5123";
        let label = app
            .world_mut()
            .spawn((
                Text::new(full),
                FittedLabel,
                TextLayout::no_wrap(),
                TextFont {
                    font: font.into(),
                    font_size: 16.0.into(),
                    ..default()
                },
                Node {
                    width: Val::Px(88.),
                    ..default()
                },
            ))
            .id();
        app.finish();
        app.cleanup();
        let settle = |app: &mut App| {
            for _ in 0..5 {
                app.update()
            }
            app.world().get::<Text>(label).unwrap().0.clone()
        };
        let short = settle(&mut app);
        assert!(short.ends_with('…') && short.len() < full.len(), "{short}");
        assert_eq!(settle(&mut app), short);
        app.world_mut().get_mut::<Node>(label).unwrap().width = Val::Px(440.);
        assert_eq!(settle(&mut app), full);
        app.world_mut().get_mut::<Node>(label).unwrap().width = Val::Px(88.);
        assert_eq!(settle(&mut app), short);
        app.world_mut().get_mut::<Text>(label).unwrap().0 = "Pip".into();
        app.world_mut().get_mut::<Node>(label).unwrap().width = Val::Px(440.);
        assert_eq!(settle(&mut app), "Pip");
    }
}
