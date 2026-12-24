//! Warrior's cloth joints share the body's clock, fades, pause and seek.
//! The skin supplies ordered node indices, never body targets or clip times.
use super::{SharedHumanoidMotion, humanoid_target_id};
use bevy::{animation::animated_field, curve::UnevenSampleAutoCurve, prelude::*};
use omoba_passport::humanoid::HumanoidRig;
use serde_json::Value;
use std::collections::BTreeMap;

const JOINTS: usize = 12;
type Tracks = BTreeMap<String, [Vec<[f32; 4]>; JOINTS]>;
const BAKE: &str = include_str!("../../assets/animations/warrior-cape-v1.json");

pub(super) fn attach(
    document: &Value,
    rig: &HumanoidRig,
    motion: &SharedHumanoidMotion,
    clips: &mut BTreeMap<String, AnimationClip>,
    targets: &mut Vec<usize>,
) -> Result<(), String> {
    let skin = &document["skins"][0];
    let Some(mapping) = skin["extras"].get("omobaCapeV1") else {
        return Ok(());
    };
    let nodes: [usize; JOINTS] =
        serde_json::from_value(mapping.clone()).map_err(|e| format!("Invalid cape joints: {e}"))?;
    let chest = *rig.bones.get("upperChest").ok_or("Cape needs upperChest")?;
    let joints = skin["joints"].as_array().ok_or("Cape needs a skin")?;
    for (index, &node) in nodes.iter().enumerate() {
        let parent = if index % 4 == 0 {
            chest
        } else {
            nodes[index - 1]
        };
        if nodes[..index].contains(&node)
            || rig.bones.values().any(|&bone| bone == node)
            || !joints.iter().any(|joint| joint == node)
            || rig.nodes.get(node).and_then(|joint| joint.parent) != Some(parent)
        {
            return Err(format!("Invalid cape chain at joint {index}"));
        }
    }

    let tracks: Tracks =
        serde_json::from_str(BAKE).map_err(|e| format!("Invalid cape bake: {e}"))?;
    for (name, clip) in clips {
        let source = &motion.clips[name];
        let rotations = tracks
            .get(name)
            .ok_or_else(|| format!("Missing cape clip {name}"))?;
        for (&node, track) in nodes.iter().zip(rotations) {
            if track.len() != source.times.len()
                || (source.looping && track.first() != track.last())
            {
                return Err(format!("Cape samples do not match {name}"));
            }
            let samples = source
                .times
                .iter()
                .copied()
                .zip(track.iter().map(|&q| Quat::from_array(q).normalize()));
            let curve = UnevenSampleAutoCurve::new(samples)
                .map_err(|e| format!("Invalid cape curve for {name}: {e:?}"))?;
            clip.add_curve_to_target(
                humanoid_target_id(node),
                AnimatableCurve::new(animated_field!(Transform::rotation), curve),
            );
        }
    }
    targets.extend(nodes);
    Ok(())
}
