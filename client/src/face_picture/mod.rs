//! Local face texture for models with the OMOBA_Face material. Profile mode
//! follows the same portrait as the profile card, including later catalog loads.
#[cfg(target_os = "android")]
mod android;
mod bitmap;
mod looks;
mod loops;
use ekza_bevy_sdk::face::{FaceAnimation, MAX_BYTES};
pub(crate) use loops::{IMPORTED, bundled};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop;
#[cfg(target_os = "ios")]
mod ios;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use crossbeam_channel::{Receiver, TryRecvError};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::{frontend::card::ProfileCard, team::AvatarThumbnails, world::LocalFacePortrait};

const EDGE: u32 = 256;
const PIXELS: usize = (EDGE * EDGE * 4) as usize;
const MAX_FILE: usize = 16 * 1024 * 1024;
const MAGIC: &[u8] = b"OMFP\x01";

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum FaceChoice {
    #[default]
    Profile,
    Custom,
    Black,
    Loop(u8),
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum PickError {
    File,
    Picker,
    Animation,
    Save,
}

impl PickError {
    fn key(self) -> &'static str {
        match self {
            Self::Animation => "collection.face.invalid_loop",
            Self::File => "collection.face.error_file",
            Self::Picker => "collection.face.error_picker",
            Self::Save => "collection.face.error_save",
        }
    }
}

#[derive(Default)]
struct Saved {
    choice: FaceChoice,
    rgba: Vec<u8>,
    profile_rgba: Vec<u8>,
    imported: Option<FaceAnimation>,
}

impl Saved {
    fn load_or_initial(path: Option<&Path>) -> Self {
        path.and_then(Self::read).unwrap_or_else(|| Self {
            // The first bundled slot is Ember Wink. Never put a profile photo
            // onto a model unless the player has chosen Profile explicitly.
            choice: FaceChoice::Loop(0),
            ..default()
        })
    }

    fn read(path: &Path) -> Option<Self> {
        let bytes = read_limited(path, 2 * PIXELS + MAX_BYTES + MAGIC.len() + 2).ok()?;
        let (&tag, content) = bytes.strip_prefix(MAGIC)?.split_first()?;
        let (&flags, pixels) = content.split_first()?;
        let image_len = (flags & 3).count_ones() as usize * PIXELS;
        if flags > 7 || pixels.len() < image_len || (pixels.len() > image_len) != (flags & 4 != 0) {
            return None;
        }
        let (pixels, extra) = pixels.split_at(image_len);
        let imported = if extra.is_empty() {
            None
        } else {
            Some(FaceAnimation::from_json(extra).ok()?)
        };
        let custom_len = if flags & 1 != 0 { PIXELS } else { 0 };
        let (custom, profile) = pixels.split_at(custom_len);
        let choice = match tag {
            0 => FaceChoice::Profile,
            1 if !custom.is_empty() => FaceChoice::Custom,
            2 => FaceChoice::Black,
            255 if imported.is_some() => FaceChoice::Loop(IMPORTED),
            3..=254 if ((tag - 3) as usize) < bundled().len() => FaceChoice::Loop(tag - 3),
            _ => return None,
        };
        Some(Self {
            choice,
            rgba: custom.to_vec(),
            profile_rgba: profile.to_vec(),
            imported,
        })
    }

    fn write(
        path: &Path,
        choice: FaceChoice,
        rgba: &[u8],
        profile: &[u8],
        imported: Option<&FaceAnimation>,
    ) -> io::Result<()> {
        let dir = path.parent().ok_or(io::ErrorKind::NotFound)?;
        fs::create_dir_all(dir)?;
        let nonce = getrandom::u64().map_err(|_| io::ErrorKind::Other)?;
        let tmp = dir.join(format!(".face-{nonce:016x}.tmp"));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        let result = (|| {
            file.write_all(MAGIC)?;
            file.write_all(&[match choice {
                FaceChoice::Profile => 0,
                FaceChoice::Custom => 1,
                FaceChoice::Black => 2,
                FaceChoice::Loop(id) => id.checked_add(3).ok_or(io::ErrorKind::InvalidData)?,
            }])?;
            let flags = u8::from(!rgba.is_empty())
                | (u8::from(!profile.is_empty()) << 1)
                | (u8::from(imported.is_some()) << 2);
            file.write_all(&[flags])?;
            file.write_all(rgba)?;
            file.write_all(profile)?;
            if let Some(animation) = imported {
                file.write_all(&animation.to_json())?;
            }
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

fn read_limited(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let file = fs::File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

#[derive(Default, Copy, Clone, PartialEq, Eq)]
enum Destination {
    #[default]
    Face,
    ProfileCard,
    Animation,
}

type PickResult = Result<Option<Vec<u8>>, PickError>;

#[derive(Resource, Default)]
pub(crate) struct FacePicture {
    saved: Saved,
    looks: looks::Looks,
    reduced_motion: bool,
    frames: std::collections::HashMap<u8, loops::Frames>,
    path: Option<PathBuf>,
    image: Option<Handle<Image>>,
    profile_image: Option<Handle<Image>>,
    profile_available: bool,
    target: Destination,
    pending: Option<Receiver<PickResult>>,
    discard_pending: bool,
    error: Option<(Destination, PickError)>,
}

impl FacePicture {
    pub(crate) fn choice(&self) -> FaceChoice {
        self.looks
            .choice()
            .filter(|choice| match choice {
                FaceChoice::Custom => self.image.is_some(),
                FaceChoice::Loop(slot) => self.frames.contains_key(slot),
                _ => true,
            })
            .unwrap_or(self.saved.choice)
    }
    pub(crate) fn profile_photo(&self) -> Option<&Handle<Image>> {
        self.profile_image.as_ref()
    }
    pub(crate) fn has_profile_photo(&self) -> bool {
        self.profile_available
    }
    pub(crate) fn has_custom_photo(&self) -> bool {
        self.image.is_some()
    }
    pub(crate) fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub(crate) fn error_key(&self) -> Option<&'static str> {
        self.scoped_error(Destination::Face)
            .or_else(|| self.scoped_error(Destination::Animation))
    }
    pub(crate) fn profile_error_key(&self) -> Option<&'static str> {
        self.scoped_error(Destination::ProfileCard)
    }
    fn scoped_error(&self, destination: Destination) -> Option<&'static str> {
        self.error
            .filter(|(target, _)| *target == destination)
            .map(|(_, e)| e.key())
    }

    pub(crate) fn choose(&mut self, choice: FaceChoice) {
        if let FaceChoice::Loop(i) = choice
            && !self.frames.contains_key(&i)
        {
            return;
        }
        if choice == FaceChoice::Custom && self.image.is_none() {
            self.pick_file();
            return;
        }
        if self.target != Destination::ProfileCard {
            self.discard_pending = self.busy();
        }
        self.error = None;
        if let Some(hero) = self.looks.hero {
            if self
                .looks
                .save(hero, |look| look.face = Some(choice))
                .is_err()
            {
                self.error = Some((Destination::Face, PickError::Save));
            }
            return;
        }
        if self.saved.choice == choice {
            return;
        }
        if self
            .persist(choice, &self.saved.rgba, &self.saved.profile_rgba)
            .is_ok()
        {
            self.saved.choice = choice;
        } else {
            self.error = Some((Destination::Face, PickError::Save));
        }
    }

    fn persist(&self, choice: FaceChoice, rgba: &[u8], profile: &[u8]) -> Result<(), PickError> {
        let path = self.path.as_deref().ok_or(PickError::Save)?;
        let fallback = if self.looks.hero.is_some() {
            self.saved.choice
        } else {
            choice
        };
        Saved::write(path, fallback, rgba, profile, self.saved.imported.as_ref())
            .map_err(|_| PickError::Save)
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(crate) fn pick_animation(&mut self) {
        self.open_picker(Destination::Animation);
    }
    pub(crate) fn pick_file(&mut self) {
        self.open_picker(Destination::Face);
    }
    pub(crate) fn pick_profile_photo(&mut self) {
        self.open_picker(Destination::ProfileCard);
    }
    pub(crate) fn clear_profile_photo(&mut self) {
        if self.target == Destination::ProfileCard {
            self.discard_pending = self.busy();
        }
        self.error = None;
        if self.profile_image.is_none() {
            return;
        }
        if self.persist(self.choice(), &self.saved.rgba, &[]).is_err() {
            self.error = Some((Destination::ProfileCard, PickError::Save));
            return;
        }
        self.saved.profile_rgba.clear();
        self.profile_image = None;
    }

    fn finish_choice(&mut self, choice: FaceChoice) {
        if self.looks.hero.is_some() {
            self.choose(choice);
        } else {
            self.saved.choice = choice;
        }
    }

    fn finish_pick(&mut self, reply: PickResult, images: &mut Assets<Image>) {
        match reply {
            Ok(Some(pixels)) => match self.target {
                Destination::Animation => {
                    let Ok(animation) = FaceAnimation::from_json(&pixels) else {
                        self.error = Some((self.target, PickError::Animation));
                        return;
                    };
                    let choice = FaceChoice::Loop(IMPORTED);
                    let previous = self.saved.imported.replace(animation);
                    if self
                        .persist(choice, &self.saved.rgba, &self.saved.profile_rgba)
                        .is_err()
                    {
                        self.saved.imported = previous;
                        self.error = Some((self.target, PickError::Save));
                        return;
                    }
                    self.frames.insert(
                        IMPORTED,
                        loops::Frames::upload(self.saved.imported.as_ref().unwrap(), images),
                    );
                    self.finish_choice(choice);
                }
                Destination::Face => {
                    if self
                        .persist(FaceChoice::Custom, &pixels, &self.saved.profile_rgba)
                        .is_err()
                    {
                        self.error = Some((self.target, PickError::Save));
                        return;
                    }
                    self.image = Some(texture(pixels.clone(), images));
                    self.finish_choice(FaceChoice::Custom);
                    self.saved.rgba = pixels;
                }
                Destination::ProfileCard => {
                    if self
                        .persist(self.choice(), &self.saved.rgba, &pixels)
                        .is_err()
                    {
                        self.error = Some((self.target, PickError::Save));
                        return;
                    }
                    self.profile_image = Some(texture(pixels.clone(), images));
                    self.saved.profile_rgba = pixels;
                }
            },
            Ok(None) => {}
            Err(error) => self.error = Some((self.target, error)),
        }
    }

    fn open_picker(&mut self, target: Destination) {
        if self.busy() {
            return;
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.error = None;
        self.discard_pending = false;
        self.pending = Some(rx);
        self.target = target;
        std::thread::spawn(move || {
            #[cfg(target_os = "android")]
            use android as platform;
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            use desktop as platform;
            #[cfg(target_os = "ios")]
            use ios as platform;
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if target == Destination::Animation {
                let _ = tx.send(platform::pick_animation());
                return;
            }
            let reply = platform::pick()
                .and_then(|data| data.map(|data| bitmap::portrait(&data)).transpose());
            let _ = tx.send(reply);
        });
    }
}

fn texture(rgba: Vec<u8>, images: &mut Assets<Image>) -> Handle<Image> {
    images.add(Image::new(
        Extent3d {
            width: EDGE,
            height: EDGE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

fn load_region(
    motion: Option<Res<crate::ui::living_background::MotionSettings>>,
    mut face: ResMut<FacePicture>,
    mut images: ResMut<Assets<Image>>,
    mut market: Local<Option<shared::market::Market>>,
) {
    let active = shared::region::market();
    if *market != Some(active) {
        *market = Some(active);
        let path = crate::platform::settings_directory().map(|dir| dir.join("avatar-face.bin"));
        let saved = Saved::load_or_initial(path.as_deref());
        let image = (!saved.rgba.is_empty()).then(|| texture(saved.rgba.clone(), &mut images));
        let profile_image = (!saved.profile_rgba.is_empty())
            .then(|| texture(saved.profile_rgba.clone(), &mut images));
        *face = FacePicture {
            saved,
            image,
            profile_image,
            path,
            ..default()
        };
        face.prepare(&mut images);
    }
    let reduced = motion.is_some_and(|m| m.reduce);
    if face.reduced_motion != reduced {
        face.reduced_motion = reduced;
    }
}

fn poll(mut face: ResMut<FacePicture>, mut images: ResMut<Assets<Image>>) {
    let Some(pending) = face.pending.as_ref() else {
        return;
    };
    let reply = match pending.try_recv() {
        Err(TryRecvError::Empty) => return,
        Err(TryRecvError::Disconnected) => Err(PickError::Picker),
        Ok(reply) => reply,
    };
    face.pending = None;
    if face.discard_pending {
        return;
    }
    face.finish_pick(reply, &mut images);
}

fn resolve(
    mut face: ResMut<FacePicture>,
    card: Res<ProfileCard>,
    thumbs: Res<AvatarThumbnails>,
    images: Res<Assets<Image>>,
    mut portrait: ResMut<LocalFacePortrait>,
    time: Res<Time<Real>>,
) {
    let profile = card
        .display_portrait(&thumbs, face.profile_photo())
        .filter(|image| images.contains(image.id()));
    if face.profile_available != profile.is_some() {
        face.profile_available = profile.is_some();
    }
    let desired = match face.choice() {
        FaceChoice::Profile => profile,
        FaceChoice::Custom => face.image.clone(),
        FaceChoice::Black => None,
        FaceChoice::Loop(slot) => face
            .loop_frame(slot, time.elapsed().as_millis() as u64)
            .cloned(),
    };
    if portrait.0 != desired {
        portrait.0 = desired;
    }
}

pub(crate) struct FacePicturePlugin;
impl Plugin for FacePicturePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FacePicture>()
            .init_resource::<LocalFacePortrait>()
            .add_systems(
                Update,
                (load_region, looks::bind, poll, resolve)
                    .chain()
                    .after(crate::account_region::ActivateRegion),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::card::ProfileCard;
    use crate::team::AvatarThumbnails;

    #[test]
    fn profile_mode_tracks_card_and_personal_photo_without_losing_a_saved_override() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<FacePicture>()
            .init_resource::<LocalFacePortrait>()
            .init_resource::<AvatarThumbnails>();
        app.add_systems(Update, resolve);
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let first = images.add(Image::default());
        let next = images.add(Image::default());
        let custom = images.add(Image::default());
        let personal = images.add(Image::default());
        let mut thumbs = app.world_mut().resource_mut::<AvatarThumbnails>();
        thumbs.0.insert("first".into(), first.clone());
        thumbs.0.insert("next".into(), next.clone());
        app.insert_resource(ProfileCard {
            showcase_avatar: Some("first".into()),
            ..default()
        });
        let selected = |app: &App| app.world().resource::<LocalFacePortrait>().0.clone();
        app.update();
        assert_eq!(selected(&app), Some(first));
        app.world_mut()
            .resource_mut::<ProfileCard>()
            .showcase_avatar = Some("next".into());
        app.update();
        assert_eq!(selected(&app), Some(next.clone()));
        let mut face = app.world_mut().resource_mut::<FacePicture>();
        face.image = Some(custom.clone());
        face.profile_image = Some(personal.clone());
        app.update();
        assert_eq!(selected(&app), Some(personal.clone()));
        app.world_mut().resource_mut::<FacePicture>().saved.choice = FaceChoice::Custom;
        app.update();
        assert_eq!(selected(&app), Some(custom));
        app.world_mut().resource_mut::<FacePicture>().saved.choice = FaceChoice::Black;
        app.update();
        assert_eq!(selected(&app), None);
        app.world_mut().resource_mut::<FacePicture>().saved.choice = FaceChoice::Profile;
        app.update();
        assert_eq!(selected(&app), Some(personal));
        app.world_mut().resource_mut::<FacePicture>().profile_image = None;
        app.update();
        assert_eq!(selected(&app), Some(next));
    }

    #[test]
    fn picked_photo_survives_cancel_failed_import_and_restart() {
        let dir =
            std::env::temp_dir().join(format!("omoba-face-pick-{:x}", getrandom::u64().unwrap()));
        let path = dir.join("avatar-face.bin");
        let mut face = FacePicture {
            path: Some(path.clone()),
            target: Destination::ProfileCard,
            ..default()
        };
        let mut images = Assets::<Image>::default();
        let photo =
            bitmap::portrait(include_bytes!("../../assets/avatars/set01-warrior.jpg")).unwrap();
        face.finish_pick(Ok(Some(photo.clone())), &mut images);
        assert_eq!(face.choice(), FaceChoice::Profile);
        assert!(images.contains(face.profile_photo().unwrap().id()));
        face.target = Destination::Face;
        face.finish_pick(Ok(None), &mut images);
        face.finish_pick(bitmap::portrait(b"invalid").map(Some), &mut images);
        assert_eq!(face.error_key(), Some("collection.face.error_file"));
        assert!(face.profile_error_key().is_none());
        assert_eq!(Saved::read(&path).unwrap().profile_rgba, photo);
        let custom =
            bitmap::portrait(include_bytes!("../../assets/avatars/set01-ranger.jpg")).unwrap();
        face.finish_pick(Ok(Some(custom.clone())), &mut images);
        assert_eq!(face.choice(), FaceChoice::Custom);
        face.choose(FaceChoice::Profile);
        let restored = Saved::read(&path).unwrap();
        assert_eq!(restored.choice, FaceChoice::Profile);
        assert_eq!(restored.rgba, custom);
        assert_eq!(restored.profile_rgba, photo);
        face.clear_profile_photo();
        let restored = Saved::read(&path).unwrap();
        assert!(restored.profile_rgba.is_empty());
        assert_eq!(restored.rgba, custom);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn imported_loop_is_atomic_and_can_be_reselected_after_restart() {
        let path = std::env::temp_dir().join(format!("omoba-loop-{:x}", getrandom::u64().unwrap()));
        let mut face = FacePicture {
            path: Some(path.clone()),
            target: Destination::Animation,
            ..default()
        };
        let mut images = Assets::<Image>::default();
        face.prepare(&mut images);
        let mut custom: serde_json::Value =
            serde_json::from_slice(&bundled()[0].to_json()).unwrap();
        custom["name"] = serde_json::json!("Imported");
        face.finish_pick(Ok(Some(serde_json::to_vec(&custom).unwrap())), &mut images);
        assert_eq!(face.choice(), FaceChoice::Loop(IMPORTED));
        assert_eq!(face.loop_name(), Some("Imported"));
        face.finish_pick(Ok(Some(b"{}".to_vec())), &mut images);
        assert_eq!(face.error_key(), Some("collection.face.invalid_loop"));
        face.choose(FaceChoice::Loop(6));
        let mut restored = FacePicture {
            saved: Saved::read(&path).unwrap(),
            path: Some(path.clone()),
            ..default()
        };
        restored.prepare(&mut images);
        assert_eq!(restored.choice(), FaceChoice::Loop(6));
        restored.choose(FaceChoice::Loop(IMPORTED));
        assert_eq!(restored.loop_name(), Some("Imported"));
        assert_eq!(
            Saved::read(&path).unwrap().choice,
            FaceChoice::Loop(IMPORTED)
        );
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn preferences_round_trip_both_pictures_and_reject_a_partial_write() {
        let tmp =
            std::env::temp_dir().join(format!("omoba-face-test-{:x}", getrandom::u64().unwrap()));
        let path = tmp.join("avatar-face.bin");
        assert_eq!(
            Saved::load_or_initial(Some(&path)).choice,
            FaceChoice::Loop(0)
        );
        assert!(!path.exists());
        let a = vec![12; PIXELS];
        let b = vec![23; PIXELS];
        Saved::write(&path, FaceChoice::Black, &a, &b, None).unwrap();
        let saved = Saved::load_or_initial(Some(&path));
        assert_eq!(saved.choice, FaceChoice::Black);
        assert_eq!(saved.rgba, a);
        assert_eq!(saved.profile_rgba, b);
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(239)
            .unwrap();
        assert!(Saved::read(&path).is_none());
        fs::remove_file(path).unwrap();
        fs::remove_dir(tmp).unwrap();
    }
}
