# SPDX-License-Identifier: MPL-2.0
"""Bake Verdant's walking surfaces and crossing detail into the staged GLB."""

import math
from pathlib import Path
import random
import sys

# Use the same texture and glTF writers as the native Shard Causeway build.
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "prototypes/low-poly"))
from causeway_surfaces import Masonry, add_accessor, cross, dot, material, texture
from causeway_textures import byte, noise_grid, png, smooth, surface_maps


def stone_maps():
    size = 384
    cells = 12
    rng = random.Random(2026)
    stones = [[(rng.uniform(.2, .8), rng.uniform(.2, .8), rng.random())
               for _ in range(cells)] for _ in range(cells)]
    stain, grit = noise_grid(247, 19), noise_grid(39, 77)
    colors, heights = bytearray(), []
    for j in range(size):
        for i in range(size):
            u, v = (i + .5) / size, (j + .5) / size
            patina, fine = stain(u, v), grit(u, v)
            x = u * cells + .30 * patina + .08 * fine
            y = v * cells - .24 * patina + .08 * fine
            fx, fy = math.floor(x), math.floor(y)
            nearest = second = math.inf
            tone = .5
            for gy in range(fy - 1, fy + 2):
                for gx in range(fx - 1, fx + 2):
                    ox, oy, color = stones[gy % cells][gx % cells]
                    distance = (x - gx - ox) ** 2 + (y - gy - oy) ** 2
                    if distance < nearest:
                        nearest, second, tone = distance, nearest, color
                    elif distance < second:
                        second = distance
            top = smooth(.009, .104, second - nearest)
            variation = patina * 17 + fine * 13 + tone * 18
            colors.extend(byte((channel + variation) * (.83 + .17 * top))
                          for channel in (150, 116, 90))
            heights.append(top * (.011 + .005 * tone) + patina * .010 + .005 * fine)

    normals = bytearray()
    for j in range(size):
        above, below = ((j - 1) % size) * size, ((j + 1) % size) * size
        for i in range(size):
            left, right = (i - 1) % size, (i + 1) % size
            slope_u = (heights[j * size + right] - heights[j * size + left]) * 16
            slope_v = (heights[below + i] - heights[above + i]) * 16
            length = math.sqrt(slope_u * slope_u + slope_v * slope_v + 1)
            normals.extend(byte(127.5 * (1 + value / length)) for value in (-slope_u, -slope_v, 1))
    return {"albedo": png(size, size, colors), "normal": png(size, size, normals)}


def material_maps(document, binary):
    samplers = document.setdefault("samplers", [])
    repeat = len(samplers)
    samplers.append({"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497})
    clamp = len(samplers)
    samplers.append({"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071})
    generated = {}
    for label, sampler, maps in (
        ("sandstone", repeat, stone_maps()),
        ("meadow", repeat, surface_maps("grass")),
        ("timber", clamp, surface_maps("bridge")),
    ):
        generated[label] = {kind: texture(document, binary, f"Verdant / {label} {kind}", pixels, sampler)
                            for kind, pixels in maps.items()}

    def finish(name, maps, tint, roughness):
        index = material(document, f"Verdant / {name}", tint)
        entry = document["materials"][index]
        pbr = entry["pbrMetallicRoughness"]
        pbr.update(baseColorTexture={"index": maps["albedo"]}, roughnessFactor=roughness)
        if "normal" in maps:
            entry["normalTexture"] = {"index": maps["normal"]}
        if "surface" in maps:
            pbr["metallicRoughnessTexture"] = {"index": maps["surface"]}
            entry["occlusionTexture"] = {"index": maps["surface"], "strength": .50}
        return index

    return {
        "lane": finish("sandstone lane", generated["sandstone"], "F1E9E3", .87),
        "plaza": finish("slate sanctuary paving", generated["sandstone"], "AFC6E3", .88),
        "clearing": finish("weathered camp floor", generated["sandstone"], "A89781", .94),
        "meadow": finish("meadow sunlight", generated["meadow"], "FEF7E4", .93),
        "meadow_shadow": finish("meadow shade", generated["meadow"], "E7E9D9", .94),
        "meadow_light": finish("meadow verge", generated["meadow"], "FFFDE9", .94),
        "timber": finish("weathered bridge timber", generated["timber"], "F4EEE9", .96),
    }


def assign_texture(document, binary, primitive, material_index, mode, read):
    attributes = primitive["attributes"]
    points = read(document, binary, attributes["POSITION"])
    normals = read(document, binary, attributes["NORMAL"])
    coordinates, tangents = [], []
    for (x, y, z), normal in zip(points, normals):
        if mode == "meadow":
            coordinates.append((x / 13.0, z / 13.0))
            continue
        if mode == "timber":
            coordinates.append(((x + 14) / 28, (z + 6) / 12))
            u_dir, v_dir = ((0, 0, 1), (0, 1, 0)) if abs(normal[0]) > .9 else ((1, 0, 0), (0, 0, 1))
        elif abs(normal[1]) >= .5:
            coordinates.append((x / 10.5, z / 10.5))
            u_dir, v_dir = (1, 0, 0), (0, 0, 1)
        elif abs(normal[2]) > abs(normal[0]):
            coordinates.append((x / 10.5, y / 10.5))
            u_dir, v_dir = (1, 0, 0), (0, 1, 0)
        else:
            coordinates.append((z / 10.5, y / 10.5))
            u_dir, v_dir = (0, 0, 1), (0, 1, 0)
        projected = dot(u_dir, normal)
        tangent = tuple(a - projected * b for a, b in zip(u_dir, normal))
        length = math.sqrt(dot(tangent, tangent))
        tangent = tuple(v / length for v in tangent)
        tangents.append((*tangent, 1.0 if dot(cross(normal, tangent), v_dir) > 0 else -1.0))
    attributes["TEXCOORD_0"] = add_accessor(document, binary, coordinates, "VEC2")
    if tangents:
        attributes["TANGENT"] = add_accessor(document, binary, tangents, "VEC4")
    primitive["material"] = material_index


def paint_bridge(document, binary, mesh, timber, read):
    wooden = []
    for source in mesh["primitives"]:
        points = read(document, binary, source["attributes"]["POSITION"])
        indices = [index for index, in read(document, binary, source["indices"])]
        deck, stone = [], []
        for i in range(0, len(indices), 3):
            face = indices[i:i + 3]
            top = all(abs(points[index][1] - .02) < .00001 and abs(points[index][2]) <= 6.0
                      for index in face)
            (deck if top else stone).extend(face)
        if not deck:
            continue
        # Keep the original masonry sides and railings, with the timber
        # material applied only to the existing flush walking triangles.
        if not stone:
            raise ValueError("Expected a mixed deck and masonry primitive in the authored bridge")
        source["indices"] = add_accessor(document, binary, stone, "SCALAR")
        surface = {**source, "attributes": source["attributes"].copy(),
                   "indices": add_accessor(document, binary, deck, "SCALAR")}
        # Positions are shared across the deck, sides and piers. Provide UVs
        # and a stable deck-space tangent for every vertex in that accessor.
        assign_texture(document, binary, surface, timber, "timber", read)
        wooden.append(surface)
    if not wooden:
        raise ValueError("The authored center bridge has no flat deck triangles to paint")
    mesh["primitives"].extend(wooden)


def bridge_inlays(document, binary, bridge, amber):
    brass = material(document, "Verdant / bridge brass", "C6A156", "4B2B0B")
    ivory = material(document, "Verdant / weathered bridge inlay", "DBC5A5")
    steel = material(document, "Verdant / patinated bridge iron", "4A4140")
    shapes = Masonry()
    for side in (-1, 1):
        z = side * 5.25
        shapes.stroke(steel, (-13.72, z), (13.72, z), .20, .030)
        shapes.stroke(brass, (-13.70, z), (13.70, z), .071, .035)
        for step in range(-6, 7):
            x = 2.0 * step
            shapes.stroke(ivory, (x - .10, z), (x + .10, z), .072, .039)
        for x in (-11.8, -8.0, -4.2, 4.2, 8.0, 11.8):
            shapes.stroke(ivory, (x - .27, z * .88), (x, z * .80), .077, .029)
            shapes.stroke(ivory, (x, z * .80), (x + .27, z * .88), .077, .029)
        for x in (-12.94, 12.94):
            shapes.post(x, side * 6.43, [(.025, .30), (.059, .29), (.072, .23)], [steel, brass, amber])

    for scale in (1, .52):
        points = [(x * scale, z * scale) for x, z in ((1.72, 0), (-.86, 1.58), (-.86, -1.58))]
        for a, b in zip(points, points[1:] + points[:1]):
            shapes.stroke(ivory, a, b, .105, .031)

    for side in (-1, 1):
        for along in (-1, 1):
            start, end = 14.1 * along, 29.0 * along
            shapes.stroke(brass, (start, side * 5.25), (end, side * 5.25), .063, .006)
            for i in range(8):
                x = (15.1 + i * 1.70) * along
                shapes.stroke(ivory, (x - .26, side * 4.79), (x + .26, side * 4.79), .086, .013)

    name = "Verdant / central crossing inlays"
    node_index = len(document["nodes"])
    document["nodes"].append({"name": name, "mesh": len(document["meshes"])})
    document["meshes"].append({"name": name, "primitives": shapes.export(document, binary)})
    bridge["children"].append(node_index)


def add_shore_stones(document, binary):
    # The gameplay channel ends at 7.5 authored meters, followed by a shallow
    # 1.5m bank cap. Small rock groups break that edge around the mid crossing.
    rock_tones = (
        ("wet shale", "454D50"),
        ("bank granite", "62696A"),
        ("sunlit bank gravel", "858780"),
        ("shale stratum", "535963"),
        ("bank moss", "596446"),
        ("stone lichen", "768169"),
    )
    materials = tuple(material(document, f"Verdant / {name}", color) for name, color in rock_tones)
    shapes = Masonry()
    rng = random.Random(87241)
    diagonal = math.sqrt(.5)
    for bank in (-1, 1):
        for direction in (-1, 1):
            for anchor in (9.75, 13.0, 17.8, 25.4, 32.5):
                start = direction * (anchor + rng.uniform(-.45, .45))
                verge = bank * rng.uniform(8.05, 9.10)
                size = rng.uniform(.66, 1.10)
                for along_delta, bank_delta, scale in (
                    (0, 0, 1), (-.95, .42, .58), (.81, .22, .72),
                    (.54, -.52, .62), (-.32, -.78, .49), (1.25, -.16, .43),
                ):
                    along = start + direction * along_delta
                    across = verge + bank * bank_delta
                    x, z = (along - across) * diagonal, (-along - across) * diagonal
                    radius = size * scale
                    shapes.rock(x, z, radius, radius * rng.uniform(.63, .93), radius * .36,
                                materials, rng, base=-.065)
    name = "Verdant / low riverbank stones"
    document["scenes"][0]["nodes"].append(len(document["nodes"]))
    document["nodes"].append({"name": name, "mesh": len(document["meshes"])})
    document["meshes"].append({"name": name, "primitives": shapes.export(document, binary)})


def apply_surface_art(document, binary, read):
    maps = material_maps(document, binary)
    amber = material(document, "Verdant / amber lantern glass", "FBC580", "FFB352", brightness=2.3)
    meadow_styles = {"VC / moss meadow": "meadow", "VC / moss shadow": "meadow_shadow",
                     "VC / moss light": "meadow_light"}
    visited_lanterns = set()
    for index in document["scenes"][0]["nodes"]:
        node = document["nodes"][index]
        name = node["name"]
        asset = node.get("extras", {}).get("asset_id")
        if asset == "bridge":
            for child in node["children"]:
                mesh = document["meshes"][document["nodes"][child]["mesh"]]
                paint_bridge(document, binary, mesh, maps["timber"], read)
            bridge_inlays(document, binary, node, amber)
        if asset == "lantern":
            for child in node["children"]:
                mesh_index = document["nodes"][child]["mesh"]
                if mesh_index in visited_lanterns:
                    continue
                visited_lanterns.add(mesh_index)
                for primitive in document["meshes"][mesh_index]["primitives"]:
                    if document["materials"][primitive["material"]]["name"] == "VC / emerald beacon":
                        primitive["material"] = amber
        if "mesh" not in node:
            continue
        for primitive in document["meshes"][node["mesh"]]["primitives"]:
            original = document["materials"][primitive["material"]]["name"]
            if name.startswith("Landscape / meadow"):
                assign_texture(document, binary, primitive, maps[meadow_styles[original]], "meadow", read)
            elif original == "VC / worn ceremonial paving":
                style = "plaza" if name.startswith("Base ") else "lane"
                assign_texture(document, binary, primitive, maps[style], "stone", read)
            elif name.startswith(("River crossing / corner watergate", "Boss / stone dial")):
                assign_texture(document, binary, primitive, maps["plaza"], "stone", read)
            elif name.startswith("Camp ") and " / clearing" in name:
                assign_texture(document, binary, primitive, maps["clearing"], "stone", read)
    add_shore_stones(document, binary)
    document["buffers"][0]["byteLength"] = len(binary)
