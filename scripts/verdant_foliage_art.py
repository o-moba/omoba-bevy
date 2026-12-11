# SPDX-License-Identifier: MPL-2.0
"""Dress existing Verdant planting with the Blender-authored Causeway kit."""

import math
from pathlib import Path
import struct


CAUSEWAY_FOLIAGE = Path(__file__).resolve().parents[1] / "prototypes/low-poly/flowering-foliage.glb"
CANOPY_SHAPES = {"tree_jade_canopy": "broad", "tree_windswept_oak": "windswept"}
HEARTWOOD = "VC / warm heartwood"
FLOWERING_TREES = {
    "tree_jade_canopy / 0091", "tree_jade_canopy / 0102", "tree_jade_canopy / 0122",
    "tree_jade_canopy / 0142", "tree_jade_canopy / 0162", "tree_jade_canopy / 0182",
    "tree_jade_canopy / 0270", "tree_windswept_oak / 0086", "tree_windswept_oak / 0155",
    "tree_windswept_oak / 0254", "tree_windswept_oak / 0265", "tree_windswept_oak / 0274",
}


def append_view(document, binary, payload, fields=None):
    binary.extend(b"\0" * (-len(binary) % 4))
    views = document["bufferViews"]
    views.append({**(fields or {}), "buffer": 0, "byteOffset": len(binary), "byteLength": len(payload)})
    binary.extend(payload)
    return len(views) - 1


def import_kit(document, binary, read_glb):
    source, payload = read_glb(CAUSEWAY_FOLIAGE)
    names = {f"{color}-{shape}" for color in ("rose", "green") for shape in CANOPY_SHAPES.values()}
    names.update(("wildflowers", "fern", "meadow-tuft"))
    kit, views, accessors, materials = {}, {}, {}, {}

    def accessor_index(index):
        if index not in accessors:
            accessor = source["accessors"][index]
            view_index = accessor["bufferView"]
            if view_index not in views:
                view = source["bufferViews"][view_index]
                offset = view.get("byteOffset", 0)
                views[view_index] = append_view(document, binary, payload[offset:offset + view["byteLength"]], view)
            accessors[index] = len(document["accessors"])
            document["accessors"].append({**accessor, "bufferView": views[view_index]})
        return accessors[index]

    for mesh in source["meshes"]:
        if mesh["name"] not in names:
            continue
        primitive, = mesh["primitives"]
        material = primitive["material"]
        if material not in materials:
            materials[material] = len(document["materials"])
            document["materials"].append({**source["materials"][material], "name": "VC / planted leaves and flowers"})
        kit[mesh["name"]] = {
            **primitive,
            "attributes": {name: accessor_index(i) for name, i in primitive["attributes"].items()},
            "indices": accessor_index(primitive["indices"]),
            "material": materials[material],
        }
    if kit.keys() != names:
        raise ValueError(f"Incomplete Verdant planting kit: {sorted(names - kit.keys())}")
    return kit


def size_plant(document, binary, primitive, scale, lift=0.):
    """Share the indices, normals and colors while fitting an existing planting."""
    source = document["accessors"][primitive["attributes"]["POSITION"]]
    source_view = document["bufferViews"][source["bufferView"]]
    offset = source_view.get("byteOffset", 0) + source.get("byteOffset", 0)
    stride = source_view.get("byteStride", 12)
    vertices = bytearray()
    for index in range(source["count"]):
        x, y, z = struct.unpack_from("<3f", binary, offset + index * stride)
        vertices.extend(struct.pack("<3f", x * scale, y * scale + lift, z * scale))
    view = append_view(document, binary, vertices, {"target": 34962})
    accessor = len(document["accessors"])
    document["accessors"].append({**source, "bufferView": view, "byteOffset": 0,
                                  "min": [p * scale + (lift if i == 1 else 0.) for i, p in enumerate(source["min"])],
                                  "max": [p * scale + (lift if i == 1 else 0.) for i, p in enumerate(source["max"])]})
    return {**primitive, "attributes": {**primitive["attributes"], "POSITION": accessor}}


def apply_foliage_art(document, binary, read_glb):
    """Stage visual variants without moving an authored prop or altering its solid geometry."""
    kit = import_kit(document, binary, read_glb)
    kit["shrub blooms"] = size_plant(document, binary, kit["wildflowers"], 1.15, .93)
    kit["grass blooms"] = size_plant(document, binary, kit["wildflowers"], .65)
    kit["fern"] = size_plant(document, binary, kit["fern"], 1.1)
    kit["meadow-tuft"] = size_plant(document, binary, kit["meadow-tuft"], .82)

    variants = {}
    found_trees = set()
    for index in document["scenes"][0]["nodes"]:
        root = document["nodes"][index]
        extras = root.get("extras", {})
        asset = extras.get("asset_id")
        if asset not in (*CANOPY_SHAPES, "flowering_shrub", "fern_cluster", "grass_fan"):
            continue
        x, _, z = root["translation"]
        lane = abs(x - z) / math.sqrt(2)
        river = abs(x + z) / math.sqrt(2)
        ordinal = int(root["name"].rsplit(" / ", 1)[1])
        landing = 11 <= river <= 36 and 8 <= lane <= 34

        if root["name"] in FLOWERING_TREES:
            found_trees.add(root["name"])
            variant, keep = f"rose-{CANOPY_SHAPES[asset]}", {HEARTWOOD}
        elif asset in CANOPY_SHAPES and (landing or (lane <= 29 and ordinal % 3 == 0)):
            variant, keep = f"green-{CANOPY_SHAPES[asset]}", {HEARTWOOD}
        elif asset == "flowering_shrub":
            variant = "shrub blooms"
            keep = {HEARTWOOD, "VC / deep teal canopy", "VC / jade canopy", "VC / sage canopy"}
        elif asset == "fern_cluster" and (extras.get("role") == "riverbank_detail" or (landing and ordinal % 2 == 0)):
            variant, keep = "fern", set()
        elif asset == "grass_fan" and (landing or (lane < 26 and ordinal % 11 == 0)):
            variant = "meadow-tuft" if ordinal % 3 == 0 else "grass blooms"
            keep = {"VC / sage canopy", "VC / moss meadow"}
        else:
            continue

        child, = root["children"]
        node = document["nodes"][child]
        old_mesh = node["mesh"]
        key = (old_mesh, variant)
        if key not in variants:
            mesh = document["meshes"][old_mesh]
            retained = [part for part in mesh["primitives"]
                        if document["materials"][part["material"]]["name"] in keep]
            if len(retained) != len(keep):
                raise ValueError(f"Missing Verdant planting primitives for {asset}")
            variants[key] = len(document["meshes"])
            document["meshes"].append({**mesh, "name": f"{mesh['name']} / {variant}",
                                       "primitives": [*retained, kit[variant]]})
        node["mesh"] = variants[key]

    if found_trees != FLOWERING_TREES:
        raise ValueError(f"Missing Verdant flowering sites: {sorted(FLOWERING_TREES - found_trees)}")
    document["buffers"][0]["byteLength"] = len(binary)
