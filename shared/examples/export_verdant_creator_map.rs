use serde_json::{Value, json};
use shared::{map, map_creator, navigation, sponsorship};
use std::{collections::BTreeMap, fs, path::Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../client/assets/verdant");
    let solids: std::collections::BTreeSet<_> = navigation::world_navigation()
        .obstacles()
        .iter()
        .map(|obstacle| obstacle.id.as_str())
        .collect();
    let mut placements = BTreeMap::<_, Vec<Value>>::new();
    for source in ["environment.glb", "foliage.glb"] {
        let glb = fs::read(assets.join(source))?;
        assert_eq!(&glb[..4], b"glTF");
        let json_len = u32::from_le_bytes(glb[12..16].try_into()?) as usize;
        let document: Value = serde_json::from_slice(&glb[20..20 + json_len])?;
        let scene = document["scene"].as_u64().unwrap_or(0) as usize;
        for node in document["scenes"][scene]["nodes"].as_array().unwrap() {
            let node = &document["nodes"][node.as_u64().unwrap() as usize];
            let Some(archetype) = node["extras"]["asset_id"].as_str() else {
                continue;
            };
            let key = format!("{source}:{}", node["name"].as_str().unwrap());
            let Some(group) = map_creator::GROUPS
                .iter()
                .find(|group| group.matches(&key, archetype))
            else {
                continue;
            };
            let world = |coord: usize| {
                let value =
                    node["translation"][coord].as_f64().unwrap_or(0.) * f64::from(map::WORLD_SCALE);
                (value * 1000.).round() / 1000.
            };
            placements.entry(group.requirement_id).or_default().push(json!({
                "instanceKey": key, "position": [world(0), world(2)], "solid": solids.contains(key.as_str()),
            }));
        }
    }
    let groups: Vec<_> = map_creator::GROUPS
        .iter()
        .map(|group| {
            let mut document = json!(group);
            document["placements"] =
                json!(placements.remove(group.requirement_id).unwrap_or_else(|| {
                    panic!("No authored placements found for {}", group.requirement_id)
                }));
            document["maxTriangles"] = json!(group.max_triangles());
            document
        })
        .collect();
    let geometry = map::geometry();
    let [x, _, z] = sponsorship::slot_position();
    let result = serde_json::json!({
        "geometryId": map::GEOMETRY_ID,
        "bounds": {"min": geometry.bounds.min, "max": geometry.bounds.max},
        "lanes": [map::lane_points(map::Lane::Top), map::lane_points(map::Lane::Mid), map::lane_points(map::Lane::Bot)],
        "sculptureSlot": [x, z],
        "targets": map_creator::targets(),
        "groups": groups,
    });
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
