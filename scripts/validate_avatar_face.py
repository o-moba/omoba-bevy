"""Validate the portrait surface that the client finds by glTF material name."""
import math
import struct


def accessor(document, binary, index, kind, formats):
    entry = document["accessors"][index]
    if entry["type"] != kind or entry["componentType"] not in formats or "sparse" in entry:
        raise ValueError(f"unexpected format for {kind} accessor {index}")
    components = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[kind]
    row = struct.Struct("<" + formats[entry["componentType"]] * components)
    view = document["bufferViews"][entry["bufferView"]]
    offset = entry.get("byteOffset", 0)
    stride = view.get("byteStride", row.size)
    count = entry["count"]
    if (view["buffer"] != 0 or count < 1 or offset < 0 or stride < row.size
            or offset + (count - 1) * stride + row.size > view["byteLength"]):
        raise ValueError(f"invalid buffer range for accessor {index}")
    start = view.get("byteOffset", 0) + offset
    return [row.unpack_from(binary, start + i * stride) for i in range(count)]


def validate_portrait_surface(document, binary, forward=-1):
    """Game GLBs face -Z; portable VRM exports face +Z."""
    matches = [(index, mat) for index, mat in enumerate(document["materials"])
               if mat.get("name") == "OMOBA_Face"]
    if len(matches) != 1:
        raise ValueError("expected exactly one OMOBA_Face material")
    index, material = matches[0]
    pbr = material["pbrMetallicRoughness"]
    base = pbr["baseColorTexture"]
    texture = document["textures"][base["index"]]
    sampler = document["samplers"][texture["sampler"]]
    if ("KHR_materials_unlit" not in material.get("extensions", {})
            or material.get("alphaMode", "OPAQUE") != "OPAQUE"
            or pbr.get("baseColorFactor", [1] * 4) != [1] * 4
            or base.get("texCoord", 0) != 0
            or any(sampler.get(key) != 33071 for key in ("wrapS", "wrapT"))
            or "bufferView" not in document["images"][texture["source"]]):
        raise ValueError("portrait requires an opaque unlit material with an embedded, clamped UV0 texture")
    primitives = [(mesh_id, prim) for mesh_id, mesh in enumerate(document["meshes"])
                  for prim in mesh["primitives"] if prim.get("material") == index]
    if len(primitives) != 1:
        raise ValueError("expected a single portrait primitive")
    mesh, prim = primitives[0]
    if prim.get("mode", 4) != 4:
        raise ValueError("portrait surface must consist of triangles")
    attrs = prim["attributes"]
    floats = {5126: "f"}
    unsigned = {5121: "B", 5123: "H", 5125: "I"}
    pos = accessor(document, binary, attrs["POSITION"], "VEC3", floats)
    uv = accessor(document, binary, attrs["TEXCOORD_0"], "VEC2", floats)
    joints = accessor(document, binary, attrs["JOINTS_0"], "VEC4", unsigned)
    weights = accessor(document, binary, attrs["WEIGHTS_0"], "VEC4", floats)
    indices = [i for i, in accessor(document, binary, prim["indices"], "SCALAR", unsigned)]
    if (len(uv) != len(pos) or len(weights) != len(pos) or len(joints) != len(pos)
            or len(indices) % 3 or max(indices) >= len(pos)):
        raise ValueError("portrait vertex and triangle streams disagree")
    head = document["extensions"]["VRMC_vrm"]["humanoid"]["humanBones"]["head"]["node"]
    skins = {node.get("skin") for node in document["nodes"] if node.get("mesh") == mesh}
    if len(skins) != 1 or None in skins:
        raise ValueError("portrait requires a skinned mesh")
    head_joint = document["skins"][skins.pop()]["joints"].index(head)
    if any(abs(sum(w for j, w in zip(js, ws) if j == head_joint) - 1) > 0.001
           for js, ws in zip(joints, weights)):
        raise ValueError("portrait must follow the head bone")

    used_uv = [uv[i] for i in set(indices)]
    u, v = zip(*used_uv)
    if (not all(math.isfinite(x) and -0.001 <= x <= 1.001 for point in used_uv for x in point)
            or min(max(u) - min(u), max(v) - min(v)) < 0.5):
        raise ValueError("face opening shows too little of the portrait")
    for i in range(0, len(indices), 3):
        a, b, c = indices[i:i + 3]
        geometry = ((pos[b][0] - pos[a][0]) * (pos[c][1] - pos[a][1])
                    - (pos[c][0] - pos[a][0]) * (pos[b][1] - pos[a][1]))
        mapping = ((uv[b][0] - uv[a][0]) * (uv[c][1] - uv[a][1])
                   - (uv[c][0] - uv[a][0]) * (uv[b][1] - uv[a][1]))
        if abs(mapping) < 1e-10 or geometry * mapping * -forward <= 0:
            raise ValueError("portrait has a collapsed or mirrored UV triangle")
    # UV v increases down the image. Comparing the extremes detects an upside-down
    # photo, which preserves orientation if the author also reverses the U axis.
    if pos[min(indices, key=lambda i: uv[i][1])][1] <= pos[max(indices, key=lambda i: uv[i][1])][1]:
        raise ValueError("portrait texture is upside down")
    left, middle, right = [point_at_uv(pos, uv, indices, u, 0.5) for u in (0.25, 0.5, 0.75)]
    if abs(right[0] - left[0]) < 1e-6:
        raise ValueError("portrait is edge-on")
    fraction = (middle[0] - left[0]) / (right[0] - left[0])
    chord_z = left[2] + fraction * (right[2] - left[2])
    if forward * (middle[2] - chord_z) <= 0:
        raise ValueError("portrait surface must bow outward across the eye line")


def point_at_uv(positions, uv, indices, u, v):
    """Interpolate the model-space surface point under a portrait pixel."""
    for i in range(0, len(indices), 3):
        a, b, c = indices[i:i + 3]
        ax, ay = uv[a]
        bx, by = uv[b][0] - ax, uv[b][1] - ay
        cx, cy = uv[c][0] - ax, uv[c][1] - ay
        det = bx * cy - by * cx
        wb = ((u - ax) * cy - (v - ay) * cx) / det
        wc = (bx * (v - ay) - by * (u - ax)) / det
        wa = 1 - wb - wc
        if min(wa, wb, wc) >= -1e-6:
            return tuple(wa * x + wb * y + wc * z for x, y, z in
                         zip(positions[a], positions[b], positions[c]))
    raise ValueError("face opening cuts across the central portrait")
