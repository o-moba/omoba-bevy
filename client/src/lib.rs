// Bevy 0.20 deprecates the legacy UI interaction model used throughout the client.
// Keep its established semantics during this engine-only upgrade.
#![allow(deprecated)]

use bevy::{asset::AssetPlugin, prelude::*};
mod skill_presentation;

mod account_region;
mod audio_settings;
mod battlefield_atmosphere;
mod bosses;
mod build_info;
mod camera;
mod career;
mod career_identity;
mod combat;
mod combat_feedback;
mod combat_visuals;
mod connection_profile;
mod contour_badge;
mod creatures3d;
mod dash_preview;
mod debug;
mod decor;
mod domain;
mod edge_hud;
mod equipped_skills;
mod face_picture;
mod frontend;
mod game_audio;
pub mod game_directory;
mod game_state;
mod game_vfx;
mod gamepad;
mod held_weapons;
mod help_overlay;
mod hud_layout;
mod humanoid;
mod i18n;
mod input_bindings;
mod input_context;
mod jungle;
mod legal;
mod map_visuals;
mod maps;
mod match_hud;
mod match_service;
mod minimap;
mod minimap_route;
mod minions;
mod mobile_controls;
mod mobile_ui;
mod model_scale;
mod moderation;
mod navigation;
mod net;
mod party;
mod passport;
mod pause_menu;
mod persistence;
mod phone_layout_preview;
mod platform;
mod player;
mod plugins;
mod presentation2d;
mod presentation3d;
mod projectile_visuals;
#[cfg(feature = "qa")]
mod qa;
mod reaction_visuals;
mod recall;
mod render_settings;
mod sandbox;
mod session_config;
mod shop;
mod skill_icons;
mod social;
mod sponsorship;
mod sprite;
mod sprite_roster;
mod supporter;
mod supporter_storekit;
mod team;
mod team_vision;
mod ui;
mod update;
mod verdant3d;
mod vfx_clock;
mod world;
mod world2d;

pub(crate) use combat::targeting;

use plugins::{DebugPlugins, GameplayPlugins, NetPlugins, PresentationPlugins, UiPlugins};
use sprite::PlayerVisualMode;

#[bevy_main]
pub fn main() {
    shared::catalog::ensure_loaded();
    account_region::install();
    // Before the app (and its logger) exists, like the roster summary.
    eprintln!(
        "Market: {}",
        shared::market::describe(shared::region::market(), crate::account_region::features())
    );
    // The connection profile decides the registry, passport and the profile's
    // own folder before any store, account call or socket opens.
    connection_profile::install();
    // The one environment read of the avatar roster source, before any screen,
    // QA harness or the passport store looks an avatar up.
    let roster_source = omoba_passport::avatars::RosterSource::from_env();
    let roster = omoba_passport::avatars::init_avatar_roster(&roster_source);
    eprintln!("{}", roster.summary());
    #[cfg(feature = "qa")]
    if let Some(directory) = std::env::var_os("OMOBA_ANIMATION_QA") {
        qa::animation_qa::run(directory.into());
        return;
    }
    #[cfg(feature = "qa")]
    if std::env::var_os("OMOBA_SPONSOR_QA_DIR").is_some_and(|v| !v.is_empty()) {
        qa::sponsorship_qa::run(passport::initialize_store());
        return;
    }
    if let Err(error) = sandbox::validate_launch() {
        eprintln!("Combat Test: {error}");
        return;
    }
    if account_region::bound() && legal::LegalConsent::load().accepted() {
        passport::initialize();
    }
    // Headless model size analyzer (prints a bind-pose height table and exits).
    if std::env::var("OMOBA_MEASURE_MODELS").is_ok_and(|value| value == "1") {
        model_scale::run_model_measurement_analyzer();
        return;
    }
    let asset_root = roster_source.asset_root;
    eprintln!("Omoba asset root: {}", asset_root.display());
    let mut app = App::new();
    platform::configure_app(&mut app);
    // Purchased Ekza avatars live outside the (possibly read-only) bundle.
    // Asset sources must exist before AssetPlugin is added.
    // Only Global uses Ekza. Register its known local root without constructing
    // an HTTP client before the first account-region confirmation.
    let store_root =
        account_region::regional_directory(shared::region::RegionId::Global).map(|base| {
            let profile = connection_profile::resolve(
                session_config::BUILD_CONTOUR,
                None,
                &connection_profile::COMPILED,
            );
            connection_profile::profile_directory_in(&base, &profile)
                .join(connection_profile::STORE_DIR)
        });
    if let Some(store_root) = store_root {
        app.register_asset_source(
            omoba_passport::store::ASSET_SOURCE,
            bevy::asset::io::AssetSourceBuilder::platform_default(
                &store_root.to_string_lossy(),
                None,
            ),
        );
    }
    if account_region::bound() && legal::LegalConsent::load().accepted() {
        passport::initialize_store();
        passport::poll_account();
    }
    let default_plugins = DefaultPlugins
        .set(AssetPlugin {
            file_path: asset_root.to_string_lossy().into_owned(),
            ..default()
        })
        .set(platform::window_plugin());
    #[cfg(feature = "qa")]
    let default_plugins = qa::offscreen::configure(&mut app, default_plugins);
    app.add_plugins(default_plugins)
        // The render backend is chosen once, before any plugin builds. After
        // `DefaultPlugins` so an invalid value's warning reaches the log.
        .insert_resource(PlayerVisualMode::from_environment())
        // The language is resolved before any plugin spawns text.
        .add_plugins(i18n::I18nPlugin::from_environment())
        .add_plugins((
            NetPlugins,
            UiPlugins,
            GameplayPlugins,
            DebugPlugins,
            PresentationPlugins,
        ));
    #[cfg(feature = "qa")]
    app.add_plugins(qa::QaPlugins);
    if let bevy::app::AppExit::Error(code) = app.run() {
        // Native QA harnesses deliberately return AppExit::Error when a
        // visual or interaction assertion fails. Propagate that result to
        // the invoking script instead of turning a failed capture green.
        std::process::exit(i32::from(code.get()));
    }
}

#[cfg(test)]
mod game_contract;
#[cfg(test)]
mod test_support;
