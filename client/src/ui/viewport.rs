//! Window dimensions and device gutters are logical pixels. A Bevy `Val::Px`
//! lives in UI units. Do the conversion once, with the same scale for both.
use super::theme::metric;
use crate::mobile_controls::{MobileControls, MobileSafeInsets};
use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};

/// Shared source for ordinary menu panels. Stage artwork uses MenuCanvas,
/// since it has an authored coordinate system of its own.
#[derive(SystemParam)]
pub(crate) struct MenuViewport<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    scale: Option<Res<'w, UiScale>>,
    mobile: Option<Res<'w, MobileControls>>,
}

impl MenuViewport<'_, '_> {
    pub fn window(&self) -> Option<&Window> {
        self.windows.single().ok()
    }

    pub fn current(&self) -> Viewport {
        let safe = self
            .mobile
            .as_deref()
            .filter(|m| m.enabled)
            .map(|m| m.safe)
            .unwrap_or_default();
        Viewport::new(self.window(), self.scale.as_deref(), safe)
    }
}

/// Modal geometry must be computed using the scale chosen for this frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ScaleMenus;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Viewport {
    pub size: Vec2,
    pub safe: MobileSafeInsets,
}

impl Viewport {
    pub fn new(window: Option<&Window>, scale: Option<&UiScale>, safe: MobileSafeInsets) -> Self {
        let size = window.map_or(Vec2::from(metric::REFERENCE), Window::size);
        let units = metric::ui_scale(scale.map_or(1., |s| s.0));
        Self {
            size: size / units,
            safe: MobileSafeInsets {
                left: safe.left / units,
                right: safe.right / units,
                top: safe.top / units,
                bottom: safe.bottom / units,
            },
        }
    }

    pub fn available(self) -> Vec2 {
        (self.size
            - Vec2::new(
                self.safe.left + self.safe.right,
                self.safe.top + self.safe.bottom,
            ))
        .max(Vec2::ZERO)
    }

    pub fn padding(self, extra: f32) -> UiRect {
        UiRect {
            left: Val::Px(self.safe.left + extra),
            right: Val::Px(self.safe.right + extra),
            top: Val::Px(self.safe.top + extra),
            bottom: Val::Px(self.safe.bottom + extra),
        }
    }
}

/// Fit an authored menu to the window around its centre. The home stage can
/// extend into unused space. Fixed layouts keep their original aspect ratio.
pub(crate) struct MenuCanvas {
    pub size: Vec2,
    pub fit: f32,
    pub node: Node,
    pub transform: UiTransform,
}

impl MenuCanvas {
    pub const PHONE: Vec2 = Vec2::new(844., 390.);

    pub fn fit(window: Vec2, scale: f32, reference: Vec2, extend_width: Option<f32>) -> Self {
        let scale = metric::ui_scale(scale);
        let fit = (window / reference).min_element().max(0.1);
        let size = extend_width.map_or(reference, |max_width| {
            Vec2::new((window.x / fit).min(max_width), window.y / fit)
        });
        let origin = (window / scale - size) * 0.5;
        Self {
            size,
            fit,
            node: Node {
                position_type: PositionType::Absolute,
                left: Val::Px(origin.x),
                top: Val::Px(origin.y),
                width: Val::Px(size.x),
                height: Val::Px(size.y),
                ..default()
            },
            transform: UiTransform::from_scale(Vec2::splat(fit / scale)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_applies_to_the_viewport_and_asymmetric_gutters_once() {
        let window = Window {
            resolution: (1600, 900).into(),
            ..default()
        };
        let safe = MobileSafeInsets {
            left: 60.,
            right: 20.,
            top: 4.,
            bottom: 32.,
        };
        let view = Viewport::new(Some(&window), Some(&UiScale(2.)), safe);
        assert_eq!(view.available(), Vec2::new(760., 432.));
        assert_eq!(view.padding(8.).left, Val::Px(38.));
        assert_eq!(view.padding(8.).bottom, Val::Px(24.));
        assert!(
            Viewport::new(None, Some(&UiScale(0.)), safe)
                .size
                .is_finite()
        );
    }
}
