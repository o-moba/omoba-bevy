# SPDX-License-Identifier: MPL-2.0
"""Place the Blender grove meshes on the native Shard Causeway board."""

import math
from pathlib import Path
from random import Random

from export_vrm import read_glb


ASSET = Path(__file__).with_name("flowering-foliage.glb")


def merge_meshes(arena, binary):
    props, payload = read_glb(ASSET)
    offset = len(binary)
    assert offset % 4 == 0
    combined = binary + payload
    arena["buffers"][0]["byteLength"] = len(combined)
    first_view = len(arena["bufferViews"])
    first_accessor = len(arena["accessors"])
    first_material = len(arena["materials"])
    arena["bufferViews"].extend({**view, "byteOffset": view.get("byteOffset", 0) + offset}
                               for view in props["bufferViews"])
    arena["accessors"].extend({**accessor, "bufferView": accessor["bufferView"] + first_view}
                              for accessor in props["accessors"])
    arena["materials"].extend(props["materials"])

    primitives = {}
    for mesh in props["meshes"]:
        part, = mesh["primitives"]
        primitives[mesh["name"]] = {
            "attributes": {key: index + first_accessor for key, index in part["attributes"].items()},
            "indices": part["indices"] + first_accessor,
            "material": part["material"] + first_material,
        }

    def add_mesh(name, *parts):
        index = len(arena["meshes"])
        arena["meshes"].append({"name": name, "primitives": [primitives[part] for part in parts]})
        return index

    trees = {(color, shape): add_mesh(f"{color} {shape} tree", f"wood-{shape}", f"{color}-{shape}")
             for color in ("green", "rose") for shape in ("broad", "windswept")}
    ground = {name: add_mesh(name, name) for name in ("wildflowers", "fern", "meadow-tuft")}
    return combined, trees, ground


def add_flowering_scenery(arena, binary, terrain, bank_x):
    """Replace the kit's flat canopies and populate the four cliff gardens.

    The sole caller places this geometry below the battlefield's existing XZ
    scale. The extent of the lane is |z| <= 3.20 in this space.
    """
    binary, trees, ground = merge_meshes(arena, binary)
    nodes = arena["nodes"]
    rng = Random(2048)

    def add(name, mesh, translation, scale, setback=0):
        x, y, z = translation
        side = -1 if x < 0 else 1
        translation = [side * max(side * x, side * bank_x(side, z) + setback), y, z]
        angle = rng.uniform(-math.pi, math.pi)
        terrain.append(len(nodes))
        nodes.append({"name": name, "mesh": mesh, "translation": translation, "scale": scale,
                      "rotation": [0, math.sin(angle * .5), 0, math.cos(angle * .5)]})

    source_stems = [i for i in terrain if nodes[i]["name"].startswith("Tree stem")]
    source_canopies = [i for i in terrain if nodes[i]["name"].startswith("Canopy")]
    if len(source_stems) != 18 or len(source_canopies) != len(source_stems):
        raise ValueError("Expected 18 authored grove trees in the Shard source art")
    old_trees = set(source_stems + source_canopies)
    terrain[:] = [index for index in terrain if index not in old_trees]
    for index, stem in enumerate(source_stems):
        primitive = arena["meshes"][nodes[stem]["mesh"]]["primitives"][0]
        bounds = arena["accessors"][primitive["attributes"]["POSITION"]]
        low, high = bounds["min"], bounds["max"]
        position = [(low[0] + high[0]) * .5, low[1], (low[2] + high[2]) * .5]
        scale = (high[1] - low[1]) / 1.48
        color = "rose" if index in (1, 3, 7, 10) else "green"
        shape = "broad" if index % 2 == 0 else "windswept"
        add(f"Grove tree {index + 1:02}", trees[color, shape], position, [.25 * scale, .33 * scale, .23 * scale])

    for index, (x, z, scale) in enumerate(((-4.35, -5.8, 1.08), (-5.0, 5.55, .88),
                                          (5.25, -5.65, .91), (5.85, 5.65, 1.06))):
        shape = "broad" if index % 2 == 0 else "windswept"
        add(f"Clifftop blossom tree {index + 1}", trees["rose", shape], [x, 0, z],
            [.34 * scale, .43 * scale, .33 * scale], setback=.66)

    flower_beds = (
        (-2.5, -4.18), (-3.56, -4.80), (-5.08, -4.84), (-5.69, -6.03), (-7.25, -4.75), (-2.54, -7.5),
        (-2.10, 4.78), (-3.39, 4.15), (-4.35, 4.48), (-5.8, 4.31), (-5.9, 6.14), (-2.1, 7.6),
        (2.35, -4.34), (3.55, -4.63), (4.60, -4.29), (5.81, -4.56), (6.5, -5.86), (3.71, -7.5),
        (3.35, 4.55), (4.5, 4.13), (5.79, 4.59), (6.81, 4.84), (7.92, 4.22), (3.44, 6.94),
        (-13.74, -3.92), (-12.81, 3.9), (-20.04, -3.87), (13.4, -3.92), (12.61, 3.88), (19.4, 3.93),
        (-4.48, -6.57), (-5.39, -5.94), (-4.74, 5.17), (-5.44, 5.45),
        (5.14, -6.28), (4.85, -5.18), (5.22, 5.59), (6.17, 5.48),
    )
    for index, (x, z) in enumerate(flower_beds):
        scale = rng.uniform(.50, .86)
        verge = math.copysign(max(abs(z), 4.14), z)
        add(f"Wildflowers {index + 1:02}", ground["wildflowers"], [x, .018, verge], [scale, .58 * scale, scale], setback=.29 + .2 * (index % 3))

    fern_beds = (
        (-2.18, -5.47), (-2.78, -6.24), (-3.97, -5.21), (-4.78, -7.09),
        (-5.73, -4.29), (-7.26, -6.40), (-3.42, 4.73), (-2.46, 6.28),
        (-3.0, 7.0), (-6.17, 4.57), (-7.16, 4.52), (2.64, -4.90),
        (3.58, -5.7), (3.14, -6.3), (4.32, -6.9), (7.72, -4.47),
        (2.58, 4.9), (3.07, 5.73), (4.51, 6.26), (6.38, 5.9),
        (6.72, 4.24), (8.40, 6.19),
    )
    for index, (x, z) in enumerate(fern_beds, start=1):
        scale = rng.uniform(.42, .75)
        add(f"Bank fern {index:02}", ground["fern"], [x, .015, z], [scale, scale, scale], setback=.24 + .24 * (index % 3))

    for side in (-1, 1):
        for direction in (-1, 1):
            for index, distance in enumerate((2.12, 3.25, 4.59, 6.03, 7.63, 9.34, 12.50, 14.49), start=1):
                x = direction * (distance + rng.uniform(-.23, .23))
                z = side * rng.uniform(3.75, 4.21)
                scale = rng.uniform(.29, .58)
                add(f"Meadow tuft {side:+}/{direction:+}/{index:02}", ground["meadow-tuft"],
                    [x, .015, z], [scale, scale, scale], setback=.24 + .24 * (index % 3))
    return binary
