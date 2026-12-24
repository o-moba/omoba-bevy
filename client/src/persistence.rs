//! On-disk client preferences: graphics, character and avatar selection, the
//! last server address (informational).
//!
//! **Load path**: `OMOBA_CLIENT_CONFIG_DIR` if set, else platform default
//! (`~/.config/omoba-bevy/client_preferences.json` on Unix,
//! `%APPDATA%/omoba-bevy/client_preferences.json` on Windows).
//!
//! **Server address.** `game_server_addr` is still written (older builds read
//! it) but no longer read: the connection profile decides the lobby
//! ([`crate::session_config::startup_server_addr`]), so an address saved by an
//! older build's server field can never pin a production build that has no
//! server selection.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::audio_settings::AudioSettings;
use crate::help_overlay::BeginnerTips;
use crate::mobile_controls::HudPositionSettings;
use crate::render_settings::RenderSettings;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use shared::{HeroClass, handheld::HandheldSelection};

use crate::camera::{CameraSettings, CausewayCameraSettings};
use crate::model_scale::{
    DEFAULT_MODEL_TARGET_HEIGHT, MAX_MODEL_TARGET_HEIGHT, MIN_MODEL_TARGET_HEIGHT,
    ModelScaleSettings,
};
use crate::session_config::FALLBACK_GAME_SERVER_ADDR;
use crate::team::{CharacterChoice, TeamSelection};
use crate::ui::living_background::MotionSettings;
use crate::world::{
    LightingSettings, MAX_AMBIENT_BRIGHTNESS, MAX_LIGHT_ILLUMINANCE, MAX_LIGHT_PITCH_DEG,
    MAX_LIGHT_YAW_DEG, MIN_AMBIENT_BRIGHTNESS, MIN_LIGHT_ILLUMINANCE, MIN_LIGHT_PITCH_DEG,
    MIN_LIGHT_YAW_DEG,
};

const SCHEMA_VERSION: u32 = 8;
const LEGACY_DEFAULT_MODEL_TARGET_HEIGHT: f32 = 1.15;
const SCHEMA_3_DEFAULT_MODEL_TARGET_HEIGHT: f32 = 1.45;
const PREFS_FILENAME: &str = "client_preferences.json";
const CLIENT_SESSION_ID_MAX_LEN: usize = 64;

/// Last address used for UDP (env, file, or default), for persisting alongside graphics prefs.
#[derive(Resource, Default, Clone)]
pub struct ResolvedServerAddressForPrefs(pub String);

/// Stable per-install client id sent in Join packets for server-side reconnect reclaim.
#[derive(Resource, Clone)]
pub struct ClientSessionId(pub String);

impl Default for ClientSessionId {
    fn default() -> Self {
        Self(generate_client_session_id())
    }
}

pub struct ClientPersistencePlugin;

impl Plugin for ClientPersistencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AudioSettings>()
            .init_resource::<BeginnerTips>()
            .init_resource::<RenderSettings>()
            .init_resource::<HudPositionSettings>()
            .init_resource::<CameraSettings>()
            .init_resource::<MotionSettings>()
            .init_resource::<ResolvedServerAddressForPrefs>()
            .init_resource::<ClientSessionId>()
            .init_resource::<ClientPreferencesInitialSavePending>()
            .init_resource::<ClientPrefsSaveGate>()
            .init_resource::<SavedLanguage>()
            .add_systems(Startup, load_persistent_client_settings)
            .add_systems(Update, save_client_preferences_on_change);
    }
}

/// Prevents spurious saves during the first frames after startup.
#[derive(Resource, Default)]
pub struct ClientPrefsSaveGate {
    pub suppress_saves: u8,
}

#[derive(Resource, Default)]
pub(crate) struct ClientPreferencesInitialSavePending(bool);

/// The `language` stored in the preferences file at startup. It is written
/// back unchanged until the player picks a language in Settings, so an
/// `OMOBA_LANGUAGE` override (QA, captures) never replaces the saved choice.
#[derive(Resource, Default)]
pub(crate) struct SavedLanguage(Option<crate::i18n::LocaleId>);

#[derive(Debug, Serialize, Deserialize)]
struct ClientPreferencesFile {
    /// Legacy field mirrored for older clients. A saved class map supersedes it.
    #[serde(default)]
    handheld: HandheldSelection,
    /// An empty map records that the legacy preference has been migrated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    handheld_by_class: Option<BTreeMap<String, HandheldSelection>>,
    #[serde(default = "default_schema_version")]
    schema_version: u32,
    /// The last lobby, written for older builds; never read back.
    #[serde(default)]
    game_server_addr: Option<String>,
    #[serde(default)]
    client_session_id: Option<String>,
    #[serde(default)]
    character: Option<CharacterChoice>,
    /// The picked 3D avatar: a shipped roster slug or an Ekza store slug.
    /// Absent before 0.45 (no schema bump: older builds ignore it). Restored
    /// only while the player may still pick it.
    #[serde(default)]
    avatar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    avatar_class: Option<shared::HeroClass>,
    #[serde(default)]
    model_target_height: Option<f32>,
    #[serde(default)]
    illuminance: Option<f32>,
    #[serde(default)]
    ambient_brightness: Option<f32>,
    #[serde(default)]
    light_pitch_deg: Option<f32>,
    #[serde(default)]
    light_yaw_deg: Option<f32>,
    #[serde(default)]
    audio: AudioSettings,
    #[serde(default)]
    beginner_tips: BeginnerTips,
    #[serde(default)]
    render: RenderSettings,
    #[serde(default)]
    hud_position: HudPositionSettings,
    /// Follow-camera distance multiplier; absent in files written before it existed.
    #[serde(default)]
    camera_zoom: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    causeway_camera: Option<CausewayCameraSettings>,
    /// Accessibility: disable decorative parallax and particles.
    #[serde(default)]
    reduce_motion: bool,
    /// Interface language code (`en`, `ru`, `zh-Hans`); absent before 0.26 means
    /// English. An unknown code reads as English.
    #[serde(default)]
    language: Option<String>,
}

fn default_schema_version() -> u32 {
    // Files without an explicit version predate the current preference schema.
    1
}

fn generate_client_session_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    format!("omoba-{}-{nanos}", std::process::id())
}

pub fn validate_client_session_id(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() || t.len() > CLIENT_SESSION_ID_MAX_LEN {
        return None;
    }
    if !t
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return None;
    }
    Some(t.to_string())
}

pub(crate) fn preferences_path() -> Option<PathBuf> {
    crate::platform::preferences_file_path(
        std::env::var("OMOBA_CLIENT_CONFIG_DIR").ok().as_deref(),
        crate::platform::preferences_directory(),
        PREFS_FILENAME,
    )
}

/// Validates `host:port` or a parseable [`SocketAddr`] string for client config. A
/// contour (dev) build also refuses the production lobby here, so neither a custom
/// profile, `GAME_SERVER_ADDR` nor a match allocation can reach it
/// ([`crate::session_config::endpoint_allowed_for`]).
pub fn validate_game_server_addr(raw: &str) -> Option<String> {
    validate_game_server_addr_in(crate::session_config::BUILD_CONTOUR, raw)
}

/// [`validate_game_server_addr`] for a build of `contour`.
pub(crate) fn validate_game_server_addr_in(contour: Option<&str>, raw: &str) -> Option<String> {
    validate_service_addr(contour, crate::session_config::GameService::Lobby, raw)
}

pub(crate) fn validate_worker_addr(raw: &str) -> Option<String> {
    validate_service_addr(
        crate::session_config::BUILD_CONTOUR,
        crate::session_config::GameService::Worker,
        raw,
    )
}

fn validate_service_addr(
    contour: Option<&str>,
    service: crate::session_config::GameService,
    raw: &str,
) -> Option<String> {
    let region = shared::region::active().map(|r| r.id);
    let t = raw.trim();
    if let Ok(address) = t.parse::<SocketAddr>() {
        return (address.port() != 0
            && service.allows(contour, region, &address.ip().to_string(), address.port()))
        .then(|| address.to_string());
    }
    let (host, port_str) = t.rsplit_once(':')?;
    let host = host.trim();
    // This is a UDP host:port field, never a web URL or an arbitrary path.
    let dns_name = host.strip_suffix('.').unwrap_or(host);
    if dns_name.is_empty()
        || dns_name.len() > 253
        || dns_name.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    {
        return None;
    }
    let port: u16 = port_str.trim().parse().ok()?;
    (port != 0 && service.allows(contour, region, dns_name, port)).then(|| format!("{host}:{port}"))
}

pub fn clamp_model_target_height(value: f32) -> f32 {
    value.clamp(MIN_MODEL_TARGET_HEIGHT, MAX_MODEL_TARGET_HEIGHT)
}

/// Migrates old defaults once, preserving custom sizes in the supported range.
/// Schema 4 records the Verdant readability default. Only schema 3's exact 1.45
/// default and pre-schema-3 defaults (1.15 or obsolete subminimum values) migrate.
/// A deliberate 1.15 under schema 3, or either old default saved under schema 4,
/// survives subsequent launches.
pub fn migrate_model_target_height(stored: f32, schema_version: u32) -> f32 {
    let legacy_default = schema_version < 3
        && (stored < MIN_MODEL_TARGET_HEIGHT
            || (stored - LEGACY_DEFAULT_MODEL_TARGET_HEIGHT).abs() < f32::EPSILON);
    let previous_default =
        schema_version == 3 && (stored - SCHEMA_3_DEFAULT_MODEL_TARGET_HEIGHT).abs() < f32::EPSILON;
    if legacy_default || previous_default {
        DEFAULT_MODEL_TARGET_HEIGHT
    } else {
        clamp_model_target_height(stored)
    }
}

pub fn clamp_lighting_settings(mut s: LightingSettings) -> LightingSettings {
    s.illuminance = s
        .illuminance
        .clamp(MIN_LIGHT_ILLUMINANCE, MAX_LIGHT_ILLUMINANCE);
    s.ambient_brightness = s
        .ambient_brightness
        .clamp(MIN_AMBIENT_BRIGHTNESS, MAX_AMBIENT_BRIGHTNESS);
    s.light_pitch_deg = s
        .light_pitch_deg
        .clamp(MIN_LIGHT_PITCH_DEG, MAX_LIGHT_PITCH_DEG);
    s.light_yaw_deg = s.light_yaw_deg.clamp(MIN_LIGHT_YAW_DEG, MAX_LIGHT_YAW_DEG);
    s
}

/// The shipped locale a stored `language` names; unknown or absent is `None`
/// (the caller's default: the market's language).
fn stored_language(language: Option<&str>) -> Option<crate::i18n::LocaleId> {
    language.and_then(crate::i18n::LocaleId::parse)
}

/// The language saved in the preferences file, read before any `Startup`
/// system spawns text (`I18nPlugin::from_environment`). `None` when there is
/// no readable file, no `language` or a code this build does not ship.
pub(crate) fn saved_language() -> Option<crate::i18n::LocaleId> {
    let disk = read_preferences_file(&preferences_path()?).ok()?;
    if disk.schema_version > SCHEMA_VERSION {
        return None;
    }
    stored_language(disk.language.as_deref())
}

fn read_preferences_file(path: &Path) -> io::Result<ClientPreferencesFile> {
    let bytes = fs::read(path)?;
    serde_json::from_slice(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn write_preferences_file(path: &Path, prefs: &ClientPreferencesFile) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let data = serde_json::to_vec_pretty(prefs)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write_atomically(path, &data)
}

/// Writes `data` to a sibling temp file, then renames it over `path`. A
/// crash or full disk mid-write leaves the previous file (and its
/// `client_session_id`) intact instead of a truncated one.
pub(crate) fn write_atomically(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut temp_name = path.file_name().unwrap_or_default().to_os_string();
    temp_name.push(".tmp");
    let temp = path.with_file_name(temp_name);
    let result = (|| {
        use std::io::Write;
        let mut file = fs::File::create(&temp)?;
        file.write_all(data)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Startup: load JSON if present and apply to resources.
pub(crate) fn load_persistent_client_settings(
    mut lighting: ResMut<LightingSettings>,
    mut model: ResMut<ModelScaleSettings>,
    mut team: ResMut<crate::team::TeamSelection>,
    mut client_session_id: ResMut<ClientSessionId>,
    mut initial_save_pending: ResMut<ClientPreferencesInitialSavePending>,
    mut gate: ResMut<ClientPrefsSaveGate>,
    mut audio: ResMut<AudioSettings>,
    mut tips: ResMut<BeginnerTips>,
    mut render: ResMut<RenderSettings>,
    mut hud_position: ResMut<HudPositionSettings>,
    mut camera: ResMut<CameraSettings>,
    mut motion: ResMut<MotionSettings>,
    mut saved_language: ResMut<SavedLanguage>,
) {
    if !crate::account_region::bound() {
        return;
    }
    gate.suppress_saves = 3;
    initial_save_pending.0 = false;

    let Some(path) = preferences_path() else {
        warn!("No home/config directory for client preferences; using defaults only.");
        return;
    };

    if !path.exists() {
        initial_save_pending.0 = true;
        return;
    }

    let disk = match read_preferences_file(&path) {
        Ok(v) => v,
        Err(e) => {
            warn!("Failed to read client preferences at {:?}: {e}", path);
            return;
        }
    };

    if disk.schema_version > SCHEMA_VERSION {
        warn!(
            "Client preferences schema {} is newer than supported {}; ignoring file {:?}",
            disk.schema_version, SCHEMA_VERSION, path
        );
        return;
    }
    // Startup's save gate outlives Bevy's resource change tick. Explicitly
    // queue the migrated schema so the one-time default migration is persisted.
    initial_save_pending.0 =
        disk.schema_version < SCHEMA_VERSION || disk.handheld_by_class.is_none();
    let packaged = omoba_passport::weapons::shipped_catalog();
    team.handheld_by_class =
        restore_match_handhelds(&disk, crate::account_region::features().ekza, |id| {
            packaged.items.iter().any(|weapon| weapon.id == id)
        });
    *audio = disk.audio.sanitized();
    *tips = disk.beginner_tips;
    *render = disk.render.sanitized();
    *hud_position = disk.hud_position.sanitized();
    motion.reduce = disk.reduce_motion;
    saved_language.0 = stored_language(disk.language.as_deref());
    let camera_preferences = CameraSettings {
        zoom: disk.camera_zoom.unwrap_or(camera.zoom),
        causeway: disk.causeway_camera.unwrap_or(camera.causeway),
    };
    camera.set_if_neq(camera_preferences.sanitized());

    if let Some(raw_session_id) = disk.client_session_id.as_deref() {
        if let Some(session_id) = validate_client_session_id(raw_session_id) {
            client_session_id.0 = session_id;
        } else {
            warn!("Ignoring invalid client_session_id in preferences file.");
            initial_save_pending.0 = true;
        }
    } else {
        initial_save_pending.0 = true;
    }

    if let Some(ch) = disk.character {
        team.character = ch;
    }
    if let Some(slug) = disk.avatar.as_deref() {
        match restorable_avatar(slug) {
            Some(slug) => {
                team.avatar = Some(slug);
                if let Some(class) = disk.avatar_class {
                    team.hero_class = class;
                }
            }
            None => info!("Saved avatar {slug:?} is not available; keeping the default avatar."),
        }
    }
    team.handheld = team
        .handheld_by_class
        .get(&team.hero_class)
        .cloned()
        .unwrap_or_default();

    if let Some(h) = disk.model_target_height {
        let resolved = migrate_model_target_height(h, disk.schema_version);
        if (resolved - h).abs() > f32::EPSILON && disk.schema_version < SCHEMA_VERSION {
            info!("Migrating legacy model target height {h:.3} -> {resolved:.3}.");
        }
        model.target_height = resolved;
    }

    if disk.illuminance.is_some()
        || disk.ambient_brightness.is_some()
        || disk.light_pitch_deg.is_some()
        || disk.light_yaw_deg.is_some()
    {
        if let Some(v) = disk.illuminance {
            lighting.illuminance = v;
        }
        if let Some(v) = disk.ambient_brightness {
            lighting.ambient_brightness = v;
        }
        if let Some(v) = disk.light_pitch_deg {
            lighting.light_pitch_deg = v;
        }
        if let Some(v) = disk.light_yaw_deg {
            lighting.light_yaw_deg = v;
        }
        *lighting = clamp_lighting_settings(*lighting);
    }
}

/// Restore concrete class overrides. The online store still checks a hosted
/// item when it is used. Builds without Ekza only restore packaged items.
fn restore_match_handhelds(
    disk: &ClientPreferencesFile,
    ekza: bool,
    packaged: impl Fn(&str) -> bool,
) -> HashMap<HeroClass, HandheldSelection> {
    let valid = |choice: &HandheldSelection, class| matches!(choice, HandheldSelection::Item(id) if (ekza || packaged(id)) && choice.compatible(class));
    if let Some(scoped) = &disk.handheld_by_class {
        return scoped
            .iter()
            .filter_map(|(id, choice)| {
                let class = HeroClass::from_id(id)?;
                valid(choice, class).then(|| (class, choice.clone()))
            })
            .collect();
    }

    // Old preferences did not record the weapon's class. The avatar class can
    // identify it when compatible. Otherwise use Warrior (the old startup
    // class) or the sole compatible class. Never duplicate a legacy choice.
    let compatible = |class| valid(&disk.handheld, class);
    let class = disk
        .avatar_class
        .filter(|&class| compatible(class))
        .or_else(|| compatible(HeroClass::Warrior).then_some(HeroClass::Warrior))
        .or_else(|| {
            let mut classes = HeroClass::ALL
                .into_iter()
                .filter(|&class| compatible(class));
            let class = classes.next()?;
            classes.next().is_none().then_some(class)
        });
    class
        .map(|class| (class, disk.handheld.clone()))
        .into_iter()
        .collect()
}

/// A saved avatar slug this player may still pick: shipped, or an Ekza store
/// avatar the offline catalogue already lists and [`crate::passport::can_select`]
/// allows. A withdrawn or unknown slug is dropped so a join never asks for it.
fn restorable_avatar(slug: &str) -> Option<String> {
    let avatar = omoba_passport::avatars::avatar_definition(slug.trim())?;
    crate::passport::can_select(avatar).then(|| avatar.slug.clone())
}

fn build_file_from_state(
    lighting: &LightingSettings,
    model: &ModelScaleSettings,
    character: CharacterChoice,
    game_server_addr: &str,
    client_session_id: &str,
    audio: &AudioSettings,
    camera: &CameraSettings,
) -> ClientPreferencesFile {
    let camera = camera.sanitized();
    ClientPreferencesFile {
        handheld: Default::default(),
        handheld_by_class: None,
        schema_version: SCHEMA_VERSION,
        game_server_addr: Some(game_server_addr.to_string()),
        client_session_id: Some(client_session_id.to_string()),
        character: Some(character),
        avatar: None,
        avatar_class: None,
        model_target_height: Some(model.target_height),
        illuminance: Some(lighting.illuminance),
        ambient_brightness: Some(lighting.ambient_brightness),
        light_pitch_deg: Some(lighting.light_pitch_deg),
        light_yaw_deg: Some(lighting.light_yaw_deg),
        audio: audio.sanitized(),
        beginner_tips: BeginnerTips::default(),
        render: RenderSettings::default(),
        hud_position: HudPositionSettings::default(),
        camera_zoom: Some(camera.zoom),
        causeway_camera: Some(camera.causeway),
        reduce_motion: false,
        language: None,
    }
}

/// The language to write: the one picked in Settings this session, else the
/// one the file already held (`None` stays absent, which reads as the
/// market's language).
pub(crate) fn language_to_save(
    locale: Option<&crate::i18n::Locale>,
    saved: &SavedLanguage,
) -> Option<crate::i18n::LocaleId> {
    match locale {
        Some(locale) if locale.generation() > 0 => Some(locale.id()),
        _ => saved.0,
    }
}

/// Writes current resources to disk (graphics + character + active server display string).
/// A missing `selection`, `render`, `hud_position` or `tips` keeps the stored value.
pub(crate) fn save_client_preferences_to_disk(
    lighting: &LightingSettings,
    model: &ModelScaleSettings,
    character: CharacterChoice,
    game_server_addr: &str,
    client_session_id: &str,
    audio: &AudioSettings,
    camera: &CameraSettings,
    motion: &MotionSettings,
    language: Option<crate::i18n::LocaleId>,
    selection: Option<&TeamSelection>,
    render: Option<&RenderSettings>,
    hud_position: Option<&HudPositionSettings>,
    tips: Option<&BeginnerTips>,
) -> io::Result<()> {
    let Some(path) = preferences_path() else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no preferences path (set HOME/APPDATA or OMOBA_CLIENT_CONFIG_DIR)",
        ));
    };
    let addr = validate_game_server_addr(game_server_addr).unwrap_or_else(|| {
        validate_game_server_addr(crate::session_config::default_server_addr())
            .unwrap_or_else(|| FALLBACK_GAME_SERVER_ADDR.to_string())
    });
    let session_id =
        validate_client_session_id(client_session_id).unwrap_or_else(generate_client_session_id);
    let mut prefs = build_file_from_state(
        lighting,
        model,
        character,
        &addr,
        &session_id,
        audio,
        camera,
    );
    let previous = read_preferences_file(&path).ok();
    prefs.render = render
        .copied()
        .or_else(|| previous.as_ref().map(|p| p.render))
        .unwrap_or_default()
        .sanitized();
    prefs.hud_position = hud_position
        .copied()
        .or_else(|| previous.as_ref().map(|p| p.hud_position))
        .unwrap_or_default()
        .sanitized();
    prefs.beginner_tips = tips
        .copied()
        .or_else(|| previous.as_ref().map(|p| p.beginner_tips))
        .unwrap_or_default();
    if let Some(team) = selection {
        prefs.avatar.clone_from(&team.avatar);
        prefs.avatar_class = team.avatar.as_ref().map(|_| team.hero_class);
        prefs.handheld = team.effective_handheld();
        prefs.handheld_by_class = Some(
            team.handheld_by_class
                .iter()
                .map(|(&class, choice)| (class.id().to_owned(), choice.clone()))
                .collect(),
        );
    } else if let Some(previous) = &previous {
        prefs.avatar.clone_from(&previous.avatar);
        prefs.avatar_class = previous.avatar_class;
        prefs.handheld.clone_from(&previous.handheld);
        prefs
            .handheld_by_class
            .clone_from(&previous.handheld_by_class);
    }
    prefs.reduce_motion = motion.reduce;
    prefs.language = language.map(|language| language.code().to_owned());
    write_preferences_file(&path, &prefs)
}

fn save_client_preferences_on_change(
    mut gate: ResMut<ClientPrefsSaveGate>,
    mut initial_save_pending: ResMut<ClientPreferencesInitialSavePending>,
    lighting: Res<LightingSettings>,
    model: Res<ModelScaleSettings>,
    team: Res<crate::team::TeamSelection>,
    resolved_addr: Res<ResolvedServerAddressForPrefs>,
    client_session_id: Res<ClientSessionId>,
    audio: Res<AudioSettings>,
    render: Res<RenderSettings>,
    hud_position: Res<HudPositionSettings>,
    camera: Res<CameraSettings>,
    motion: Res<MotionSettings>,
    locale: Option<Res<crate::i18n::Locale>>,
    saved_language: Res<SavedLanguage>,
    tips: Res<BeginnerTips>,
) {
    if gate.suppress_saves > 0 {
        gate.suppress_saves -= 1;
        return;
    }

    let changed = lighting.is_changed()
        || model.is_changed()
        || team.is_changed()
        || resolved_addr.is_changed()
        || client_session_id.is_changed()
        || audio.is_changed()
        || tips.is_changed()
        || render.is_changed()
        || hud_position.is_changed()
        || camera.is_changed()
        || motion.is_changed()
        || crate::i18n::locale_changed(&locale);
    if !changed && !initial_save_pending.0 {
        return;
    }

    let addr = resolved_addr.0.as_str();
    if let Err(e) = save_client_preferences_to_disk(
        lighting.as_ref(),
        model.as_ref(),
        team.character,
        if addr.is_empty() {
            crate::session_config::default_server_addr()
        } else {
            addr
        },
        client_session_id.0.as_str(),
        audio.as_ref(),
        camera.as_ref(),
        motion.as_ref(),
        language_to_save(locale.as_deref(), &saved_language),
        Some(&team),
        Some(&render),
        Some(&hud_position),
        Some(&tips),
    ) {
        warn!("Failed to save client preferences: {e}");
    }
    initial_save_pending.0 = false;
}

/// Resets lighting and model scale to
/// defaults, persists, and re-opens save gate briefly.
pub(crate) fn reset_graphics_to_defaults(
    lighting: &mut LightingSettings,
    model: &mut ModelScaleSettings,
    camera: &CameraSettings,
    gate: &mut ClientPrefsSaveGate,
    character: CharacterChoice,
    game_server_addr: &str,
    client_session_id: &str,
    audio: &AudioSettings,
    motion: &MotionSettings,
    language: Option<crate::i18n::LocaleId>,
) {
    *lighting = LightingSettings::default();
    *model = ModelScaleSettings::default();
    gate.suppress_saves = 1;
    if let Err(e) = save_client_preferences_to_disk(
        lighting,
        model,
        character,
        game_server_addr,
        client_session_id,
        audio,
        camera,
        motion,
        language,
        None,
        None,
        None,
        None,
    ) {
        warn!("Failed to save preferences after reset: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_without_ekza_restores_only_packaged_handhelds() {
        use HandheldSelection as H;
        use shared::market::Market;
        let packaged = |id: &str| id == "forge-sword";
        let ekza_item = H::Item(shared::handheld::REVIEWED_FORGE_HAMMER.into());
        let disk = ClientPreferencesFile {
            handheld_by_class: Some(BTreeMap::from([
                ("warrior".into(), H::Item("forge-sword".into())),
                ("cinderforge".into(), ekza_item.clone()),
                ("ranger".into(), H::Unequipped),
                ("mage".into(), H::Item("forge-sword".into())),
                ("unknown".into(), H::Item("forge-sword".into())),
            ])),
            ..serde_json::from_str("{}").unwrap()
        };
        let global = Market::Global.default_features().ekza;
        assert_eq!(
            restore_match_handhelds(&disk, global, packaged),
            HashMap::from([
                (HeroClass::Warrior, H::Item("forge-sword".into())),
                (HeroClass::Cinderforge, ekza_item),
            ])
        );
        for market in [Market::Ru, Market::Cn] {
            assert_eq!(
                restore_match_handhelds(&disk, market.default_features().ekza, packaged),
                HashMap::from([(HeroClass::Warrior, H::Item("forge-sword".into()))])
            );
        }
        // The real packaged catalogue lists the class defaults' props.
        assert!(
            omoba_passport::weapons::shipped_catalog()
                .items
                .iter()
                .any(|weapon| weapon.id == "forge-sword")
        );
    }

    #[test]
    fn legacy_handheld_migrates_to_at_most_one_class() {
        use HandheldSelection as H;
        let mut disk: ClientPreferencesFile = serde_json::from_str("{}").unwrap();
        for (choice, avatar_class, expected) in [
            (H::Unequipped, Some(HeroClass::Warrior), None),
            (
                H::Item("wild-repeater".into()),
                None,
                Some(HeroClass::Riftshot),
            ),
            (
                H::Item("forge-hammer".into()),
                None,
                Some(HeroClass::Warrior),
            ),
            (
                H::Item("forge-hammer".into()),
                Some(HeroClass::Cinderforge),
                Some(HeroClass::Cinderforge),
            ),
            (H::Item("dawn-scepter".into()), None, None),
            (
                H::Item("dawn-scepter".into()),
                Some(HeroClass::Mage),
                Some(HeroClass::Mage),
            ),
        ] {
            disk.handheld = choice.clone();
            disk.avatar_class = avatar_class;
            assert_eq!(
                restore_match_handhelds(&disk, true, |_| false),
                expected
                    .into_iter()
                    .map(|class| (class, choice.clone()))
                    .collect::<HashMap<_, _>>()
            );
        }

        disk.handheld_by_class = Some(BTreeMap::new());
        assert!(restore_match_handhelds(&disk, true, |_| false).is_empty());
    }

    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "omoba-prefs-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn class_handhelds_survive_relaunch_and_graphics_reset() {
        use HandheldSelection as H;
        if crate::i18n::testing::isolated(
            "persistence::tests::class_handhelds_survive_relaunch_and_graphics_reset",
        ) {
            return;
        }
        let dir = scratch_dir("class-handhelds");
        // SAFETY: this test is isolated in its own process before changing env.
        unsafe { std::env::set_var("OMOBA_CLIENT_CONFIG_DIR", &dir) };
        let launch = || {
            let mut app = App::new();
            app.init_resource::<LightingSettings>()
                .init_resource::<ModelScaleSettings>()
                .init_resource::<TeamSelection>()
                .add_plugins(ClientPersistencePlugin);
            for _ in 0..5 {
                app.update();
            }
            app
        };
        let mut app = launch();
        let hammer = H::Item("forge-hammer".into());
        let bow = H::Item("verdant-bow".into());
        let expected = BTreeMap::from([
            ("warrior".into(), hammer.clone()),
            ("ranger".into(), bow.clone()),
        ]);
        {
            let mut team = app.world_mut().resource_mut::<TeamSelection>();
            team.set_match_handheld(hammer.clone());
            team.pick_class(HeroClass::Ranger);
            team.set_match_handheld(bow.clone());
            team.pick_class(HeroClass::Cinderforge);
            assert_eq!(team.effective_handheld(), H::ClassDefault);
        }
        app.update();
        let saved = read_preferences_file(&dir.join(PREFS_FILENAME)).unwrap();
        assert_eq!(saved.handheld_by_class.as_ref(), Some(&expected));
        assert_eq!(saved.handheld, H::ClassDefault);

        reset_graphics_to_defaults(
            &mut LightingSettings::default(),
            &mut ModelScaleSettings::default(),
            &CameraSettings::default(),
            &mut ClientPrefsSaveGate::default(),
            CharacterChoice::Paco,
            "game.local:4000",
            "handheld-relaunch",
            &AudioSettings::default(),
            &MotionSettings::default(),
            None,
        );
        let preserved = read_preferences_file(&dir.join(PREFS_FILENAME)).unwrap();
        assert_eq!(preserved.handheld_by_class.as_ref(), Some(&expected));
        let mut relaunched = launch();
        let mut team = relaunched.world_mut().resource_mut::<TeamSelection>();
        assert_eq!(team.effective_handheld(), hammer);
        team.pick_class(HeroClass::Ranger);
        assert_eq!(team.effective_handheld(), bow);
        team.pick_class(HeroClass::Cinderforge);
        assert_eq!(team.effective_handheld(), H::ClassDefault);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn beginner_tips_default_on_and_disabled_choice_loads_from_disk() {
        if crate::i18n::testing::isolated(
            "persistence::tests::beginner_tips_default_on_and_disabled_choice_loads_from_disk",
        ) {
            return;
        }
        let legacy: ClientPreferencesFile =
            serde_json::from_str(r#"{"schema_version":7}"#).unwrap();
        assert!(legacy.beginner_tips.enabled);
        let dir = scratch_dir("beginner-tips");
        // SAFETY: this test is isolated in its own process before changing env.
        unsafe {
            std::env::set_var("OMOBA_CLIENT_CONFIG_DIR", &dir);
        }
        let launch = || {
            let mut app = App::new();
            app.init_resource::<LightingSettings>()
                .init_resource::<ModelScaleSettings>()
                .init_resource::<crate::team::TeamSelection>()
                .add_plugins(ClientPersistencePlugin);
            app
        };
        let mut app = launch();
        for _ in 0..5 {
            app.update();
        }
        use crate::camera::{CausewayCameraControl, CausewayCameraPreset};
        let mut causeway = CausewayCameraSettings::from_preset(CausewayCameraPreset::Classic);
        causeway.adjust(CausewayCameraControl::Pitch, -1);
        causeway.adjust(CausewayCameraControl::Yaw, 1);
        causeway.adjust(CausewayCameraControl::Fov, -1);
        app.world_mut().resource_mut::<BeginnerTips>().enabled = false;
        *app.world_mut().resource_mut::<CameraSettings>() = CameraSettings {
            zoom: 0.9,
            causeway,
        };
        app.update();
        assert!(
            !read_preferences_file(&dir.join(PREFS_FILENAME))
                .unwrap()
                .beginner_tips
                .enabled
        );
        let mut next = launch();
        next.update();
        assert!(!next.world().resource::<BeginnerTips>().enabled);
        assert_eq!(
            *next.world().resource::<CameraSettings>(),
            CameraSettings {
                zoom: 0.9,
                causeway
            }
        );
        fs::remove_dir_all(dir).unwrap();
    }

    /// A picked avatar, shipped or from Ekza Studio, is the selection on the
    /// next launch; one the player can no longer pick keeps the default.
    #[test]
    fn a_picked_avatar_is_restored_on_the_next_launch_while_still_selectable() {
        if crate::i18n::testing::isolated(
            "persistence::tests::a_picked_avatar_is_restored_on_the_next_launch_while_still_selectable",
        ) {
            return;
        }
        use ekza_bevy_sdk::passport::{ProjectSupport, ProtectedAvatar, Rendition};
        let legacy: ClientPreferencesFile =
            serde_json::from_str(r#"{"schema_version":8,"character":"paco"}"#).unwrap();
        assert_eq!(legacy.avatar, None);
        let dir = scratch_dir("avatar");
        // SAFETY: this test is isolated in its own process before changing env.
        unsafe {
            std::env::set_var("OMOBA_CLIENT_CONFIG_DIR", &dir);
        }
        let launch = || {
            let mut app = App::new();
            app.init_resource::<LightingSettings>()
                .init_resource::<ModelScaleSettings>()
                .init_resource::<crate::team::TeamSelection>()
                .add_plugins(ClientPersistencePlugin);
            app.update();
            app
        };
        let avatar = |app: &App| {
            app.world()
                .resource::<crate::team::TeamSelection>()
                .avatar
                .clone()
        };
        let default = crate::team::TeamSelection::default().avatar;
        // A free Studio avatar from the offline catalogue (process-global
        // registry; this body runs in its own process).
        let protected = ProtectedAvatar {
            avatar_id: "ekza:avatar:5ab84bd7-b19a-41c5-9b76-14b737cc356b".into(),
            support: ProjectSupport {
                project_id: "omoba".into(),
                platform: "desktop".into(),
                profile: "humanoid-glb-v1".into(),
                status: "approved".into(),
                rendition: Rendition {
                    id: "sha256:".to_owned() + &"d".repeat(64),
                    url: "https://registry.example/v1/studio/assets/d/rendition".into(),
                    sha256: "d".repeat(64),
                    size_bytes: 4096,
                    format: "glb".into(),
                },
            },
        };
        let studio = omoba_passport::avatars::register_store_avatar(
            omoba_passport::avatars::AvatarDefinition {
                slug: omoba_passport::protected_slug(&protected),
                display_name: "Pyre Sorcerer".into(),
                collection: "Ekza store".into(),
                license: "CC0-1.0".into(),
                source_url: protected.support.rendition.url.clone(),
                author: Some("jinx-artist".into()),
                attribution: None,
                thumbnail: None,
                passport: Some(protected),
                free: true,
            },
        )
        .unwrap()
        .slug
        .clone();
        let shipped = omoba_passport::avatars::avatar_roster()
            .last()
            .unwrap()
            .slug
            .clone();
        assert_ne!(Some(&shipped), default.as_ref());
        for picked in [shipped, studio] {
            let mut app = launch();
            for _ in 0..5 {
                app.update();
            }
            {
                let mut team = app.world_mut().resource_mut::<crate::team::TeamSelection>();
                team.pick_class(shared::HeroClass::Riftshot);
                team.avatar = Some(picked.clone());
            }
            app.update();
            assert_eq!(
                read_preferences_file(&dir.join(PREFS_FILENAME))
                    .unwrap()
                    .avatar
                    .as_deref(),
                Some(picked.as_str())
            );
            let relaunched = launch();
            assert_eq!(avatar(&relaunched), Some(picked));
            assert_eq!(
                relaunched
                    .world()
                    .resource::<crate::team::TeamSelection>()
                    .hero_class,
                shared::HeroClass::Riftshot
            );
        }
        // Withdrawn from the catalogue (unknown here) or never valid: default.
        for stale in [format!("ekza-{}", "e".repeat(64)), "../agnes".into()] {
            let mut file = read_preferences_file(&dir.join(PREFS_FILENAME)).unwrap();
            file.avatar = Some(stale);
            write_preferences_file(&dir.join(PREFS_FILENAME), &file).unwrap();
            assert_eq!(avatar(&launch()), default);
        }
        // A graphics reset keeps the stored avatar.
        let mut file = read_preferences_file(&dir.join(PREFS_FILENAME)).unwrap();
        file.avatar = Some("agnes".into());
        write_preferences_file(&dir.join(PREFS_FILENAME), &file).unwrap();
        reset_graphics_to_defaults(
            &mut LightingSettings::default(),
            &mut ModelScaleSettings::default(),
            &CameraSettings::default(),
            &mut ClientPrefsSaveGate::default(),
            CharacterChoice::Paco,
            "game.local:4000",
            "avatar-relaunch",
            &AudioSettings::default(),
            &MotionSettings::default(),
            None,
        );
        assert_eq!(
            read_preferences_file(&dir.join(PREFS_FILENAME))
                .unwrap()
                .avatar
                .as_deref(),
            Some("agnes")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    /// O7: the settings file is replaced by rename, never truncated in place.
    #[test]
    fn preferences_are_written_atomically() {
        let dir = scratch_dir("atomic");
        let path = dir.join("client.json");
        write_atomically(&path, b"old").unwrap();
        write_atomically(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(leftovers, vec![std::ffi::OsString::from("client.json")]);

        // A write that cannot complete (the temp path is taken by a
        // directory) fails without touching the previous file.
        fs::create_dir(dir.join("client.json.tmp")).unwrap();
        assert!(write_atomically(&path, b"lost").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"new");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn schema_four_gets_audio_defaults_without_repeating_readability_migration() {
        let old: ClientPreferencesFile = serde_json::from_str(r#"{"schema_version":4,"model_target_height":1.45,"client_session_id":"old-install","game_server_addr":"game.local:4000","illuminance":23000}"#).unwrap();
        assert_eq!(old.audio, AudioSettings::default());
        assert_eq!(
            migrate_model_target_height(old.model_target_height.unwrap(), old.schema_version),
            1.45
        );
        assert_eq!(old.client_session_id.as_deref(), Some("old-install"));
        assert_eq!(old.illuminance, Some(23000.0));
        assert_eq!(old.game_server_addr.as_deref(), Some("game.local:4000"));
    }

    #[test]
    fn camera_distance_round_trips_and_older_files_keep_the_default() {
        let file = build_file_from_state(
            &LightingSettings::default(),
            &ModelScaleSettings::default(),
            CharacterChoice::Paco,
            "game.local:5000",
            "camera-test-install",
            &AudioSettings::default(),
            &CameraSettings {
                zoom: 0.8,
                ..default()
            },
        );
        let restored: ClientPreferencesFile =
            serde_json::from_slice(&serde_json::to_vec(&file).unwrap()).unwrap();
        assert_eq!(restored.camera_zoom, Some(0.8));
        // Out-of-range values are clamped on the way to disk.
        let clamped = build_file_from_state(
            &LightingSettings::default(),
            &ModelScaleSettings::default(),
            CharacterChoice::Paco,
            "game.local:5000",
            "camera-test-install",
            &AudioSettings::default(),
            &CameraSettings {
                zoom: 9.0,
                ..default()
            },
        );
        assert_eq!(clamped.camera_zoom, Some(crate::camera::CAMERA_MAX_ZOOM));
        let legacy: ClientPreferencesFile =
            serde_json::from_str(r#"{"schema_version":5,"audio":{}}"#).unwrap();
        assert_eq!(legacy.camera_zoom, None);
        assert_eq!(legacy.causeway_camera, None);
        assert_eq!(
            restored.causeway_camera,
            Some(CausewayCameraSettings::default())
        );
        let partial: ClientPreferencesFile =
            serde_json::from_str(r#"{"camera_zoom":0.8,"causeway_camera":{"fov_degrees":200}}"#)
                .unwrap();
        let causeway = partial.causeway_camera.unwrap().sanitized();
        assert_eq!(
            causeway.label(crate::camera::CausewayCameraControl::Fov),
            "48°"
        );
    }

    #[test]
    fn saved_audio_round_trip_keeps_independent_buses_mute_and_existing_preferences() {
        let audio = AudioSettings {
            master: 0.55,
            music: 0.1,
            effects: 0.95,
            ui: 0.4,
            muted: true,
        };
        let file = build_file_from_state(
            &LightingSettings::default(),
            &ModelScaleSettings { target_height: 2.4 },
            CharacterChoice::Paco,
            "game.local:5000",
            "audio-test-install",
            &audio,
            &CameraSettings::default(),
        );
        let bytes = serde_json::to_vec(&file).unwrap();
        let restored: ClientPreferencesFile = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(restored.schema_version, SCHEMA_VERSION);
        assert_eq!(restored.audio, audio);
        assert_eq!(restored.model_target_height, Some(2.4));
        assert_eq!(restored.character, Some(CharacterChoice::Paco));
        assert_eq!(
            restored.game_server_addr.as_deref(),
            Some("game.local:5000")
        );
        assert_eq!(
            restored.client_session_id.as_deref(),
            Some("audio-test-install")
        );
        // The graphics reset writer receives the current audio mix unchanged.
        let reset = build_file_from_state(
            &LightingSettings::default(),
            &ModelScaleSettings::default(),
            CharacterChoice::Paco,
            "game.local:5000",
            "audio-test-install",
            &restored.audio,
            &CameraSettings::default(),
        );
        assert_eq!(reset.audio, audio);
        let invalid = build_file_from_state(
            &LightingSettings::default(),
            &ModelScaleSettings::default(),
            CharacterChoice::Paco,
            "game.local:5000",
            "audio-test-install",
            &AudioSettings {
                master: f32::NAN,
                effects: -5.0,
                ..audio
            },
            &CameraSettings::default(),
        );
        let value = serde_json::to_value(invalid).unwrap();
        assert!(value["audio"]["master"].is_number());
        assert_eq!(value["audio"]["effects"], 0.0);
    }

    /// The language round-trips by code; files without one, or with a code
    /// this build does not ship, read as English (no schema bump).
    #[test]
    fn language_round_trips_and_unknown_or_missing_codes_read_as_english() {
        use crate::i18n::{Locale, LocaleId};
        let zh = LocaleId::parse("zh-Hans").unwrap();
        let mut file = build_file_from_state(
            &LightingSettings::default(),
            &ModelScaleSettings::default(),
            CharacterChoice::Paco,
            "game.local:5000",
            "language-test-install",
            &AudioSettings::default(),
            &CameraSettings::default(),
        );
        assert_eq!(file.language, None);
        file.language = Some(zh.code().to_owned());
        let bytes = serde_json::to_vec(&file).unwrap();
        let restored: ClientPreferencesFile = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(restored.schema_version, SCHEMA_VERSION);
        assert_eq!(stored_language(restored.language.as_deref()), Some(zh));
        let ru = LocaleId::parse("ru").expect("Russian ships");
        file.language = Some(ru.code().to_owned());
        let restored: ClientPreferencesFile =
            serde_json::from_slice(&serde_json::to_vec(&file).unwrap()).unwrap();
        assert_eq!(stored_language(restored.language.as_deref()), Some(ru));
        let unknown: ClientPreferencesFile =
            serde_json::from_str(r#"{"schema_version":5,"language":"xx-Klingon"}"#).unwrap();
        assert_eq!(stored_language(unknown.language.as_deref()), None);
        let older: ClientPreferencesFile =
            serde_json::from_str(r#"{"schema_version":5,"audio":{}}"#).unwrap();
        assert_eq!(stored_language(older.language.as_deref()), None);

        // Only a choice made in Settings replaces the stored language; the
        // startup language (possibly `OMOBA_LANGUAGE`) keeps the file's value.
        let saved = SavedLanguage(Some(LocaleId::ENGLISH));
        let startup = Locale::detached(zh);
        assert_eq!(
            language_to_save(Some(&startup), &saved),
            Some(LocaleId::ENGLISH)
        );
        assert_eq!(language_to_save(None, &SavedLanguage(None)), None);
        let mut picked = Locale::detached(LocaleId::ENGLISH);
        picked.set(zh);
        assert_eq!(language_to_save(Some(&picked), &saved), Some(zh));
    }

    /// Persistence across relaunch: a language picked in Settings is written
    /// to `client_preferences.json` and is the startup language next launch.
    #[test]
    fn a_picked_language_is_saved_and_restored_on_the_next_launch() {
        if crate::i18n::testing::isolated(
            "persistence::tests::a_picked_language_is_saved_and_restored_on_the_next_launch",
        ) {
            return;
        }
        let dir = scratch_dir("language");
        // SAFETY: this body runs alone in its own process (isolated above).
        unsafe {
            std::env::set_var("OMOBA_CLIENT_CONFIG_DIR", &dir);
            std::env::remove_var(crate::i18n::LANGUAGE_ENV);
        }
        let zh = crate::i18n::LocaleId::parse("zh-Hans").unwrap();
        let mut picked = crate::i18n::Locale::detached(crate::i18n::LocaleId::ENGLISH);
        picked.set(zh);
        let mut team = TeamSelection::default();
        team.set_match_handheld(HandheldSelection::Item("forge-hammer".into()));
        save_client_preferences_to_disk(
            &LightingSettings::default(),
            &ModelScaleSettings::default(),
            CharacterChoice::Paco,
            "game.local:5000",
            "language-relaunch",
            &AudioSettings::default(),
            &CameraSettings::default(),
            &MotionSettings { reduce: true },
            language_to_save(Some(&picked), &SavedLanguage::default()),
            Some(&team),
            None,
            None,
            None,
        )
        .unwrap();
        let written: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join(PREFS_FILENAME)).unwrap()).unwrap();
        assert_eq!(written["handheld"]["id"], "forge-hammer");
        assert_eq!(
            written["handheld_by_class"]["warrior"]["id"],
            "forge-hammer"
        );
        assert_eq!(written["language"], "zh-Hans");
        assert_eq!(written["reduce_motion"], true);
        assert_eq!(saved_language(), Some(zh));
        // The next launch starts in the saved language.
        let mut app = App::new();
        app.add_plugins(crate::i18n::I18nPlugin::from_environment());
        assert_eq!(crate::i18n::active(), zh);
        assert_eq!(crate::i18n::tr("pause.title"), "游戏菜单");
        assert_eq!(app.world().resource::<crate::i18n::Locale>().id(), zh);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn render_and_hud_preferences_round_trip_with_legacy_defaults() {
        let legacy: ClientPreferencesFile =
            serde_json::from_str(r#"{"schema_version":6}"#).unwrap();
        assert_eq!(legacy.render, RenderSettings::default());
        assert_eq!(legacy.hud_position, HudPositionSettings::default());
        let mut stored = legacy;
        stored.render.fps_limit = 120;
        stored.hud_position.joystick_offset = Vec2::new(-16.0, -24.0);
        stored.hud_position.combat_offset = Vec2::new(-8.0, -16.0);
        let round_trip: ClientPreferencesFile =
            serde_json::from_slice(&serde_json::to_vec(&stored).unwrap()).unwrap();
        assert_eq!(round_trip.render.fps_limit, 120);
        assert_eq!(round_trip.hud_position, stored.hud_position);
        assert_eq!(round_trip.hud_position.sanitized(), stored.hud_position);
    }

    #[test]
    fn render_and_hud_settings_reload_save_changes_and_survive_graphics_reset() {
        if crate::i18n::testing::isolated(
            "persistence::tests::render_and_hud_settings_reload_save_changes_and_survive_graphics_reset",
        ) {
            return;
        }
        let dir = scratch_dir("render-hud");
        // SAFETY: this test runs in its own subprocess, isolated above.
        unsafe {
            std::env::set_var("OMOBA_CLIENT_CONFIG_DIR", &dir);
        }
        let mut prefs = build_file_from_state(
            &LightingSettings::default(),
            &ModelScaleSettings::default(),
            CharacterChoice::Paco,
            "game.local:4000",
            "render-hud-relaunch",
            &AudioSettings::default(),
            &CameraSettings::default(),
        );
        prefs.render.fps_limit = 120;
        prefs.render.show_fps = false;
        prefs.hud_position.combat_offset = Vec2::new(-24.0, -16.0);
        write_preferences_file(&dir.join(PREFS_FILENAME), &prefs).unwrap();
        let mut app = App::new();
        app.init_resource::<LightingSettings>()
            .init_resource::<ModelScaleSettings>()
            .init_resource::<crate::team::TeamSelection>()
            .add_plugins(ClientPersistencePlugin);
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(app.world().resource::<RenderSettings>().fps_limit, 120);
        assert!(!app.world().resource::<RenderSettings>().show_fps);
        assert_eq!(
            app.world().resource::<HudPositionSettings>().combat_offset,
            Vec2::new(-24.0, -16.0)
        );
        app.world_mut().resource_mut::<RenderSettings>().fps_limit = 60;
        app.world_mut()
            .resource_mut::<HudPositionSettings>()
            .joystick_offset = Vec2::new(8.0, -8.0);
        app.update();
        let saved = read_preferences_file(&dir.join(PREFS_FILENAME)).unwrap();
        assert_eq!(saved.render.fps_limit, 60);
        assert!(!saved.render.show_fps);
        assert_eq!(saved.hud_position.joystick_offset, Vec2::new(8.0, -8.0));
        reset_graphics_to_defaults(
            &mut LightingSettings::default(),
            &mut ModelScaleSettings::default(),
            &CameraSettings {
                zoom: 0.8,
                ..default()
            },
            &mut ClientPrefsSaveGate::default(),
            CharacterChoice::Paco,
            "game.local:4000",
            "render-hud-relaunch",
            &AudioSettings::default(),
            &MotionSettings::default(),
            None,
        );
        let reset = read_preferences_file(&dir.join(PREFS_FILENAME)).unwrap();
        assert_eq!(reset.camera_zoom, Some(0.8));
        assert_eq!(reset.render, saved.render);
        assert_eq!(reset.hud_position, saved.hud_position);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn validate_accepts_socket_addr() {
        assert_eq!(
            validate_game_server_addr("127.0.0.1:4000").as_deref(),
            Some("127.0.0.1:4000")
        );
    }

    #[test]
    fn validate_accepts_host_port() {
        assert_eq!(
            validate_game_server_addr("localhost:5000").as_deref(),
            Some("localhost:5000")
        );
    }

    #[test]
    fn validate_rejects_empty_and_garbage() {
        assert!(validate_game_server_addr("").is_none());
        assert!(validate_game_server_addr("   ").is_none());
        assert!(validate_game_server_addr("nocolon").is_none());
        assert!(validate_game_server_addr("host:").is_none());
    }

    #[test]
    fn server_entry_accepts_lan_and_ipv6_but_rejects_urls_and_zero_port() {
        assert_eq!(
            validate_game_server_addr(" [::1]:4000 ").as_deref(),
            Some("[::1]:4000")
        );
        assert_eq!(
            validate_game_server_addr(" game.local.:4000 ").as_deref(),
            Some("game.local.:4000")
        );
        for invalid in [
            "https://game.local:4000",
            "game.local/path:4000",
            "127.0.0.1:0",
            "[::1]:0",
            "game..local:4000",
            "-game.local:4000",
            "game.local:65536",
        ] {
            assert!(
                validate_game_server_addr(invalid).is_none(),
                "accepted {invalid}"
            );
        }
    }

    #[test]
    fn validate_client_session_id_accepts_safe_tokens() {
        assert_eq!(
            validate_client_session_id("player_01.alpha-2").as_deref(),
            Some("player_01.alpha-2")
        );
    }

    #[test]
    fn validate_client_session_id_rejects_empty_spaces_and_long_values() {
        assert!(validate_client_session_id("").is_none());
        assert!(validate_client_session_id("bad token").is_none());
        assert!(validate_client_session_id(&"x".repeat(CLIENT_SESSION_ID_MAX_LEN + 1)).is_none());
    }

    #[test]
    fn clamp_model_respects_bounds() {
        assert_eq!(clamp_model_target_height(0.0), MIN_MODEL_TARGET_HEIGHT);
        assert_eq!(clamp_model_target_height(99.0), MAX_MODEL_TARGET_HEIGHT);
    }

    #[test]
    fn migrate_model_target_height_resets_only_legacy_defaults() {
        // Legacy world scale (old default 0.26, old range 0.08..1.2): below
        // the current minimum means "saved before the world rescale".
        assert_eq!(
            migrate_model_target_height(0.26, 1),
            DEFAULT_MODEL_TARGET_HEIGHT
        );
        assert_eq!(
            migrate_model_target_height(0.08, 2),
            DEFAULT_MODEL_TARGET_HEIGHT
        );
        assert_eq!(
            migrate_model_target_height(LEGACY_DEFAULT_MODEL_TARGET_HEIGHT, 2),
            DEFAULT_MODEL_TARGET_HEIGHT
        );
        // Old custom values survive, including values near the old default.
        for custom in [0.3, 0.5, 1.149, 1.151, 1.2, 1.45, 2.4, 3.0] {
            assert_eq!(migrate_model_target_height(custom, 2), custom);
        }
        assert_eq!(
            migrate_model_target_height(99.0, 2),
            MAX_MODEL_TARGET_HEIGHT
        );
        // A user deliberately restoring the old height after this release
        // must not have it upgraded again on every launch.
        for custom in [1.15, 1.45] {
            assert_eq!(migrate_model_target_height(custom, SCHEMA_VERSION), custom);
        }
        assert_eq!(
            migrate_model_target_height(0.26, SCHEMA_VERSION),
            MIN_MODEL_TARGET_HEIGHT
        );
    }

    #[test]
    fn schema_three_migrates_only_its_default_and_preserves_custom_sizes() {
        assert_eq!(
            migrate_model_target_height(SCHEMA_3_DEFAULT_MODEL_TARGET_HEIGHT, 3),
            DEFAULT_MODEL_TARGET_HEIGHT
        );
        for custom in [0.3, 0.5, 1.15, 1.449, 1.451, 1.8, 2.4, 3.0] {
            assert_eq!(migrate_model_target_height(custom, 3), custom);
        }
        // Older and future schemas must not mistake a custom 1.45 for schema 3's default.
        for schema in [1, 2, SCHEMA_VERSION, SCHEMA_VERSION + 1] {
            assert_eq!(migrate_model_target_height(1.45, schema), 1.45);
        }
    }

    #[test]
    fn unversioned_preferences_migrate_and_current_serialization_keeps_custom_size() {
        let legacy: ClientPreferencesFile =
            serde_json::from_str(r#"{"model_target_height":1.15}"#).unwrap();
        assert_eq!(legacy.schema_version, 1);
        assert_eq!(
            migrate_model_target_height(legacy.model_target_height.unwrap(), legacy.schema_version),
            DEFAULT_MODEL_TARGET_HEIGHT
        );

        let previous: ClientPreferencesFile =
            serde_json::from_str(r#"{"schema_version":3,"model_target_height":1.45}"#).unwrap();
        assert_eq!(
            migrate_model_target_height(
                previous.model_target_height.unwrap(),
                previous.schema_version
            ),
            DEFAULT_MODEL_TARGET_HEIGHT
        );

        for target_height in [1.15, 1.45, DEFAULT_MODEL_TARGET_HEIGHT, 2.4] {
            let saved = build_file_from_state(
                &LightingSettings::default(),
                &ModelScaleSettings { target_height },
                CharacterChoice::Paco,
                FALLBACK_GAME_SERVER_ADDR,
                "scale-migration-test",
                &AudioSettings::default(),
                &CameraSettings::default(),
            );
            let round_trip: ClientPreferencesFile =
                serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
            assert_eq!(round_trip.schema_version, SCHEMA_VERSION);
            assert_eq!(
                migrate_model_target_height(
                    round_trip.model_target_height.unwrap(),
                    round_trip.schema_version
                ),
                target_height
            );
        }
    }

    #[test]
    fn clamp_lighting_respects_bounds() {
        let s = LightingSettings {
            illuminance: 1.0,
            ambient_brightness: 999_999.0,
            ..Default::default()
        };
        let c = clamp_lighting_settings(s);
        assert_eq!(c.illuminance, MIN_LIGHT_ILLUMINANCE);
        assert_eq!(c.ambient_brightness, MAX_AMBIENT_BRIGHTNESS);
    }
}
