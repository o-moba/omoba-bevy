//! Local developer catalog evidence through the ordinary SDK/preview/match paths.
use crate::{
    frontend::{
        AppScreen, ScreenDriverPaused,
        preview::{AvatarPreview, PreviewStatus},
    },
    net::{ClientSession, GameStateSnapshot, NetworkAvatar, NetworkCommand},
    player::Player,
    team::{CharacterChoice, Team, TeamSelection},
};
use bevy::{
    app::AppExit,
    ecs::system::NonSendMarker,
    prelude::*,
    render::view::screenshot::{ScreenshotCaptured, save_to_disk},
    window::PrimaryWindow,
};
use shared::{HeroClass, handheld::HandheldSelection};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub(crate) struct SdkPackQaPlugin;
const STOCK_TEST_WEAPON: &str = "forge-hammer";

fn sdk_qa_class(weapon: &str) -> Option<HeroClass> {
    let handheld = HandheldSelection::Item(weapon.to_owned());
    let class = if weapon == "wildspark-repeater" {
        HeroClass::Wildspark
    } else {
        HeroClass::Cinderforge
    };
    handheld.compatible(class).then_some(class)
}

#[cfg(test)]
#[test]
fn sdk_avatar_smoke_uses_admitted_stock_and_hosted_props() {
    assert_eq!(
        sdk_qa_class(STOCK_TEST_WEAPON),
        Some(HeroClass::Cinderforge)
    );
    assert_eq!(
        sdk_qa_class(shared::handheld::REVIEWED_FORGE_HAMMER),
        Some(HeroClass::Cinderforge)
    );
    assert_eq!(sdk_qa_class("forge-sword"), None);
    assert_eq!(
        sdk_qa_class("wildspark-repeater"),
        Some(HeroClass::Wildspark)
    );
}

#[derive(serde::Deserialize)]
struct Pack {
    items: Vec<Item>,
}
#[derive(serde::Deserialize)]
struct Item {
    name: String,
    slug: String,
    #[serde(default)]
    sha256: String,
}
#[derive(Resource)]
struct Qa {
    directory: PathBuf,
    items: Vec<Item>,
    index: usize,
    stage: u8,
    frames: u32,
    match_index: usize,
    hero_class: HeroClass,
    weapon: String,
    test_weapon_through_collection: bool,
    started: Instant,
    readback: bool,
    captures: Vec<serde_json::Value>,
    start: Option<Vec3>,
    preview_pose: Option<(Entity, Vec<Quat>, f32)>,
    remote_pose: Option<(Entity, Vec3, Vec<Quat>, f32)>,
    collection_step: u8,
    motion_changed: Instant,
    motion_direction: u32,
    native_focused: bool,
    shot_target: Option<Handle<Image>>,
}
#[derive(Component)]
struct Shot;
impl Plugin for SdkPackQaPlugin {
    fn build(&self, app: &mut App) {
        let Some(directory) = std::env::var_os("OMOBA_SDK_PACK_QA_OUTPUT").map(PathBuf::from)
        else {
            return;
        };
        let pack: Pack = serde_json::from_slice(
            &std::fs::read(std::env::var_os("OMOBA_SDK_PACK_QA_MANIFEST").expect("pack manifest"))
                .expect("read pack"),
        )
        .expect("valid pack");
        let match_index = std::env::var("OMOBA_SDK_PACK_QA_MATCH")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        assert!(match_index < pack.items.len());
        let stage = if std::env::var_os("OMOBA_SDK_PACK_QA_MATCH_ONLY").is_some() {
            10
        } else {
            0
        };
        let requested_weapon = std::env::var("OMOBA_SDK_PACK_QA_WEAPON").ok();
        let test_weapon_through_collection = requested_weapon.is_some();
        let weapon = requested_weapon.unwrap_or_else(|| {
            if pack.items[match_index].sha256
                == omoba_passport::avatars::CHERRY_RENDITION_SHA256.trim()
            {
                "wildspark-repeater".to_owned()
            } else {
                STOCK_TEST_WEAPON.to_owned()
            }
        });
        let hero_class = sdk_qa_class(&weapon).unwrap_or_else(|| {
            panic!("SDK avatar smoke needs a class that can wear other avatars and use '{weapon}'")
        });
        let shot_target = app
            .world()
            .get_resource::<super::offscreen::Surface>()
            .map(|surface| surface.image.clone());
        app.insert_resource(Qa {
            shot_target,
            directory,
            items: pack.items,
            index: 0,
            stage,
            frames: 0,
            match_index,
            hero_class,
            weapon,
            test_weapon_through_collection,
            started: Instant::now(),
            readback: false,
            captures: vec![],
            start: None,
            preview_pose: None,
            remote_pose: None,
            collection_step: 0,
            motion_changed: Instant::now(),
            motion_direction: 0,
            native_focused: false,
        })
        .insert_resource(ScreenDriverPaused(true))
        .insert_resource(bevy::winit::WinitSettings::continuous())
        .add_systems(
            PreUpdate,
            (focus_capture_window, prepare)
                .chain()
                .after(bevy::input::InputSystems),
        )
        .add_systems(
            PostUpdate,
            observe.after(bevy::transform::TransformSystems::Propagate),
        );
    }
}
// A single desktop can focus only one native window. The two-client harness
// hands off real OS focus after each local/remote capture; never fake focus or
// bypass the production background-input cancellation policy.
fn focus_capture_window(
    mut qa: ResMut<Qa>,
    windows: Query<Entity, With<PrimaryWindow>>,
    mut last_request: Local<Option<Instant>>,
    _main: NonSendMarker,
) {
    let Ok(entity) = windows.single() else {
        return;
    };
    let allowed = std::env::var_os("OMOBA_SDK_PACK_QA_REMOTE_WEAPON").is_none()
        || qa.directory.join("focus-active").exists();
    bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
        if let Some(window) = windows.get_window(entity) {
            qa.native_focused = window.has_focus();
            if allowed
                && !qa.native_focused
                && last_request.is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
            {
                window.focus_window();
                *last_request = Some(Instant::now());
            }
        }
    });
}
fn prepare(
    mut qa: ResMut<Qa>,
    mut next: ResMut<NextState<AppScreen>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut buttons: super::TestIdPresses,
    preview: Res<AvatarPreview>,
    mut selection: ResMut<TeamSelection>,
    help: Res<crate::help_overlay::HelpOverlayVisible>,
    mut camera: ResMut<crate::camera::CameraState>,
    mut settings: ResMut<crate::camera::CameraSettings>,
) {
    if let Ok(mut w) = windows.single_mut() {
        w.resolution.set_scale_factor_override(Some(1.));
        w.resolution.set_physical_resolution(1280, 720);
    }
    if help.0 {
        buttons.press("HelpDismissButton");
    }
    qa.frames += 1;
    if qa.stage < 10 {
        // Avoid re-entering the current state and resetting the preview.
        next.as_mut().set_if_different(AppScreen::Collection);
    }
    if qa.stage == 0 {
        if selection.hero_class != qa.hero_class {
            selection.pick_class(qa.hero_class);
        }
        let weapon = qa
            .test_weapon_through_collection
            .then_some(qa.weapon.as_str());
        let equipment_ready = weapon.is_none_or(
            |id| matches!(&selection.handheld, HandheldSelection::Item(value) if value == id),
        );
        if equipment_ready && preview.slug.as_deref() == Some(&qa.items[qa.index].slug) {
            qa.collection_step = if weapon.is_some() { 3 } else { 0 };
            qa.stage = 1;
            qa.frames = 0;
        } else if qa.frames.is_multiple_of(15) {
            // Catalogue/selection refresh can replace a pressed tab in the
            // same frame. Retry visible navigation until the actual selection
            // acknowledges it; queuing SyntheticPress is not an acknowledgement.
            if !equipment_ready {
                if qa.frames.is_multiple_of(30) {
                    buttons.press("CollectionWeapons");
                } else if let Some(id) = weapon {
                    buttons.press(&format!("Handheld-{id}"));
                }
            } else if qa.frames.is_multiple_of(30) {
                buttons.press("CollectionStudio");
            } else {
                buttons.press(&format!("CollectionTile-{}", qa.items[qa.index].slug));
            }
        }
    }
    if qa.stage >= 10 {
        *camera = crate::camera::CameraState {
            zoom: crate::camera::CAMERA_MIN_ZOOM,
            ..default()
        };
        settings.zoom = crate::camera::CAMERA_MIN_ZOOM;
    }
}
fn observe(
    mut commands: Commands,
    mut qa: ResMut<Qa>,
    preview: Res<AvatarPreview>,
    assets: Res<AssetServer>,
    (session, snapshot): (Res<ClientSession>, Res<GameStateSnapshot>),
    mut outgoing: MessageWriter<NetworkCommand>,
    mut selection: ResMut<TeamSelection>,
    mut next: ResMut<NextState<AppScreen>>,
    mut exit: MessageWriter<AppExit>,
    preview_rigs: Query<(
        Entity,
        &Name,
        &crate::humanoid::RuntimeHumanoidPlayer,
        &AnimationPlayer,
    )>,
    humanoids: Res<crate::humanoid::HumanoidRuntimeLibrary>,
    routes: Query<
        (
            Option<&crate::player::MovementTarget>,
            Option<&crate::player::MovementRoute>,
        ),
        With<Player>,
    >,
    context: Res<crate::input_context::GameplayInputContext>,
    remote_actors: Query<
        (
            Entity,
            &Transform,
            &NetworkAvatar,
            &crate::model_scale::ModelScaleSource,
            &crate::humanoid::RuntimeHumanoidPlayer,
            &crate::net::PlayerHandheld,
            &crate::net::NetworkPlayerId,
            &AnimationPlayer,
        ),
        With<crate::net::RemotePlayer>,
    >,
    (models, actors, held, bones, animations): (
        Query<(
            &Name,
            &crate::model_scale::ModelScaleSource,
            &WorldAssetRoot,
        )>,
        Query<
            (
                Entity,
                &Transform,
                &NetworkAvatar,
                &crate::model_scale::ModelScaleSource,
                &crate::humanoid::RuntimeHumanoidPlayer,
            ),
            With<Player>,
        >,
        Query<(
            &crate::held_weapons::HeldWeapon,
            &Transform,
            &GlobalTransform,
            &WorldAssetRoot,
        )>,
        Query<&GlobalTransform>,
        Res<crate::sandbox::AnimationReadout>,
    ),
) {
    if qa.stage == 255 {
        return;
    }
    if qa.frames.is_multiple_of(120) {
        let progress = serde_json::json!({"stage":qa.stage,"index":qa.index,"preview":preview.slug,
            "clips":preview.clips.iter().map(|c|&c.name).collect::<Vec<_>>(),
            "player_id":snapshot.your_id,"animation":animations.0.get(&snapshot.your_id),
            "position":actors.single().ok().map(|(_,p,_,_,_)|p.translation.to_array()),
            "movement":routes.single().ok().map(|(t,r)|serde_json::json!({"target":t.map(|t|t.target.to_array()),"waypoints":r.map(|r|r.waypoints.len())})),
            "gameplay_allowed":context.gameplay_allowed(),
            "native_focused":qa.native_focused,
            "distance":actors.single().ok().and_then(|(_,pose,_,_,_)|qa.start.map(|start|pose.translation.distance(start)))});
        let _ = std::fs::write(qa.directory.join("progress.json"), progress.to_string());
    }
    if qa.started.elapsed() > Duration::from_secs(240) {
        let _ = std::fs::write(
            qa.directory.join("failure.json"),
            format!(
                "{{\"stage\":{},\"index\":{},\"error\":\"timeout\"}}",
                qa.stage, qa.index
            ),
        );
        qa.stage = 255;
        exit.write(AppExit::error());
        return;
    }
    let loaded = |scene: &WorldAssetRoot| {
        matches!(
            assets.get_recursive_dependency_load_state(scene.0.id()),
            Some(bevy::asset::RecursiveDependencyLoadState::Loaded)
        )
    };
    // The faster client keeps moving through its readback/overlap period so
    // the other rendered client can still measure replicated skeletal motion.
    if matches!(qa.stage, 12 | 14 | 15) && qa.motion_changed.elapsed() >= Duration::from_secs(1) {
        if let Ok((entity, pose, _, _, _)) = actors.single() {
            // Try different normal navigation targets around the spawn base.
            // Frame-count alternation can reverse before a slow client moves,
            // and repeatedly asking for ±X can point both ways into geometry.
            let angle = qa.motion_direction as f32 * std::f32::consts::FRAC_PI_4;
            qa.motion_direction = (qa.motion_direction + 1) % 8;
            qa.motion_changed = Instant::now();
            commands
                .entity(entity)
                .insert(crate::player::MovementTarget {
                    target: pose.translation + Vec3::new(angle.cos() * 3.0, 0.0, angle.sin() * 3.0),
                });
        }
    }
    match qa.stage {
        1 if qa.frames >= 45 && preview.status == PreviewStatus::Ready => {
            let item = &qa.items[qa.index];
            let expected = omoba_passport::store::model_asset_path(&item.slug);
            if preview.slug.as_deref() != Some(&item.slug)
                || omoba_passport::store::model_state(&item.slug)
                    != omoba_passport::store::ModelState::Ready
            {
                return;
            }
            if !models.iter().any(|(name, source, scene)| {
                name.as_str() == format!("AvatarPreviewModel-{}", item.slug)
                    && assets
                        .get_path(source.gltf.id())
                        .is_some_and(|p| p.to_string() == expected)
                    && loaded(scene)
            }) {
                return;
            }
            let Some((entity, _, rig, player)) = preview_rigs.iter().find(|(_, name, _, _)| {
                name.as_str() == format!("AvatarPreviewModel-{}", item.slug)
            }) else {
                return;
            };
            let Some(node) = preview.selected_clip().map(|clip| clip.node) else {
                return;
            };
            let Some(animation) = player.animation(node) else {
                return;
            };
            let elapsed = animation.elapsed();
            let Some((_, source, _)) = models
                .iter()
                .find(|(name, _, _)| name.as_str() == format!("AvatarPreviewModel-{}", item.slug))
            else {
                return;
            };
            let Some(semantic) = humanoids.semantic_nodes(&source.gltf) else {
                return;
            };
            let pose: Vec<_> = [
                "hips",
                "leftUpperArm",
                "rightUpperArm",
                "leftUpperLeg",
                "rightUpperLeg",
            ]
            .iter()
            .filter_map(|name| rig.joint(*semantic.get(*name)?))
            .filter_map(|joint| {
                bones
                    .get(joint)
                    .ok()
                    .map(|t| t.compute_transform().rotation)
            })
            .collect();
            if pose.len() != 5 {
                return;
            }
            let Some((old_entity, old_pose, old_elapsed)) = qa.preview_pose.as_ref() else {
                qa.preview_pose = Some((entity, pose, elapsed));
                return;
            };
            if *old_entity != entity {
                qa.preview_pose = Some((entity, pose, elapsed));
                return;
            }
            let advance = elapsed - old_elapsed;
            let rotation_delta = pose
                .iter()
                .zip(old_pose)
                .map(|(a, b)| a.angle_between(*b).abs())
                .sum::<f32>();
            if advance < 0.15 || rotation_delta < 0.0001 {
                return;
            }
            let clips: Vec<_> = preview.clips.iter().map(|c| c.name.clone()).collect();
            if !["idle", "walk", "attack", "cast", "death"]
                .iter()
                .all(|n| clips.iter().any(|c| c == n))
            {
                return;
            }
            let file = format!(
                "{:02}-{}.png",
                qa.index + 1,
                item.name.to_lowercase().replace(' ', "-")
            );
            let frame = serde_json::json!({"file":file,"name":item.name,"slug":item.slug,"model":expected,"clips":clips,"store_ready":true,"scene_loaded":true,"preview_bound":true,"animation_advance_secs":advance,"bone_rotation_delta":rotation_delta,"equipment_selected_through_ui":qa.collection_step==3,"handheld":selection.handheld});
            capture(&mut commands, &mut qa, &file, frame);
            qa.stage = 2;
        }
        2 if qa.readback => {
            qa.index += 1;
            qa.preview_pose = None;
            qa.frames = 0;
            qa.stage = if qa.index == qa.items.len() { 10 } else { 0 };
        }
        10 if session.is_connected() => {
            let slug = qa.items[qa.match_index].slug.clone();
            if omoba_passport::store::model_state(&slug) != omoba_passport::store::ModelState::Ready
            {
                return;
            }
            if qa.test_weapon_through_collection
                && omoba_passport::weapon_store::model_state(&qa.weapon)
                    != omoba_passport::store::ModelState::Ready
            {
                return;
            }
            selection.hero_class = qa.hero_class;
            selection.handheld = HandheldSelection::Item(qa.weapon.clone());
            selection.avatar = Some(slug.clone());
            selection.character = CharacterChoice::Cube;
            outgoing.write(NetworkCommand::Join {
                handheld: selection.handheld.clone(),
                team: Team::Green,
                character: CharacterChoice::Cube,
                hero_class: qa.hero_class,
                avatar: Some(slug),
                sprite_character: None,
            });
            next.set(AppScreen::InMatch);
            qa.stage = 11;
            qa.frames = 0;
        }
        11 if session.join_confirmed() && qa.frames >= 90 => {
            let Ok((entity, pose, avatar, source, rig)) = actors.single() else {
                return;
            };
            let slug = &qa.items[qa.match_index].slug;
            if avatar.0.as_ref() != Some(slug)
                || rig.model != source.gltf.id()
                || assets
                    .get_path(source.gltf.id())
                    .is_none_or(|p| p.to_string() != omoba_passport::store::model_asset_path(slug))
            {
                return;
            }
            if !held
                .iter()
                .any(|(w, _, _, scene)| w.owner == entity && w.id == qa.weapon && loaded(scene))
            {
                return;
            }
            qa.start = Some(pose.translation);
            commands
                .entity(entity)
                .insert(crate::player::MovementTarget {
                    target: pose.translation
                        + Vec3::new(3., 0., if snapshot.your_id % 2 == 0 { -3. } else { 3. }),
                });
            qa.stage = 12;
            qa.frames = 0;
        }
        // A single offscreen capture has no OS window. Native equipment and
        // two-client checks still require real focus.
        12 if qa.frames >= 12
            && (qa.native_focused
                || (qa.shot_target.is_some()
                    && !qa.test_weapon_through_collection
                    && std::env::var_os("OMOBA_SDK_PACK_QA_REMOTE_WEAPON").is_none())) =>
        {
            let Ok((entity, pose, avatar, source, rig)) = actors.single() else {
                return;
            };
            if animations
                .0
                .get(&snapshot.your_id)
                .is_none_or(|(name, _)| name != "Run")
                || pose.translation.distance(qa.start.unwrap()) < 0.2
            {
                return;
            }
            let Some((weapon, local, world, scene)) =
                held.iter().find(|(w, _, _, _)| w.owner == entity)
            else {
                return;
            };
            let Ok(hand) = bones.get(weapon.hand) else {
                return;
            };
            let error = hand
                .mul_transform(*local)
                .translation()
                .distance(world.translation());
            let frame = serde_json::json!({"file":"21-gameplay-running.png","name":qa.items[qa.match_index].name,"slug":avatar.0,
                "model":assets.get_path(source.gltf.id()).map(|p|p.to_string()),"bound_to_model":rig.model==source.gltf.id(),
                "hero_class":qa.hero_class.id(),"animation":"Run","distance":pose.translation.distance(qa.start.unwrap()),"weapon":weapon.id,
                "attachment_error":error,"scene_loaded":loaded(scene),"server_admitted":session.join_confirmed(),"player_id":snapshot.your_id,"native_focused":qa.native_focused});
            capture(&mut commands, &mut qa, "21-gameplay-running.png", frame);
            if std::env::var_os("OMOBA_SDK_PACK_QA_REMOTE_WEAPON").is_none() {
                commands
                    .entity(entity)
                    .remove::<(crate::player::MovementTarget, crate::player::MovementRoute)>();
            }
            qa.stage = 13;
        }
        13 if qa.readback && std::env::var_os("OMOBA_SDK_PACK_QA_REMOTE_WEAPON").is_some() => {
            qa.stage = 14;
            qa.frames = 0;
        }
        14 => {
            let Ok(expected_weapon) = std::env::var("OMOBA_SDK_PACK_QA_REMOTE_WEAPON") else {
                return;
            };
            let Some((entity,pose,avatar,source,rig,selection,id,player))=remote_actors.iter().find(|(_,_,_,_,_,selection,_,_)|matches!(&selection.0,shared::handheld::HandheldSelection::Item(value) if *value==expected_weapon)) else{return};
            let Some(slug) = avatar.0.as_deref() else {
                return;
            };
            if omoba_passport::store::model_state(slug) != omoba_passport::store::ModelState::Ready
                || rig.model != source.gltf.id()
                || assets
                    .get_path(source.gltf.id())
                    .is_none_or(|p| p.to_string() != omoba_passport::store::model_asset_path(slug))
            {
                return;
            }
            let Some((weapon, local, world, scene)) = held.iter().find(|(weapon, _, _, scene)| {
                weapon.owner == entity && weapon.id == expected_weapon && loaded(scene)
            }) else {
                return;
            };
            let Some(definition) = omoba_passport::weapon_store::definition(&expected_weapon)
            else {
                return;
            };
            if !definition.model.starts_with("ekza://weapons/")
                || assets
                    .get_path(scene.0.id())
                    .is_none_or(|p| p.to_string() != format!("{}#Scene0", definition.model))
            {
                return;
            }
            let Some(semantic) = humanoids.semantic_nodes(&source.gltf) else {
                return;
            };
            let rotations: Vec<_> = [
                "hips",
                "leftUpperArm",
                "rightUpperArm",
                "leftUpperLeg",
                "rightUpperLeg",
            ]
            .iter()
            .filter_map(|name| rig.joint(*semantic.get(*name)?))
            .filter_map(|joint| {
                bones
                    .get(joint)
                    .ok()
                    .map(|t| t.compute_transform().rotation)
            })
            .collect();
            if rotations.len() != 5 {
                return;
            }
            let elapsed = player
                .playing_animations()
                .map(|(_, animation)| animation.elapsed())
                .fold(0.0_f32, f32::max);
            let Some((old_entity, old_position, old_rotation, old_elapsed)) =
                qa.remote_pose.as_ref()
            else {
                qa.remote_pose = Some((entity, pose.translation, rotations, elapsed));
                return;
            };
            if *old_entity != entity {
                qa.remote_pose = Some((entity, pose.translation, rotations, elapsed));
                return;
            }
            let distance = pose.translation.distance(*old_position);
            let rotation_delta = rotations
                .iter()
                .zip(old_rotation)
                .map(|(a, b)| a.angle_between(*b).abs())
                .sum::<f32>();
            if elapsed < *old_elapsed {
                qa.remote_pose = Some((entity, pose.translation, rotations, elapsed));
                return;
            }
            let advance = elapsed - old_elapsed;
            if advance < 0.15 || distance < 0.1 || rotation_delta < 0.0001 {
                return;
            }
            let Ok(hand) = bones.get(weapon.hand) else {
                return;
            };
            let error = hand
                .mul_transform(*local)
                .translation()
                .distance(world.translation());
            if error > 0.0001 {
                return;
            }
            if id.0 == snapshot.your_id
                || selection.0 != shared::handheld::HandheldSelection::Item(expected_weapon.clone())
            {
                return;
            }
            let frame = serde_json::json!({"file":"22-remote-equipped.png","remote_player_id":id.0,"local_player_id":snapshot.your_id,"slug":slug,"model":omoba_passport::store::model_asset_path(slug),"weapon":weapon.id,"weapon_model":definition.model,"scene_loaded":true,"bound_to_model":true,"replicated_selection_verified":true,"distance":distance,"animation_advance_secs":advance,"bone_rotation_delta":rotation_delta,"attachment_error":error});
            capture(&mut commands, &mut qa, "22-remote-equipped.png", frame);
            qa.stage = 15;
            qa.frames = 0;
        }
        13 | 15 if qa.readback && (qa.stage == 13 || qa.frames >= 120) => {
            let public_studio =
                std::env::var("OMOBA_SDK_PACK_QA_LIVE_REGISTRY").is_ok_and(|value| value == "1");
            let report = serde_json::json!({"pass":true,"local_developer_catalog":!public_studio,"public_studio":public_studio,"locale":"en","pixels":[1280,720],"captures":qa.captures});
            let summary = qa.directory.join("qa-summary.json");
            if !summary.exists() {
                std::fs::write(&summary, serde_json::to_vec_pretty(&report).unwrap())
                    .expect("save evidence");
            }
            // Keep the real actor alive and moving until the independent peer
            // has finished its own rendering assertions. Fixed frame overlap
            // races network downloads and slow rendering on the second client.
            if qa.stage == 15
                && std::env::var_os("OMOBA_SDK_PACK_QA_HOLD_FOR_PEER").is_some()
                && !qa.directory.join("peer-complete").exists()
            {
                return;
            }
            qa.stage = 255;
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}
fn capture(commands: &mut Commands, qa: &mut Qa, file: &str, frame: serde_json::Value) {
    qa.readback = false;
    qa.captures.push(frame);
    commands
        .spawn((super::offscreen::screenshot(qa.shot_target.as_ref()), Shot))
        .observe(save_to_disk(qa.directory.join(file)))
        .observe(
            |event: On<ScreenshotCaptured>, shots: Query<(), With<Shot>>, mut qa: ResMut<Qa>| {
                if shots.contains(event.entity)
                    && event.image.width() == 1280
                    && event.image.height() == 720
                {
                    qa.readback = true;
                }
            },
        );
}
