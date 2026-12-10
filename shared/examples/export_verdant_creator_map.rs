use shared::{map, map_creator, sponsorship};

fn main() -> Result<(), serde_json::Error> {
    let geometry = map::geometry();
    let [x, _, z] = sponsorship::slot_position();
    let result = serde_json::json!({
        "geometryId": map::GEOMETRY_ID,
        "bounds": {"min": geometry.bounds.min, "max": geometry.bounds.max},
        "lanes": [map::lane_points(map::Lane::Top), map::lane_points(map::Lane::Mid), map::lane_points(map::Lane::Bot)],
        "sculptureSlot": [x, z],
        "targets": map_creator::targets(),
    });
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
