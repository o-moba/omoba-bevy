//! Opt-in native QA harnesses, compiled only with the `qa` cargo feature
//! (on by default, so `cargo run -p client`, the packaging scripts and the
//! capture scripts see no difference). Every harness is dormant unless its
//! environment variable is set; `docs/ARCHITECTURE.md` lists them.
//!
//! [`QaPlugins`] is added after the production groups. Its plugins override
//! `WinitSettings` with `continuous()` and `FrontendQaPlugin`/`AvatarQaPlugin`
//! insert `ScreenDriverPaused(true)`, which is correct after `FrontendPlugin`'s
//! `init_resource` (the order they had before the groups).

use bevy::app::{PluginGroup, PluginGroupBuilder};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

mod account_region_qa;
pub(crate) mod animation_qa;
mod audio_qa;
mod beta_ui_qa;
mod boot_qa;
mod career_visual_qa;
mod combat_polish_qa;
mod combat_qa;
mod creator_loop_qa;
mod dagger_qa;
mod demo_qa;
mod equipped_skills_qa;
mod fair_play_qa;
mod forest_pickup_qa;
mod frontend_flow_qa;
mod frontend_qa;
mod help_qa;
mod map_qa;
mod navigation_qa;
mod offline_qa;
pub(crate) mod offscreen;
mod ranked_fixture;
mod record_qa;
mod result_qa;
mod roster_qa;
mod sdk_pack_qa;
mod social_qa;
pub(crate) mod sponsorship_qa;
mod standard_kits_qa;
mod supporter;
mod supporter_world;
mod targeting_qa;
mod team_vision_qa;
mod ui_gallery;
mod vfx_occupancy;
mod visual_qa;

/// The env-triggered QA plugins, in the order `main` added them before the
/// groups. `VisualQaPlugin` nests `BetaUiQaPlugin` and `NavigationQaPlugin`,
/// `FrontendQaPlugin` nests `AvatarQaPlugin` and `FrontendFlowQaPlugin`. The
/// Supporter harnesses drive `SupporterPlugin`'s resources, so a build without
/// Supporter (which has no such plugin) disables them too.
pub(crate) struct QaPlugins;

impl PluginGroup for QaPlugins {
    fn build(self) -> PluginGroupBuilder {
        let group = PluginGroupBuilder::start::<Self>()
            .add(offscreen::OffscreenQaPlugin)
            .add(frontend_qa::FrontendQaPlugin)
            .add(visual_qa::VisualQaPlugin)
            .add(social_qa::SocialQaPlugin)
            .add(sdk_pack_qa::SdkPackQaPlugin)
            .add(creator_loop_qa::CreatorLoopQaPlugin)
            .add(supporter::SupporterQaPlugin)
            .add(supporter_world::SupporterWorldQaPlugin)
            .add(team_vision_qa::TeamVisionQaPlugin)
            .add(audio_qa::AudioQaPlugin)
            .add(offline_qa::OfflineQaPlugin)
            .add(career_visual_qa::CareerVisualQaPlugin)
            .add(map_qa::MapQaPlugin)
            .add(combat_qa::CombatQaPlugin)
            .add(combat_polish_qa::CombatPolishQaPlugin)
            .add(vfx_occupancy::VfxOccupancyQaPlugin)
            .add(standard_kits_qa::StandardKitsQaPlugin)
            .add(roster_qa::RosterQaPlugin)
            .add(forest_pickup_qa::ForestPickupQaPlugin)
            .add(targeting_qa::TargetingQaPlugin)
            .add(record_qa::RecordQaPlugin)
            .add(demo_qa::DemoQaPlugin)
            .add(dagger_qa::DaggerQaPlugin)
            .add(equipped_skills_qa::EquippedSkillsQaPlugin)
            .add(fair_play_qa::FairPlayQaPlugin)
            .add(result_qa::ResultQaPlugin)
            .add(ui_gallery::UiGalleryPlugin)
            .add(help_qa::HelpQaPlugin)
            .add(boot_qa::BootQaPlugin)
            .add(account_region_qa::AccountRegionQaPlugin);
        if crate::account_region::features().supporter {
            group
        } else {
            group
                .disable::<supporter::SupporterQaPlugin>()
                .disable::<supporter_world::SupporterWorldQaPlugin>()
        }
    }
}

/// A node's label in QA lookups and dumps: the `TestId` of a kit control,
/// otherwise its `Name` (layout nodes); see [`crate::ui::test_id::NodeKey`].
pub(crate) use crate::ui::test_id::NodeKey as QaName;

/// Harness presses by `TestId`. Every button a harness presses is a UI-kit
/// button, so the press is a `SyntheticPress`, which the recognizer turns
/// into exactly one activation in desktop and touch mode alike (and which a
/// modal in front blocks, like a real tap).
#[derive(SystemParam)]
pub(crate) struct TestIdPresses<'w, 's> {
    buttons: Query<'w, 's, (Entity, &'static crate::ui::TestId), With<crate::ui::Pressable>>,
    presses: MessageWriter<'w, crate::ui::SyntheticPress>,
    modes: Option<Res<'w, crate::frontend::home::ModeMenu>>,
}

impl TestIdPresses<'_, '_> {
    /// Presses every button whose id satisfies `wanted`; true if any did.
    pub(crate) fn press_where(&mut self, mut wanted: impl FnMut(&str) -> bool) -> bool {
        let mut pressed = false;
        for (entity, id) in &self.buttons {
            if wanted(id.as_str()) {
                pressed = true;
                self.presses.write(crate::ui::SyntheticPress(entity));
            }
        }
        pressed
    }

    pub(crate) fn play_mode(&mut self, target: &'static str) {
        if let Some(modes) = self.modes.as_ref() {
            self.press(modes.next_button(target));
        }
    }

    /// Presses the button with id `wanted`, if it is on screen.
    pub(crate) fn press(&mut self, wanted: &str) -> bool {
        self.press_where(|id| id == wanted)
    }
}

/// Advance only when Play has been pressed. The intermediate frames open the
/// sheet and select the requested mode through the normal gesture dispatcher.
fn play_mode(world: &mut World, target: &'static str) -> bool {
    let Some(modes) = world.get_resource::<crate::frontend::home::ModeMenu>() else {
        return false;
    };
    let id = modes.next_button(target);
    let entity = world
        .query_filtered::<(Entity, &crate::ui::TestId, &ComputedNode), With<crate::ui::Pressable>>()
        .iter(world)
        .find(|(_, test, node)| test.as_str() == id && node.size().min_element() > 0.)
        .map(|(entity, _, _)| entity);
    if let Some(entity) = entity {
        world.write_message(crate::ui::SyntheticPress(entity));
        id == "HomePlay"
    } else {
        false
    }
}
