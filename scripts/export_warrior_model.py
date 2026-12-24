"""Export the rest mesh of the editable Warrior without replacing its VRM rig.

Run with Blender 5.0 from the repository root. Pass --check instead of an
output path to compare the export to the current game asset.

    blender -b assets-src/avatars/set01-warrior.blend --python-exit-code 1 \
        -P scripts/export_warrior_model.py -- /tmp/warrior.glb

The existing GLB supplies the licensed metadata, bind matrices, textures
and material slots. Animation stays in the shared game library.
"""

import json
import math
import struct
import sys
from pathlib import Path

import bpy
from mathutils import Matrix

sys.path.insert(0, str(Path(__file__).resolve().parent))
from validate_avatar_assets import load_glb_json

MODEL = Path(__file__).resolve().parents[1] / "client/assets/avatars/set01-warrior.glb"


def gltf_axes(v):
    return v.x, v.z, -v.y


def bindings(obj, document):
    skin, = document["skins"]
    order = {document["nodes"][node]["name"]: i for i, node in enumerate(skin["joints"])}
    groups = {g.index: order[g.name] for g in obj.vertex_groups if g.name in order}
    arm = obj.find_armature()
    if not arm or set(arm.data.bones.keys()) != set(order):
        raise ValueError("Expected the full Warrior armature, including the cape")
    if obj.matrix_world != Matrix.Identity(4) or arm.matrix_world != Matrix.Identity(4):
        raise ValueError("Expected the mesh and armature in model space")
    # Set 01 has identity bind rotations. Check the rest hierarchy before
    # retaining the GLB inverse bind matrices and animation target indices.
    nodes = document["nodes"]
    parents = {child: i for i, node in enumerate(nodes) for child in node.get("children", [])}
    for node in skin["joints"]:
        bone = arm.data.bones[nodes[node]["name"]]
        parent = parents.get(node)
        expected = nodes[parent]["name"] if parent is not None else None
        if (bone.parent.name if bone.parent else None) != expected:
            raise ValueError(f"Changed parent for {bone.name}")
        offset = bone.head_local.copy()
        if bone.parent:
            offset -= bone.parent.head_local
        if math.dist(gltf_axes(offset), nodes[node]["translation"]) > 1e-5:
            raise ValueError(f"Changed bind position for {bone.name}")
    result = []
    for vertex in obj.data.vertices:
        pairs = [(groups[g.group], g.weight) for g in vertex.groups
                 if g.group in groups and g.weight > 0]
        if not 1 <= len(pairs) <= 4 or not math.isclose(sum(w for _, w in pairs), 1, abs_tol=1e-5):
            raise ValueError(f"Invalid influences at vertex {vertex.index}")
        joints, weights = zip(*(sorted(pairs) + [(0, 0.0)] * (4 - len(pairs))))
        result.append((joints, weights))
    return result


def export_geometry(document, chunks, obj):
    mesh, = document["meshes"]
    pieces = mesh["extras"]["parts"]
    data = obj.data
    skin = bindings(obj, document)
    uv = data.uv_layers["UVMap"].data
    normals = data.corner_normals
    patterns = data.attributes["pattern"].data
    triangles = [[] for _ in pieces]
    for triangle in data.loop_triangles:
        part = patterns[triangle.polygon_index].value
        if not 0 <= part < len(pieces) or triangle.material_index != pieces[part]["primitive"]:
            raise ValueError(f"Check material and pattern on face {triangle.polygon_index}")
        triangles[part].append(triangle)

    def stream(index, fmt, rows):
        accessor = document["accessors"][index]
        accessor["count"] = len(rows)
        if "min" in accessor:
            accessor["min"] = list(map(min, zip(*rows)))
            accessor["max"] = list(map(max, zip(*rows)))
        pack = struct.Struct("<" + fmt).pack
        chunks[accessor["bufferView"]] = b"".join(pack(*row) for row in rows)

    start = 0
    for number, primitive in enumerate(mesh["primitives"]):
        # Share a GPU vertex everywhere its UV and normal are continuous.
        vertices = {}
        indices = []
        for part, faces in zip(pieces, triangles):
            if part["primitive"] != number:
                continue
            if not faces:
                raise ValueError(f"Empty pattern: {part['name']}")
            part.update(firstIndex=start + len(indices), primitiveFirstIndex=len(indices),
                        indexCount=3 * len(faces))
            for face in faces:
                for loop in face.loops:
                    vertex = data.loops[loop].vertex_index
                    u, v = uv[loop].uv
                    record = (gltf_axes(data.vertices[vertex].co), gltf_axes(normals[loop].vector),
                              (u, 1 - v), *skin[vertex])
                    indices.append((vertices.setdefault(record, len(vertices)),))
        columns = zip(*vertices)
        for key, fmt in (("POSITION", "3f"), ("NORMAL", "3f"), ("TEXCOORD_0", "2f"),
                         ("JOINTS_0", "4B"), ("WEIGHTS_0", "4f")):
            stream(primitive["attributes"][key], fmt, next(columns))
        stream(primitive["indices"], "H", indices)
        start += len(indices)
        document["materials"][number]["doubleSided"] = not data.materials[number].use_backface_culling
        print(f"Primitive {number} has {len(vertices)} vertices and {len(indices) // 3} triangles")


def build():
    document, binary = load_glb_json(MODEL)
    obj, = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    views = document["bufferViews"]
    chunks = [binary[v["byteOffset"]:v["byteOffset"] + v["byteLength"]] for v in views]
    export_geometry(document, chunks, obj)
    payload = bytearray()
    for view, chunk in zip(views, chunks):
        view.update(byteOffset=len(payload), byteLength=len(chunk))
        payload.extend(chunk)
        payload.extend(bytes(-len(payload) % 4))
    document["buffers"][0]["byteLength"] = len(payload)
    header = json.dumps(document, ensure_ascii=False, separators=(",", ":")).encode()
    header += b" " * (-len(header) % 4)
    return (struct.pack("<4sIII4s", b"glTF", 2, 28 + len(header) + len(payload), len(header), b"JSON")
            + header + struct.pack("<I4s", len(payload), b"BIN\0") + payload)


if __name__ == "__main__":
    argument, = sys.argv[sys.argv.index("--") + 1:]
    result = build()
    if argument == "--check":
        if result != MODEL.read_bytes():
            raise ValueError("Warrior GLB does not match the editable model")
    else:
        Path(argument).write_bytes(result)
