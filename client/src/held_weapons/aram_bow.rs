//! The shipped bow uses one rigid mesh for its limbs and a separate material
//! for the string. Pose two dynamic string segments and the nocked arrow on
//! the bound avatar's hands, after its base animation has been sampled.
use super::{HeldWeapon, WeaponActions, WeaponPose};
use bevy::{
    gltf::GltfMaterialName, light::NotShadowCaster, prelude::*, transform::helper::TransformHelper,
};
use shared::HeroClass;

const TIP_TOP: Vec3 = Vec3::new(0.0, 0.57, 0.06);
const TIP_BOTTOM: Vec3 = Vec3::new(0.0, -0.57, 0.06);
const STRING_REST: Vec3 = Vec3::new(0.0, 0.06, 0.06);
const RECOVERY: f32 = 0.18;

#[derive(Component)]
pub(crate) struct AramBow {
    left: [Entity; 3],
    right: [Entity; 3],
    parts: Option<[Entity; 3]>,
    pub(crate) launch: Option<(u8, Vec3)>,
    #[cfg(feature = "qa")]
    pub(crate) drawn: f32,
}

impl AramBow {
    pub(super) fn bind(
        rig: &crate::humanoid::RuntimeHumanoidPlayer,
        library: &crate::humanoid::HumanoidRuntimeLibrary,
    ) -> Option<Self> {
        let joint = |name| rig.joint(library.semantic_node(rig.model, name)?);
        Some(Self {
            left: [
                joint("leftUpperArm")?,
                joint("leftLowerArm")?,
                joint("leftHand")?,
            ],
            right: [
                joint("rightUpperArm")?,
                joint("rightLowerArm")?,
                joint("rightHand")?,
            ],
            parts: None,
            launch: None,
            #[cfg(feature = "qa")]
            drawn: 0.0,
        })
    }
}

#[derive(Resource)]
pub(super) struct BowMaterials {
    rod: Handle<Mesh>,
    string: Handle<StandardMaterial>,
    arrow: Handle<StandardMaterial>,
}

pub(super) fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(BowMaterials {
        rod: meshes.add(Cuboid::from_size(Vec3::ONE)),
        string: materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.94, 0.74),
            unlit: true,
            ..default()
        }),
        arrow: materials.add(StandardMaterial {
            base_color: Color::srgb(0.8, 1.0, 0.45),
            unlit: true,
            ..default()
        }),
    });
}

fn segment(start: Vec3, end: Vec3, width: f32) -> Transform {
    let line = end - start;
    Transform::from_translation((start + end) * 0.5)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, line.normalize_or(Vec3::Y)))
        .with_scale(Vec3::new(width, line.length(), width))
}

pub(super) fn add_strings(
    mut commands: Commands,
    assets: Res<BowMaterials>,
    children: Query<&Children>,
    mut bows: Query<(Entity, &mut AramBow)>,
    mut meshes: Query<(&GltfMaterialName, &mut Visibility)>,
) {
    for (entity, mut bow) in &mut bows {
        if bow.parts.is_some() {
            continue;
        }
        let Some(string) = children.iter_descendants(entity).find(|child| {
            meshes
                .get(*child)
                .is_ok_and(|(material, _)| material.0 == "Pale string")
        }) else {
            continue;
        };
        if let Ok((_, mut original)) = meshes.get_mut(string) {
            *original = Visibility::Hidden;
        }
        let mut spawn = |material: Handle<StandardMaterial>, transform, visibility| {
            commands
                .spawn((
                    Mesh3d(assets.rod.clone()),
                    MeshMaterial3d(material),
                    transform,
                    visibility,
                    NotShadowCaster,
                    ChildOf(entity),
                    Name::new("ARAM bow draw"),
                ))
                .id()
        };
        bow.parts = Some([
            spawn(
                assets.string.clone(),
                segment(TIP_TOP, STRING_REST, 0.025),
                Visibility::Inherited,
            ),
            spawn(
                assets.string.clone(),
                segment(STRING_REST, TIP_BOTTOM, 0.025),
                Visibility::Inherited,
            ),
            spawn(
                assets.arrow.clone(),
                Transform::default(),
                Visibility::Hidden,
            ),
        ]);
    }
}

/// Rotate bones toward a target with a two-segment solve. Preserve all of the
/// avatar's authored segment lengths, so changing skins does not stretch arms.
fn reach(
    bones: [Entity; 3],
    target: Vec3,
    pole: Vec3,
    weight: f32,
    transforms: &mut ParamSet<(TransformHelper, Query<&mut Transform>)>,
    parents: &Query<&ChildOf>,
) -> Option<()> {
    let [upper, lower, hand] = bones;
    let point = |helper: &TransformHelper, bone| {
        helper
            .compute_global_transform(bone)
            .ok()
            .map(|pose| pose.translation())
    };
    let shoulder = point(&transforms.p0(), upper)?;
    let elbow = point(&transforms.p0(), lower)?;
    let wrist = point(&transforms.p0(), hand)?;
    let a = shoulder.distance(elbow);
    let b = elbow.distance(wrist);
    if a.min(b) < 0.001 {
        return None;
    }
    let direction = (target - shoulder).normalize_or(Vec3::NEG_Z);
    let length = shoulder
        .distance(target)
        .clamp((a - b).abs() + 0.001, a + b - 0.001);
    let along = (a * a - b * b + length * length) / (2.0 * length);
    let side = (pole - direction * pole.dot(direction)).normalize_or_zero();
    let bent = shoulder + along * direction + (a * a - along * along).max(0.0).sqrt() * side;
    for (joint, child, want) in [
        (upper, lower, bent),
        (lower, hand, shoulder + direction * length),
    ] {
        let helper = transforms.p0();
        let origin = point(&helper, joint)?;
        let from = (point(&helper, child)? - origin).try_normalize()?;
        let to = (want - origin).try_normalize()?;
        let parent = parents.get(joint).ok()?.parent();
        let parent = helper.compute_global_transform(parent).ok()?.rotation();
        let rotate = Quat::IDENTITY.slerp(Quat::from_rotation_arc(from, to), weight);
        let mut poses = transforms.p1();
        let mut pose = poses.get_mut(joint).ok()?;
        pose.rotation = parent.inverse() * rotate * parent * pose.rotation;
    }
    Some(())
}

pub(super) fn pose(
    actions: Res<WeaponActions>,
    mut attachments: Query<(Entity, &HeldWeapon, &WeaponPose, &mut AramBow)>,
    actors: Query<&crate::net::PlayerActionFacing>,
    mut transforms: ParamSet<(TransformHelper, Query<&mut Transform>)>,
    parents: Query<&ChildOf>,
    mut visibility: Query<&mut Visibility>,
) {
    for (entity, weapon, rest, mut bow) in &mut attachments {
        bow.launch = None;
        #[cfg(feature = "qa")]
        {
            bow.drawn = 0.0;
        }
        let mut local_pose = rest.0;
        let mut nock = STRING_REST;
        let mut nocked = false;
        if let Some(action) = actions.0.get(&weapon.owner)
            && let Some(release) = shared::aram::attack_release_secs(HeroClass::Ranger, action.slot)
            && let Some(yaw) = actors.get(weapon.owner).ok().and_then(|facing| facing.yaw)
            && action.age < release + RECOVERY
        {
            let age = action.age;
            let weight = (age / 0.08).min(1.0) * (1.0 - (age - release).max(0.0) / RECOVERY);
            let draw =
                (age / release).clamp(0.0, 1.0) * (1.0 - (age - release).max(0.0) / 0.045).max(0.0);
            let rotation = Quat::from_rotation_y(yaw);
            let forward = rotation * Vec3::NEG_Z;
            let side = rotation * Vec3::X;
            let helper = transforms.p0();
            if let (Ok(left), Ok(right), Ok(elbow), Ok(wrist)) = (
                helper.compute_global_transform(bow.left[0]),
                helper.compute_global_transform(bow.right[0]),
                helper.compute_global_transform(bow.left[1]),
                helper.compute_global_transform(bow.left[2]),
            ) {
                let shoulder = left.translation();
                let arm = shoulder.distance(elbow.translation())
                    + elbow.translation().distance(wrist.translation());
                let grip =
                    shoulder + forward * (arm * 0.84) + Vec3::Y * (arm * 0.09) - side * (arm * 0.1);
                let pull = grip - forward * (arm * (0.12 + 0.92 * draw)) + Vec3::Y * (arm * 0.12);
                reach(
                    bow.left,
                    grip,
                    -Vec3::Y - side,
                    weight,
                    &mut transforms,
                    &parents,
                );
                let pole = (right.translation() - shoulder).normalize_or(side);
                reach(
                    bow.right,
                    pull,
                    pole - Vec3::Y * 0.25,
                    weight,
                    &mut transforms,
                    &parents,
                );
                if let Ok(hand) = transforms.p0().compute_global_transform(weapon.hand) {
                    local_pose.rotation = rest
                        .0
                        .rotation
                        .slerp(hand.rotation().inverse() * rotation, weight);
                    nock.z += draw * 0.64;
                    #[cfg(feature = "qa")]
                    if bow.parts.is_some() && age < release {
                        bow.drawn = draw;
                    }
                    nocked = age < release;
                    bow.launch = Some((
                        action.slot,
                        hand.mul_transform(local_pose)
                            .transform_point(STRING_REST - Vec3::Z * 0.58),
                    ));
                }
            }
        }
        let mut poses = transforms.p1();
        if let Ok(mut local) = poses.get_mut(entity) {
            *local = local_pose;
        }
        if let Some([top, bottom, arrow]) = bow.parts {
            for (id, start, end, width) in [
                (top, TIP_TOP, nock, 0.025),
                (bottom, nock, TIP_BOTTOM, 0.025),
                (arrow, nock, nock - Vec3::Z * 0.94, 0.052),
            ] {
                if let Ok(mut pose) = poses.get_mut(id) {
                    *pose = segment(start, end, width);
                }
            }
            if let Ok(mut visible) = visibility.get_mut(arrow) {
                *visible = if nocked {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}
