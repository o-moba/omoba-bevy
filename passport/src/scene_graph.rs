use std::collections::HashSet;

/// The profile caps the graph at 64 nodes before this check. Validate the
/// entire forest, including unused nodes, before Bevy traverses any scene.
pub(crate) fn validate_scene_graph(document: &serde_json::Value) -> Result<(), String> {
    let nodes = document["nodes"].as_array().unwrap();
    let meshes = document["meshes"].as_array().unwrap();
    let index = |value: &serde_json::Value, bound: usize| -> Result<usize, String> {
        value
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n < bound)
            .ok_or_else(|| "Handheld node or mesh reference must be an in-bounds integer".into())
    };
    let roots = document["scenes"][0]["nodes"]
        .as_array()
        .filter(|roots| !roots.is_empty())
        .ok_or("Handheld Scene0 needs nonempty root nodes")?;
    let roots: Vec<usize> = roots
        .iter()
        .map(|v| index(v, nodes.len()))
        .collect::<Result<_, _>>()?;
    if roots.iter().copied().collect::<HashSet<_>>().len() != roots.len() {
        return Err("Handheld scene roots must be unique".into());
    }
    let mut children = vec![Vec::new(); nodes.len()];
    let mut parents = vec![None; nodes.len()];
    for (parent, node) in nodes.iter().enumerate() {
        if let Some(mesh) = node.get("mesh") {
            index(mesh, meshes.len())?;
        }
        if let Some(values) = node.get("children") {
            let values = values
                .as_array()
                .ok_or("Handheld node children must be an array")?;
            for value in values {
                let child = index(value, nodes.len())?;
                if parents[child].replace(parent).is_some() {
                    return Err(
                        "Handheld nodes must have one parent and unique child references".into(),
                    );
                }
                children[parent].push(child);
            }
        }
    }
    if roots.iter().any(|&root| parents[root].is_some()) {
        return Err("Handheld scene roots cannot also be children".into());
    }
    fn visit(node: usize, children: &[Vec<usize>], state: &mut [u8]) -> Result<(), String> {
        match state[node] {
            1 => return Err("Handheld node graph contains a cycle".into()),
            2 => return Ok(()),
            _ => {}
        }
        state[node] = 1;
        for &child in &children[node] {
            visit(child, children, state)?;
        }
        state[node] = 2;
        Ok(())
    }
    let mut state = vec![0; nodes.len()];
    for node in 0..nodes.len() {
        visit(node, &children, &mut state)?;
    }
    let mut pending = roots;
    while let Some(node) = pending.pop() {
        if nodes[node].get("mesh").is_some() {
            return Ok(());
        }
        pending.extend(&children[node]);
    }
    Err("Handheld Scene0 must contain a reachable mesh".into())
}
