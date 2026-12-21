//! Game-owned visual instance and asset group targets for creator submissions.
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

pub const CALYX_INSTANCE: &str = "environment.glb:lantern / 0001";
pub const BASE_PROFILE: &str = "verdant_default";

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupKind {
    Tree,
    Vegetation,
    Rock,
    Decoration,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub requirement_id: &'static str,
    pub archetype: &'static str,
    pub source: &'static str,
    pub kind: GroupKind,
    pub name: &'static str,
    pub name_ru: &'static str,
    pub reference_file: &'static str,
}

impl Group {
    /// Bounds the cost of rendering the same GLB at every authored placement.
    pub fn max_triangles(self) -> usize {
        match self.kind {
            GroupKind::Tree => 4500,
            GroupKind::Vegetation => 1600,
            GroupKind::Rock | GroupKind::Decoration => 3500,
        }
    }

    pub fn matches(self, instance_key: &str, archetype: &str) -> bool {
        instance_key != CALYX_INSTANCE
            && self.archetype == archetype
            && instance_key
                .split_once(':')
                .is_some_and(|(source, _)| source == self.source)
    }
}

macro_rules! group {
    ($id:literal, $archetype:literal, $source:literal, $kind:ident, $en:literal, $ru:literal) => {
        Group {
            requirement_id: concat!("verdant.map.group.", $id),
            archetype: $archetype,
            source: concat!($source, ".glb"),
            kind: GroupKind::$kind,
            name: $en,
            name_ru: $ru,
            reference_file: concat!("art/verdant-confluence/library/", $archetype, ".glb"),
        }
    };
}

pub const GROUPS: &[Group] = &[
    group!(
        "tree-cypress-spire",
        "tree_cypress_spire",
        "foliage",
        Tree,
        "Spire cypress",
        "Кипарис"
    ),
    group!(
        "tree-jade-canopy",
        "tree_jade_canopy",
        "foliage",
        Tree,
        "Jade canopy tree",
        "Нефритовое дерево"
    ),
    group!(
        "tree-river-pine",
        "tree_river_pine",
        "foliage",
        Tree,
        "River pine",
        "Речная сосна"
    ),
    group!(
        "tree-sage-elder",
        "tree_sage_elder",
        "foliage",
        Tree,
        "Sage elder tree",
        "Старое шалфейное дерево"
    ),
    group!(
        "tree-windswept-oak",
        "tree_windswept_oak",
        "foliage",
        Tree,
        "Windswept oak",
        "Ветреный дуб"
    ),
    group!(
        "fern-cluster",
        "fern_cluster",
        "foliage",
        Vegetation,
        "Fern cluster",
        "Папоротники"
    ),
    group!(
        "flowering-shrub",
        "flowering_shrub",
        "foliage",
        Vegetation,
        "Flowering shrub",
        "Цветущий куст"
    ),
    group!(
        "grass-fan",
        "grass_fan",
        "foliage",
        Vegetation,
        "Grass tuft",
        "Пучок травы"
    ),
    group!(
        "river-reeds",
        "river_reeds",
        "foliage",
        Vegetation,
        "River reeds",
        "Речной камыш"
    ),
    group!(
        "boulder-moss-flat",
        "boulder_moss_flat",
        "foliage",
        Rock,
        "Flat mossy boulder",
        "Плоский валун"
    ),
    group!(
        "boulder-moss-tall",
        "boulder_moss_tall",
        "foliage",
        Rock,
        "Tall mossy boulder",
        "Высокий валун"
    ),
    group!(
        "rock-stratified-outcrop",
        "rock_stratified_outcrop",
        "environment",
        Rock,
        "Layered outcrop",
        "Слоистая скала"
    ),
    group!(
        "fallen-log",
        "fallen_log",
        "foliage",
        Decoration,
        "Fallen log",
        "Упавшее бревно"
    ),
    group!(
        "rooted-stump",
        "rooted_stump",
        "foliage",
        Decoration,
        "Rooted stump",
        "Пень с корнями"
    ),
    group!(
        "banner-green",
        "banner_green",
        "environment",
        Decoration,
        "Green banner",
        "Зелёное знамя"
    ),
    group!(
        "banner-blue",
        "banner_blue",
        "environment",
        Decoration,
        "Blue banner",
        "Синее знамя"
    ),
    group!(
        "lantern",
        "lantern",
        "environment",
        Decoration,
        "Lanterns",
        "Фонари"
    ),
    group!(
        "ruin-wall",
        "ruin_wall",
        "environment",
        Decoration,
        "Ruined wall",
        "Разрушенная стена"
    ),
    group!(
        "ruined-arch",
        "ruined_arch",
        "environment",
        Decoration,
        "Ruined arch",
        "Разрушенная арка"
    ),
];

pub fn group(requirement_id: &str) -> Option<Group> {
    GROUPS
        .iter()
        .copied()
        .find(|group| group.requirement_id == requirement_id)
}

pub fn targets() -> &'static [Target] {
    static TARGETS: OnceLock<Vec<Target>> = OnceLock::new();
    TARGETS.get_or_init(|| {
        let mut targets = vec![Target {
            requirement_id: "verdant.map.lantern-green".into(),
            instance_key: CALYX_INSTANCE.into(),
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
