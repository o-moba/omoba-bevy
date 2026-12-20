//! The SDK owns the file format, clock and drawing. A frame is uploaded only
//! once and shared between the picker, local avatar and preview.
use super::*;
use ekza_bevy_sdk::face::{EDGE as SIDE, FaceAnimation};
use std::sync::OnceLock;

pub(crate) const IMPORTED: u8 = 252;

// Order is an append-only save-file contract. Keep retired slots reserved.
pub(crate) fn bundled() -> &'static [FaceAnimation] {
    static LOOPS: OnceLock<Vec<FaceAnimation>> = OnceLock::new();
    LOOPS.get_or_init(|| {
        let entries: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../assets/faces/defaults.json"))
                .expect("face catalog");
        assert!(entries.len() <= IMPORTED as usize);
        entries
            .into_iter()
            .map(|v| {
                FaceAnimation::from_json(v.to_string().as_bytes()).expect("validated bundled face")
            })
            .collect()
    })
}

pub(super) struct Frames(Vec<Handle<Image>>);
impl Frames {
    pub(super) fn upload(animation: &FaceAnimation, images: &mut Assets<Image>) -> Self {
        Self(
            (0..animation.frame_count())
                .map(|i| {
                    images.add(Image::new(
                        Extent3d {
                            width: SIDE as u32,
                            height: SIDE as u32,
                            depth_or_array_layers: 1,
                        },
                        TextureDimension::D2,
                        animation.rgba(i).expect("validated frame"),
                        TextureFormat::Rgba8UnormSrgb,
                        RenderAssetUsages::default(),
                    ))
                })
                .collect(),
        )
    }
}

impl FacePicture {
    pub(crate) fn loop_frame(&self, slot: u8, ms: u64) -> Option<&Handle<Image>> {
        let animation = if slot == IMPORTED {
            self.saved.imported.as_ref()?
        } else {
            bundled().get(slot as usize)?
        };
        let elapsed = if self.reduced_motion { 0 } else { ms };
        self.frames
            .get(&slot)?
            .0
            .get(animation.frame_index(elapsed))
    }
    pub(crate) fn loop_name(&self) -> Option<&str> {
        match self.choice() {
            FaceChoice::Loop(IMPORTED) => Some(self.saved.imported.as_ref()?.name()),
            FaceChoice::Loop(i) => Some(bundled().get(i as usize)?.name()),
            _ => None,
        }
    }
    pub(crate) fn has_import(&self) -> bool {
        self.saved.imported.is_some()
    }

    pub(super) fn prepare(&mut self, images: &mut Assets<Image>) {
        for (i, animation) in bundled().iter().enumerate() {
            self.frames
                .insert(i as u8, Frames::upload(animation, images));
        }
        if let Some(animation) = &self.saved.imported {
            self.frames
                .insert(IMPORTED, Frames::upload(animation, images));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_animated_defaults_share_stable_image_handles() {
        let mut face = FacePicture::default();
        let mut images = Assets::<Image>::default();
        face.prepare(&mut images);
        assert!(bundled().len() >= 7);
        for (i, a) in bundled().iter().enumerate() {
            let sample = |ms| face.loop_frame(i as u8, ms).unwrap();
            assert_eq!(sample(0), sample(a.duration_ms()));
            assert!(
                (100..a.duration_ms())
                    .step_by(50)
                    .any(|ms| images.get(sample(ms)).unwrap().data
                        != images.get(sample(0)).unwrap().data)
            );
        }
        face.reduced_motion = true;
        for (slot, animation) in bundled().iter().enumerate() {
            assert_eq!(
                face.loop_frame(slot as u8, 0),
                face.loop_frame(slot as u8, animation.duration_ms() / 2)
            );
        }
    }
}
