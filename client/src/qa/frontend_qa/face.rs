//! Face picker smoke. A fresh config exercises the platform file dialog. A config
//! with a previously imported picture exercises reusing it without opening a dialog.
use super::*;
use crate::{
    face_picture::{FaceChoice, FacePicture},
    qa::{TestIdPresses, offscreen},
    world::{FACE_MATERIAL_NAME, LocalFacePortrait},
};
use bevy::gltf::{GltfMaterial, GltfMaterialName};

pub(super) fn register(app: &mut App, directory: PathBuf) {
    std::fs::create_dir_all(&directory).expect("create face QA output");
    app.insert_resource(FaceQa {
        screenshot: directory.join("collection-face.png"),
        started: Instant::now(),
        original: None,
        ready_frames: 0,
        slug: std::env::var("OMOBA_AVATAR_QA_SLUG").ok(),
        step: Step::Home,
    })
    .add_systems(Update, drive);
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Home,
    Collection,
    CheckDefault,
    CheckBlack,
    CheckLoop,
    WaitLoop,
    FinishLoop,
    CheckCustom,
    Capture,
    CheckProfile,
    OpenCard,
    CheckCard,
    AwaitCardPhoto,
    CheckCleared,
}

#[derive(Resource)]
struct FaceQa {
    screenshot: PathBuf,
    started: Instant,
    original: Option<Handle<Image>>,
    ready_frames: u8,
    slug: Option<String>,
    step: Step,
}

fn drive(
    mut commands: Commands,
    mut qa: ResMut<FaceQa>,
    mut controls: TestIdPresses,
    preview: Res<AvatarPreview>,
    gltfs: Res<Assets<Gltf>>,
    source_materials: Res<Assets<GltfMaterial>>,
    face: Res<FacePicture>,
    local: Res<LocalFacePortrait>,
    primitives: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    materials: Res<Assets<StandardMaterial>>,
    surface: Option<Res<offscreen::Surface>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    nodes: Query<(&crate::ui::TestId, &ComputedNode, &UiGlobalTransform)>,
    mut exit: MessageWriter<AppExit>,
) {
    if qa.started.elapsed() > Duration::from_secs(120) || face.error_key().is_some() {
        error!("Face QA failed at {:?}: {:?}", qa.step, face.error_key());
        exit.write(AppExit::error());
        return;
    }
    // Check the glTF primitive's actual material, including restoration of its
    // original unlit black finish when the player switches the image off.
    let applied = |choice| {
        face.choice() == choice
            && preview.supports_face_picture(&gltfs) == Some(true)
            && primitives.iter().any(|(name, binding)| {
                name.0 == FACE_MATERIAL_NAME
                    && materials.get(&binding.0).is_some_and(|mat| {
                        mat.unlit
                            && if choice == FaceChoice::Black {
                                local.0.is_none()
                                    && gltfs.iter().any(|(_, gltf)| {
                                        gltf.named_materials
                                            .get(FACE_MATERIAL_NAME)
                                            .and_then(|handle| source_materials.get(handle))
                                            .is_some_and(|source| {
                                                source.base_color == mat.base_color
                                                    && source.base_color_texture
                                                        == mat.base_color_texture
                                            })
                                    })
                            } else {
                                local.0.is_some() && mat.base_color_texture == local.0
                            }
                    })
            })
    };
    qa.step = match qa.step {
        Step::Home if controls.press("HomeCollection") => Step::Collection,
        Step::Collection => {
            if let Some(slug) = qa.slug.as_deref() {
                if preview.slug.as_deref() != Some(slug) {
                    controls.press(&format!("CollectionTile-{slug}"));
                    return;
                }
                if preview.supports_face_picture(&gltfs) != Some(true) {
                    return;
                }
            }
            if !controls.press("CollectionFace") {
                return;
            }
            Step::CheckDefault
        }
        Step::CheckDefault
            if std::env::var("OMOBA_FACE_LOOP_QA").as_deref() == Ok("1")
                && controls.press("FaceLoop-0") =>
        {
            Step::CheckLoop
        }
        Step::CheckLoop if applied(FaceChoice::Loop(0)) => {
            qa.original.clone_from(&local.0);
            Step::WaitLoop
        }
        Step::WaitLoop if applied(FaceChoice::Loop(0)) && local.0 != qa.original => {
            commands
                .spawn(offscreen::screenshot(surface.as_deref().map(|s| &s.image)))
                .observe(save_to_disk(qa.screenshot.clone()))
                .observe(|_: On<ScreenshotCaptured>, mut qa: ResMut<FaceQa>| {
                    qa.step = Step::FinishLoop;
                });
            Step::Capture
        }
        Step::FinishLoop if qa.screenshot.is_file() => {
            exit.write(AppExit::Success);
            return;
        }
        Step::CheckDefault if applied(FaceChoice::Loop(0)) => {
            controls.press("FaceUseProfile");
            Step::CheckDefault
        }
        Step::CheckDefault if applied(FaceChoice::Profile) && controls.press("FaceBlack") => {
            qa.original.clone_from(&local.0);
            Step::CheckBlack
        }
        Step::CheckBlack if applied(FaceChoice::Black) => {
            let button = if face.has_custom_photo() {
                "FaceUseSaved"
            } else {
                "FaceChooseImage"
            };
            if !controls.press(button) {
                return;
            }
            Step::CheckCustom
        }
        Step::CheckCustom if applied(FaceChoice::Custom) && local.0 != qa.original => {
            // Material and glyph changes reach the render world after the UI
            // systems. Let the preview's render target settle before readback.
            qa.ready_frames += 1;
            if qa.ready_frames < 24 {
                return;
            }
            qa.ready_frames = 0;
            commands
                .spawn(offscreen::screenshot(surface.as_deref().map(|s| &s.image)))
                .observe(save_to_disk(qa.screenshot.clone()))
                .observe(
                    |_: On<ScreenshotCaptured>,
                     mut qa: ResMut<FaceQa>,
                     mut controls: TestIdPresses| {
                        if controls.press("FaceUseProfile") {
                            qa.step = Step::CheckProfile;
                        }
                    },
                );
            Step::Capture
        }
        Step::CheckProfile
            if applied(FaceChoice::Profile)
                && local.0 == qa.original
                && qa.screenshot.is_file()
                && controls.press("CollectionBack") =>
        {
            Step::OpenCard
        }
        Step::OpenCard if controls.press("HomeCustomizeCard") => Step::CheckCard,
        Step::AwaitCardPhoto if face.profile_photo().is_some() => Step::CheckCard,
        Step::CheckCard => {
            let Ok(window) = windows.single() else {
                return;
            };
            let viewport = window.physical_size().as_vec2();
            let visible = |id: &str| {
                nodes.iter().any(|(key, node, transform)| {
                    let size = node.size() * transform.to_scale_angle_translation().0.abs();
                    key.as_str() == id
                        && size.min_element() > 0.0
                        && fits(transform.translation - size * 0.5, size, viewport)
                })
            };
            if !visible("CardChoosePhoto") {
                return;
            }
            if face.profile_photo().is_none() {
                if controls.press("CardChoosePhoto") {
                    qa.step = Step::AwaitCardPhoto;
                }
                return;
            }
            if !visible("CardUseAvatarPortrait") || face.profile_photo() != local.0.as_ref() {
                return;
            }
            qa.ready_frames += 1;
            if qa.ready_frames < 12 {
                return;
            }
            qa.original.clone_from(&local.0);
            commands
                .spawn(offscreen::screenshot(surface.as_deref().map(|s| &s.image)))
                .observe(save_to_disk(
                    qa.screenshot.with_file_name("profile-photo.png"),
                ))
                .observe(
                    |_: On<ScreenshotCaptured>,
                     mut qa: ResMut<FaceQa>,
                     mut controls: TestIdPresses| {
                        if controls.press("CardUseAvatarPortrait") {
                            qa.step = Step::CheckCleared;
                        }
                    },
                );
            Step::Capture
        }
        Step::CheckCleared
            if face.profile_photo().is_none()
                && local.0.is_some()
                && local.0 != qa.original
                && qa.screenshot.with_file_name("profile-photo.png").is_file() =>
        {
            info!(
                avatar = ?qa.slug,
                "Face QA passed. The model showed the profile, black mask, custom image, and restored profile. Clearing the card photo restored the showcase portrait."
            );
            exit.write(AppExit::Success);
            return;
        }
        _ => return,
    };
}
