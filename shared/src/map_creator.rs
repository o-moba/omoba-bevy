//! Game-owned targets for creator submissions. A requirement identifies a
//! visual instance; it carries no authority to alter map or structure state.
use crate::map::{Lane, ResolvedMap, Team};
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub requirement_id: String,
    pub instance_key: String,
    pub kind: Kind,
    pub team: Team,
    pub position: [f32; 2],
    pub lane: Option<Lane>,
    pub tier: u8,
    pub reference_file: &'static str,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Decoration,
    Tower,
    Nexus,
}

pub fn targets() -> &'static [Target] {
    static TARGETS: OnceLock<Vec<Target>> = OnceLock::new();
    TARGETS.get_or_init(|| {
        let mut targets = vec![Target {
            requirement_id: "verdant.map.lantern-green".into(),
            instance_key: "environment.glb:lantern / 0001".into(),
            kind: Kind::Decoration,
            team: Team::Green,
            // Authored Verdant environment scene coordinates in world units.
            position: [
                -98.549_515 * crate::map::WORLD_SCALE,
                -60.549_515 * crate::map::WORLD_SCALE,
            ],
            lane: None,
            tier: 0,
            reference_file: "client/assets/map-props/calyx-lantern.glb",
        }];
        targets.extend(
            ResolvedMap::default()
                .structures
                .into_iter()
                .map(|item| Target {
                    requirement_id: format!("verdant.map.{}", item.key.replace('_', "-")),
                    instance_key: item.key,
                    kind: if item.lane.is_some() {
                        Kind::Tower
                    } else {
                        Kind::Nexus
                    },
                    team: item.team,
                    position: item.position,
                    lane: item.lane,
                    tier: item.tier,
                    reference_file: match (item.lane, item.team) {
                        (Some(_), Team::Green) => "client/assets/verdant/watchtower_green.glb",
                        (Some(_), Team::Blue) => "client/assets/verdant/watchtower_blue.glb",
                        (None, Team::Green) => "client/assets/verdant/sanctuary_green.glb",
                        (None, Team::Blue) => "client/assets/verdant/sanctuary_blue.glb",
                    },
                }),
        );
        targets
    })
}

pub fn target(requirement_id: &str) -> Option<&'static Target> {
    targets()
        .iter()
        .find(|item| item.requirement_id == requirement_id)
}
