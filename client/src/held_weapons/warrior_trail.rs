//! A short cosmetic sweep sampled from the animated weapon. Damage and impact
//! feedback still come only from the server's combat receipt, even on a miss.
use super::{HeldWeapon, WeaponActions};
use crate::game_vfx::{Curve, Orient, ParticleSpec, SkillBurst, Tint};
use crate::player::Player;
use crate::skill_presentation::vocab::ParticleShape as Shape;
use bevy::prelude::*;
use shared::BASIC_ATTACK_ACTION_SLOT;

#[derive(Component)]
pub(super) struct Trail {
    sample_point: Vec3,
    shape: Shape,
    previous: Option<Sample>,
}

#[derive(Clone, Copy)]
struct Sample {
    sequence: u64,
    age: f32,
    point: Vec3,
}

impl Trail {
    pub(super) fn for_prop(prop: &str) -> Option<Self> {
        // Measured along +Y from each packaged model's grip. The approved SDK
        // hammer is an exact revision of the same model.
        let (height, shape) = match prop {
            "forge-sword" => (0.92, Shape::Streak),
            "forge-hammer" | shared::handheld::REVIEWED_FORGE_HAMMER => (0.75, Shape::Glow),
            _ => return None,
        };
        Some(Self {
            sample_point: Vec3::Y * height,
            shape,
            previous: None,
        })
    }

    fn sample(
        &mut self,
        pose: &GlobalTransform,
        action: (u64, u8, f32),
        contact: f32,
        sort_key: u32,
    ) -> Option<SkillBurst> {
        let (sequence, slot, age) = action;
        let (rgb, size, lifetime) = match slot {
            BASIC_ATTACK_ACTION_SLOT => ((0.78, 0.87, 1.0), 0.28, 0.085),
            2 => ((1.0, 0.74, 0.34), 0.36, 0.105),
            3 => ((1.0, 0.43, 0.26), 0.44, 0.13),
            // Guard Bash and Battle Rally do not swing the blade.
            _ => return None,
        };
        if age > contact + 0.075 {
            self.previous = None;
            return None;
        }
        let point = pose.transform_point(self.sample_point);
        let previous = self.previous.replace(Sample {
            sequence,
            age,
            point,
        })?;
        if previous.sequence != sequence
            || age <= previous.age
            || age - previous.age > 0.1
            || age < contact - 0.055
        {
            return None;
        }
        let travel = point - previous.point;
        let length = travel.length();
        // Avoid long decorative streaks across teleports, motion discontinuities
        // or visibility changes. A still weapon leaves no trail behind.
        if !(0.035..=1.25).contains(&length) {
            return None;
        }
        let parts = (length / 0.25).ceil().min(3.0) as usize;
        let velocity = travel / length * 0.25;
        Some(SkillBurst(
            (1..=parts)
                .map(|part| ParticleSpec {
                    event_id: sequence,
                    origin: previous.point + travel * (part as f32 / parts as f32),
                    velocity,
                    lifetime,
                    size,
                    color: Tint {
                        color: Color::srgb(rgb.0, rgb.1, rgb.2),
                        gain: 1.65,
                    },
                    shape: self.shape,
                    orient: Orient::Velocity,
                    curve: Curve::Shrink,
                    sort_key,
                    ..ParticleSpec::BASE
                })
                .collect(),
        ))
    }
}

pub(super) fn emit(
    mut weapons: Query<
        (
            &HeldWeapon,
            &GlobalTransform,
            &InheritedVisibility,
            &mut Trail,
        ),
        With<Children>,
    >,
    actions: Res<WeaponActions>,
    local: Query<(Entity, &Transform), With<Player>>,
    mut out: MessageWriter<SkillBurst>,
) {
    let (viewer, at) = local.single().map_or((None, Vec3::ZERO), |(id, pose)| {
        (Some(id), pose.translation)
    });
    for (weapon, pose, visible, mut trail) in &mut weapons {
        let Some((action, contact)) = actions
            .0
            .get(&weapon.owner)
            .and_then(|action| action.warrior_contact.map(|contact| (action, contact)))
            .filter(|_| visible.get())
        else {
            trail.previous = None;
            continue;
        };
        let sort_key = if viewer == Some(weapon.owner) {
            0
        } else {
            1 + pose.translation().distance(at).min(10_000.0) as u32
        };
        if let Some(burst) = trail.sample(
            pose,
            (action.sequence, action.slot, action.age),
            contact,
            sort_key,
        ) {
            out.write(burst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_samples_the_weapon_near_contact_and_rejects_discontinuities() {
        let mut trail = Trail::for_prop("forge-sword").unwrap();
        let before = GlobalTransform::IDENTITY;
        let across = GlobalTransform::from_translation(Vec3::X * 0.65);
        let teleport = GlobalTransform::from_translation(Vec3::X * 24.0);
        let basic = |sequence, age| (sequence, BASIC_ATTACK_ACTION_SLOT, age);
        assert!(trail.sample(&before, basic(1, 0.1), 0.14, 0).is_none());
        let burst = trail.sample(&across, basic(1, 0.14), 0.14, 0).unwrap();
        assert_eq!(burst.0.len(), 3);
        assert_eq!(
            burst.0.last().unwrap().origin,
            across.transform_point(trail.sample_point)
        );
        assert!(trail.sample(&teleport, basic(1, 0.15), 0.14, 0).is_none());
        assert!(trail.sample(&before, basic(2, 0.09), 0.14, 0).is_none());
        assert!(trail.sample(&across, basic(2, 0.24), 0.14, 0).is_none());
        assert!(trail.sample(&before, (3, 0, 0.13), 0.13, 0).is_none());
        assert_eq!(Trail::for_prop("forge-hammer").unwrap().shape, Shape::Glow);
        assert!(Trail::for_prop("verdant-bow").is_none());
    }
}
