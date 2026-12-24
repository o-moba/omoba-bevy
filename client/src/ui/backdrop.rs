//! A data refresh can replace a screen's controls without replaying its entrance.
use bevy::{ecs::system::SystemParam, prelude::*};

use super::{
    kit_assets::{Background, CoverImage, KitImage},
    living_background::{self, LivingBands, LivingScene},
    terrace,
    theme::Form,
};

#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum Backdrop {
    Living(LivingScene, LivingBands, Form),
    Terrace,
    Loading,
}

impl Backdrop {
    pub(crate) fn arena(form: Form, desktop_header: f32) -> Self {
        Self::Living(
            LivingScene::Arena,
            LivingBands {
                header: Some(if form == Form::Phone {
                    56.0
                } else {
                    desktop_header
                }),
                footer: None,
            },
            form,
        )
    }

    fn spawn(self, root: &mut ChildSpawnerCommands) {
        let layer = match self {
            Self::Living(scene, bands, form) => {
                let layer = living_background::spawn(root, scene, bands, form);
                if matches!(scene, LivingScene::Victory | LivingScene::Defeat) {
                    root.commands()
                        .entity(layer)
                        .with_children(|p| terrace::layer(p, "sky-haze.png"));
                }
                layer
            }
            Self::Terrace | Self::Loading => {
                let mut layer = root.spawn((terrace::fill(), Pickable::IGNORE));
                if self == Self::Loading {
                    layer.insert((
                        KitImage::background(Background::MenuArena),
                        CoverImage { anchor_y: 0.5 },
                    ));
                } else {
                    layer.insert(terrace::Art::layer("terrace.webp"));
                }
                layer
                    .with_children(|p| terrace::layer(p, "sky-haze.png"))
                    .id()
            }
        };
        root.commands().entity(layer).insert(self);
    }
}

/// Only inherit artwork owned by this screen. Two stacked menus can use
/// the same scene, and neither may take the other's animation or textures.
#[derive(SystemParam)]
pub(crate) struct ScreenRoots<'w, 's, T: Component> {
    roots: Query<'w, 's, (Entity, Option<&'static Children>), With<T>>,
    layers: Query<'w, 's, &'static Backdrop>,
}

impl<T: Component> ScreenRoots<'_, '_, T> {
    pub(crate) fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    pub(crate) fn close(&self, commands: &mut Commands) {
        for (root, _) in &self.roots {
            commands.entity(root).despawn();
        }
    }

    pub(crate) fn rebuild<'a>(
        &self,
        commands: &'a mut Commands,
        marker: T,
        backdrop: Option<Backdrop>,
    ) -> EntityCommands<'a> {
        if let Some(kind) = backdrop
            && let Ok((root, Some(children))) = self.roots.single()
            && let Some(layer) = children
                .iter()
                .find(|&child| self.layers.get(child).ok() == Some(&kind))
        {
            // Reparenting a live layer can lose a frame of its layout on
            // Android. Keep its entire ancestry and replace just the controls.
            for child in children.iter().filter(|&child| child != layer) {
                commands.entity(child).despawn();
            }
            let mut screen = commands.entity(root);
            screen.insert(marker);
            return screen;
        }
        self.close(commands);
        let mut screen = commands.spawn(marker);
        if let Some(backdrop) = backdrop {
            screen.with_children(|root| backdrop.spawn(root));
        }
        screen
    }
}

#[cfg(test)]
pub(crate) fn single_layer(app: &mut App) -> Entity {
    let world = app.world_mut();
    let (layer, owner) = world
        .query_filtered::<(Entity, &ChildOf), With<Backdrop>>()
        .single(world)
        .unwrap();
    assert_eq!(world.get::<Children>(owner.parent()).unwrap()[0], layer);
    layer
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[derive(Component)]
    struct Panel;

    fn refresh(mut commands: Commands, roots: ScreenRoots<Panel>) -> Entity {
        roots
            .rebuild(&mut commands, Panel, Some(Backdrop::Terrace))
            .id()
    }

    #[test]
    fn lookup_is_scoped_to_the_owner_and_independent_of_sibling_order() {
        let mut world = World::new();
        let other = world.spawn_empty().id();
        let other_art = world.spawn((Backdrop::Terrace, ChildOf(other))).id();
        let panel = world.spawn(Panel).id();
        let old = world.spawn(ChildOf(panel)).id();
        let art = world.spawn((Backdrop::Terrace, ChildOf(panel))).id();
        let last = world.spawn(ChildOf(panel)).id();
        assert_eq!(world.run_system_once(refresh).unwrap(), panel);
        assert_eq!(
            world
                .get::<Children>(panel)
                .unwrap()
                .iter()
                .collect::<Vec<_>>(),
            [art]
        );
        assert_eq!(world.get::<ChildOf>(other_art).unwrap().parent(), other);
        assert!(world.get_entity(old).is_err() && world.get_entity(last).is_err());
    }
}
