//! The client's plugin groups. `main` inserts `PlayerVisualMode`, then adds
//! `NetPlugins`, `UiPlugins`, `GameplayPlugins`, `DebugPlugins`,
//! `PresentationPlugins` and,
//! with the `qa` feature, `qa::QaPlugins`, in that order.
//!
//! Only the order of `Plugin::build` calls follows from this file; system
//! ordering is declared inside the plugins and is unchanged. Build-time
//! dependencies (a `build` that reads a resource another `build` inserted):
//! - `UiKitPlugin` inserts `UiPlatform` (unless present), which
//!   `MobileControlsPlugin` reads to decide `MobileControls::enabled`, which
//!   `MobileUiPlugin` reads to decide whether to register at all. The three
//!   stay first in `UiPlugins`, in that order.
//! - `FrontendPlugin` (`UiPlugins`) initialises `ScreenDriverPaused`, which the
//!   frontend QA harnesses (`QaPlugins`, later) overwrite with `true`.
//! - The QA harnesses override `WinitSettings` with `continuous()`, after
//!   `platform::configure_app` and `DefaultPlugins`.
//!
//! Default clients register the union of regional plugins so first confirmation
//! can bind either region without rebuilding the app. Runtime conditions stop
//! inactive integrations, including every Ekza call while unbound or in RU.
//! The group helpers still accept feature/provider sets for isolated market tests.

use bevy::app::{PluginGroup, PluginGroupBuilder};
use shared::market::{Features, PaymentProvider};

use crate::{
    battlefield_atmosphere::BattlefieldAtmospherePlugin,
    bosses::BossesPlugin,
    camera::CameraPlugin,
    career::CareerPlugin,
    career_identity::CareerIdentityPlugin,
    combat::CombatPlugin,
    combat_feedback::CombatFeedbackPlugin,
    combat_visuals::CombatVisualsPlugin,
    debug::{DebugAccessPlugin, DebugConsolePlugin, GodModePlugin, PracticeSandboxPlugin},
    decor::DecorPlugin,
    edge_hud::EdgeHudPlugin,
    frontend::FrontendPlugin,
    game_audio::GameAudioPlugin,
    game_state::GameStateUiPlugin,
    game_vfx::GameVfxPlugin,
    gamepad::GamepadPlugin,
    help_overlay::HelpOverlayPlugin,
    input_context::InputContextPlugin,
    jungle::JungleVisualsPlugin,
    map_visuals::MapVisualsPlugin,
    maps::MapsPlugin,
    match_hud::MatchHudPlugin,
    match_service::MatchServicePlugin,
    minimap::MinimapPlugin,
    minions::MinionVisualsPlugin,
    mobile_controls::MobileControlsPlugin,
    mobile_ui::MobileUiPlugin,
    model_scale::ModelScalePlugin,
    net::NetworkingPlugin,
    party::PartyPlugin,
    pause_menu::PauseMenuPlugin,
    persistence::ClientPersistencePlugin,
    player::PlayerPlugin,
    presentation2d::Presentation2dPlugin,
    presentation3d::Presentation3dPlugin,
    projectile_visuals::ProjectileVisualsPlugin,
    reaction_visuals::ReactionVisualsPlugin,
    sandbox::SandboxPlugin,
    shop::ShopPlugin,
    social::SocialPlugin,
    sprite::SpriteVisualsPlugin,
    supporter::{MatchAuraPlugin, SupporterPlugin},
    supporter_storekit::SupporterStoreKitPlugin,
    team::TeamSelectPlugin,
    team_vision::TeamVisionPlugin,
    ui::UiKitPlugin,
    verdant3d::Verdant3dPlugin,
    world::SetupPlugin,
    world2d::World2dPlugin,
};

/// The legal gate, preferences, the server session, the match service and
/// the career identity. `LegalPlugin` comes first: its acceptance decides
/// whether the boot opens any region traffic (LR-06).
pub(crate) struct NetPlugins;

impl PluginGroup for NetPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(crate::account_region::AccountRegionPlugin)
            .add(crate::legal::LegalPlugin)
            .add(ClientPersistencePlugin)
            .add(NetworkingPlugin)
            .add(crate::update::ClientUpdatePlugin)
            .add(MatchServicePlugin)
            .add(CareerIdentityPlugin)
    }
}

/// Map layout, input context, the local hero and combat input.
pub(crate) struct GameplayPlugins;

impl PluginGroup for GameplayPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(MapsPlugin)
            .add(InputContextPlugin)
            .add(PlayerPlugin)
            .add(CombatPlugin)
            .add(GamepadPlugin)
    }
}

/// The debug tooling: the Combat Test panel (`sandbox`), the debug access
/// state and toggle re-send, the pause-menu tools page, the debug HUD
/// toggles and the on-screen console (`crate::debug`).
pub(crate) struct DebugPlugins;

impl PluginGroup for DebugPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(SandboxPlugin)
            .add(DebugAccessPlugin)
            .add(PracticeSandboxPlugin)
            .add(GodModePlugin)
            .add(DebugConsolePlugin)
    }
}

/// Everything that draws or plays the world. Both render backends are always
/// added; their systems run under `sprite::in_sprite2d()`/`in_models3d()`
/// because 2D resources (`SpriteVisualAssets`, `MapVisualRegistry`) are read in
/// both modes.
pub(crate) struct PresentationPlugins;

impl PluginGroup for PresentationPlugins {
    fn build(self) -> PluginGroupBuilder {
        presentation_plugins(Features {
            ekza: true,
            supporter: true,
            vk_sign_in: true,
        })
    }
}

/// [`PresentationPlugins`] of a build with `features`.
fn presentation_plugins(features: Features) -> PluginGroupBuilder {
    let group = PluginGroupBuilder::start::<PresentationPlugins>()
        // Shared by both backends. The clock comes first: the effect,
        // feedback, particle and projectile plugins below read it.
        .add(crate::vfx_clock::VfxClockPlugin)
        .add(CameraPlugin)
        .add(crate::dash_preview::DashPreviewPlugin)
        .add(crate::recall::RecallPlugin)
        .add(SetupPlugin)
        .add(ModelScalePlugin)
        .add(CombatVisualsPlugin)
        .add(crate::skill_presentation::SkillPresentationPlugin)
        .add(crate::held_weapons::HeldWeaponsPlugin)
        .add(CombatFeedbackPlugin)
        .add(GameVfxPlugin)
        .add(ReactionVisualsPlugin)
        .add(TeamVisionPlugin)
        .add(GameAudioPlugin)
        .add(MapVisualsPlugin)
        // 2D sprite backend.
        .add(SpriteVisualsPlugin)
        .add(Presentation2dPlugin)
        .add(World2dPlugin)
        // 3D model backend.
        .add(Presentation3dPlugin)
        .add(Verdant3dPlugin)
        .add(crate::sponsorship::SponsorshipPlugin)
        .add(DecorPlugin)
        .add(JungleVisualsPlugin)
        .add(MinionVisualsPlugin)
        .add(BossesPlugin)
        .add(ProjectileVisualsPlugin)
        .add(BattlefieldAtmospherePlugin);
    if features.ekza {
        group
    } else {
        group.disable::<crate::sponsorship::SponsorshipPlugin>()
    }
}

/// Screens, HUD, menus and overlays. `UiKitPlugin` → `MobileControlsPlugin` →
/// `MobileUiPlugin` is a build-time chain (see the module docs).
pub(crate) struct UiPlugins;

impl PluginGroup for UiPlugins {
    fn build(self) -> PluginGroupBuilder {
        ui_plugins(
            Features {
                ekza: true,
                supporter: true,
                vk_sign_in: true,
            },
            &[
                PaymentProvider::Apple,
                PaymentProvider::Solana,
                PaymentProvider::YooKassa,
            ],
        )
    }
}

/// [`UiPlugins`] of a build with `features` selling through `providers`.
fn ui_plugins(features: Features, providers: &[PaymentProvider]) -> PluginGroupBuilder {
    ui_plugins_for(features, providers, cfg!(target_os = "ios"))
}

fn ui_plugins_for(
    features: Features,
    providers: &[PaymentProvider],
    ios: bool,
) -> PluginGroupBuilder {
    let match_auras = features.supporter;
    let features = crate::account_region::client_features(features, ios);
    let group = PluginGroupBuilder::start::<UiPlugins>()
        .add(UiKitPlugin)
        .add(crate::connection_profile::ConnectionProfilePlugin)
        .add(crate::render_settings::RenderSettingsPlugin)
        .add(MobileControlsPlugin)
        .add(MobileUiPlugin)
        .add(FrontendPlugin)
        .add(crate::frontend::boot::BootSplashPlugin)
        .add(TeamSelectPlugin)
        .add(crate::face_picture::FacePicturePlugin)
        .add(GameStateUiPlugin)
        .add(crate::hud_layout::HudLayoutPlugin)
        .add(crate::contour_badge::ContourBadgePlugin)
        .add(MatchHudPlugin)
        .add(EdgeHudPlugin)
        .add(MinimapPlugin)
        .add(ShopPlugin)
        .add(HelpOverlayPlugin)
        .add(PauseMenuPlugin)
        .add(crate::phone_layout_preview::PhoneLayoutPreviewPlugin)
        .add(SocialPlugin)
        .add(PartyPlugin)
        .add(CareerPlugin)
        .add(MatchAuraPlugin)
        .add(SupporterPlugin)
        .add(SupporterStoreKitPlugin);
    let group = if match_auras {
        group
    } else {
        group.disable::<MatchAuraPlugin>()
    };
    let group = if features.supporter {
        group
    } else {
        group.disable::<SupporterPlugin>()
    };
    if features.supporter && shared::market::sells(providers, PaymentProvider::Apple) {
        group
    } else {
        group.disable::<SupporterStoreKitPlugin>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::market::Market;

    fn market_ui(market: Market, features: Features) -> PluginGroupBuilder {
        ui_plugins(features, shared::market::providers_of(market, features))
    }

    #[test]
    fn ios_keeps_match_auras_without_supporter_controls_or_storekit() {
        for market in [Market::Global, Market::Ru, Market::Cn] {
            let features = market.default_features();
            let ui = ui_plugins_for(
                features,
                shared::market::providers_of(market, features),
                true,
            );
            assert_eq!(ui.enabled::<MatchAuraPlugin>(), features.supporter);
            assert!(!crate::account_region::client_features(features, true).supporter);
            assert!(!ui.enabled::<SupporterPlugin>());
            assert!(!ui.enabled::<SupporterStoreKitPlugin>());
            assert!(ui.enabled::<CareerPlugin>());
        }
    }

    #[test]
    fn free_markets_register_no_ekza_placements_and_no_supporter_store() {
        let global = Market::Global.default_features();
        assert!(presentation_plugins(global).enabled::<crate::sponsorship::SponsorshipPlugin>());
        let ui = market_ui(Market::Global, global);
        assert!(ui.enabled::<SupporterPlugin>() && ui.enabled::<SupporterStoreKitPlugin>());
        for market in [Market::Ru, Market::Cn] {
            let features = market.default_features();
            let presentation = presentation_plugins(features);
            assert!(presentation.contains::<crate::sponsorship::SponsorshipPlugin>());
            assert!(!presentation.enabled::<crate::sponsorship::SponsorshipPlugin>());
            assert!(presentation.enabled::<Verdant3dPlugin>(), "{market:?}");
            let ui = market_ui(market, features);
            assert!(!ui.enabled::<SupporterStoreKitPlugin>(), "{market:?}");
            assert!(ui.enabled::<CareerPlugin>(), "{market:?}");
        }
        assert!(!market_ui(Market::Cn, Market::Cn.default_features()).enabled::<SupporterPlugin>());
        // One feature flips one gate.
        let supporter_only = Features {
            ekza: false,
            ..global
        };
        assert!(market_ui(Market::Global, supporter_only).enabled::<SupporterPlugin>());
    }

    /// LR-67: an RU client draws the Supporter panel and everyone's auras
    /// (`SupporterPlugin`) but has no StoreKit bridge; turning `supporter` off
    /// in an RU test build removes both.
    #[test]
    fn ru_registers_the_supporter_plugin_without_storekit() {
        let ru = Market::Ru.default_features();
        let ui = market_ui(Market::Ru, ru);
        assert!(ui.enabled::<SupporterPlugin>());
        assert!(!ui.enabled::<SupporterStoreKitPlugin>());
        let free = Features {
            supporter: false,
            ..ru
        };
        let ui = market_ui(Market::Ru, free);
        assert!(!ui.enabled::<SupporterPlugin>() && !ui.enabled::<SupporterStoreKitPlugin>());
    }
}
