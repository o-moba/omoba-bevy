# SPDX-License-Identifier: MPL-2.0
"""Build the two Shard Causeway land shelves and the rock below them."""

from bisect import bisect_right
import math
from random import Random

from causeway_surfaces import Masonry, add_accessor, cross, dot, material, surface_coordinates


# These are in the source board's GLB coordinates. The native scene scales XZ
# by 2.5. The central edges are straight so the bridge lands on both banks.
BOARD_EDGE = 10.83
BANKS = {
    -1: ((-BOARD_EDGE, 4.83), (-9.8, 4.42), (-8.7, 3.85), (-7.55, 3.63),
         (-6.52, 3.96), (-5.50, 4.52), (-4.50, 4.56), (-3.45, 4.10),
         (3.45, 4.10), (4.28, 4.58), (5.47, 4.89), (6.58, 4.63),
         (7.77, 4.30), (9.22, 4.61), (BOARD_EDGE, 5.04)),
    1: ((-BOARD_EDGE, 4.27), (-9.67, 3.88), (-8.45, 4.14), (-7.16, 4.87),
        (-6.08, 5.02), (-4.62, 4.75), (-3.45, 4.10),
        (3.45, 4.10), (4.48, 4.27), (5.71, 4.69), (6.92, 4.43),
        (8.10, 3.83), (9.60, 4.05), (BOARD_EDGE, 4.59)),
}


def bank_x(side, z):
    """Signed X coordinate of the grass lip at transverse coordinate Z."""
    outline = BANKS[side]
    z = max(-BOARD_EDGE, min(BOARD_EDGE, z))
    i = min(bisect_right(outline, (z, math.inf)), len(outline) - 1)
    (z0, x0), (z1, x1) = outline[i - 1:i + 1]
    grit = .095 * math.sin(z * 9.7 + side) + .051 * math.sin(z * 16.7 - side)
    return side * (x0 + (x1 - x0) * (z - z0) / (z1 - z0)
                   + min(1, max(0, (abs(z) - 3.45) * 2)) * grit)


def board_x(side, z):
    return side * (24.83 - max(0, abs(z) - 7.97))


def sections(side, rng):
    """Use shared vertices for the grass and the upper edge of the cliff."""
    keys = sorted({z for z, _ in BANKS[side]} | {-7.97, 7.97})
    stations = [keys[0]]
    for start, end in zip(keys, keys[1:]):
        count = max(1, round((end - start) / .47))
        stations.extend(start + (end - start) * (i + rng.uniform(-.21, .21)) / count
                        for i in range(1, count))
        stations.append(end)
    return stations


def outward(points, normal):
    a, b, c = points[:3]
    u, v = (tuple(right - left for left, right in zip(a, point)) for point in (b, c))
    return points if dot(cross(u, v), normal) >= 0 else points[::-1]


def publish(document, binary, terrain, name, batch, *, grass=None):
    primitives = batch.export(document, binary)
    for primitive in primitives:
        if primitive["material"] == grass:
            uv, _ = surface_coordinates(document, binary, primitive, "grass")
            primitive["attributes"]["TEXCOORD_0"] = add_accessor(document, binary, uv, "VEC2")
    mesh = len(document["meshes"])
    document["meshes"].append({"name": name, "primitives": primitives})
    terrain.append(len(document["nodes"]))
    document["nodes"].append({"name": name, "mesh": mesh})


def surface_and_rim(tops, cliffs, side, stations, grass, colors):
    for z0, z1 in zip(stations, stations[1:]):
        collar = ((bank_x(side, z0), 0, z0), (board_x(side, z0), 0, z0),
                  (board_x(side, z1), 0, z1), (bank_x(side, z1), 0, z1))
        tops.faces[grass].append(outward(collar, (0, 1, 0)))
        _, a, b, _ = collar
        cliffs.faces[colors[1]].append(outward(
            (a, b, (b[0] + side * .13, -.24, b[2]), (a[0] + side * .13, -.24, a[2])),
            (side, 0, 0),
        ))
        cliffs.faces[colors[2]].append(outward(
            ((a[0] + side * .13, -.24, a[2]), (b[0] + side * .13, -.24, b[2]),
             (b[0] - side * .39, -1.35, b[2]), (a[0] - side * .39, -1.35, a[2])),
            (side, 0, 0),
        ))


def fracture_station(side, z, rng):
    x = bank_x(side, z)
    swell = rng.uniform(-.31, .22) + math.sin(z * 2.48) * .14
    drift = rng.uniform(-.19, .19)
    return [(x, 0, z),
            (x + side * (swell * .38 - .09), rng.uniform(-.34, -.19), z),
            (x + side * swell, rng.uniform(-1.63, -.74), z + drift * .30),
            (x + side * (swell + rng.uniform(-.22, .25)), rng.uniform(-4.9, -2.7), z + drift),
            (x + side * (swell + rng.uniform(-.25, .55)), rng.uniform(-8.8, -6.10), z + drift * 1.24),
            (x + side * (swell + rng.uniform(-.37, .65)), rng.uniform(-12.3, -10.2), z + drift * 1.58),
            (x + side * (swell + rng.uniform(-.27, 1.09)), rng.uniform(-17.5, -14.4), z + drift * 1.68)]


def fissure(batch, face, side, vein, core):
    # Inset inside the actual rock face, with a thin raised crystal keel.
    def at(weights, relief):
        point = [sum(vertex[axis] * weight for vertex, weight in zip(face, weights)) for axis in range(3)]
        point[0] -= side * relief
        return tuple(point)

    top = at((.89, .075, .035), .027)
    left = at((.42, .08, .50), .028)
    right = at((.39, .18, .43), .026)
    foot = at((.12, .105, .775), .024)
    ridge = at((.44, .12, .44), .061)
    direction = (-side, 0, 0)
    for color, triangle in ((vein, (top, left, ridge)), (core, (top, ridge, right)),
                            (vein, (left, foot, ridge)), (vein, (ridge, foot, right))):
        batch.faces[color].append(outward(triangle, direction))


def wall(cliffs, shards, side, stations, colors, crystal_colors, rng):
    columns = [fracture_station(side, z, rng) for z in stations]
    towards_gap = (-side, 0, 0)
    for i, (first, second) in enumerate(zip(columns, columns[1:])):
        tone = rng.choice((0, 0, 0, 1, 1, 2))
        for level in range(len(first) - 1):
            a, b, c, d = first[level], second[level], second[level + 1], first[level + 1]
            if level == 0:
                tint = rng.choice((0, 0, 1))
            elif level < 3:
                tint = min(4, level + tone)
            else:
                tint = min(5, level - 1 + tone)
            # Color follows each fracture down the wall. Different normals on
            # its facets catch light without breaking the vertical bands.
            for triangle in ((a, b, d), (b, c, d)):
                cliffs.faces[colors[tint]].append(outward(triangle, towards_gap))
            if abs(a[2]) > 3.68 and i % 3 == 1 and (level == 2 or (level == 3 and i % 2 == 0)):
                fissure(shards, (a, b, d), side, crystal_colors[0], crystal_colors[1])

    for direction, column in ((-1, columns[0]), (1, columns[-1])):
        x, _, z = column[0]
        shoulder = side * 8.1
        # Continue the deep wall around the exposed end of each bank to show
        # rock volume when the camera catches the board edges.
        taper = [(x + (shoulder - x) * .60, height * .48, z) for _, height, _ in column]
        for level, (a, b) in enumerate(zip(column, column[1:])):
            c, d = taper[level + 1], taper[level]
            cliffs.faces[colors[min(level + 1, 5)]].append(outward((a, b, c, d), (0, 0, direction)))
        far = (board_x(side, z), 0, z)
        cliffs.faces[colors[2]].append(outward(
            (taper[0], far, (far[0], -1.35, z), taper[1]), (0, 0, direction),
        ))
        cliffs.faces[colors[3]].append(outward(
            (taper[1], (far[0], -1.35, z), taper[-1]), (0, 0, direction),
        ))


def basalt_spur(batch, side, z, thickness, depth, palette, rng):
    x = bank_x(side, z) + side * .07
    shoulder = rng.uniform(.32, .59)
    lean = rng.uniform(-.18, .14)
    outline = ((.67, -.70), (-.42, -1), (-1, -.15), (-.76, .72), (.22, 1), (.74, .59))
    rings = []
    for rise, width, setback in ((0, .61, 0), (.20, 1, 0), (.66, .88, .12), (1, .36, .42)):
        rings.append([(x + side * (dx * width + setback) * thickness,
                       -shoulder - rise * depth + rng.uniform(-.17, .17),
                       z + (dz * width + lean * rise) * thickness)
                      for dx, dz in outline])
    batch.faces[palette[0]].append(outward(rings[0], (0, 1, 0)))
    for level, (high, low) in enumerate(zip(rings, rings[1:])):
        for i, point in enumerate(high):
            j = (i + 1) % len(outline)
            dx, dz = outline[i]
            ex, ez = outline[j]
            direction = (side * (dx + ex), 0, dz + ez)
            tint = palette[min(level + 1 + i % 2, 4)]
            for face in ((point, high[j], low[i]), (high[j], low[j], low[i])):
                batch.faces[tint].append(outward(face, direction))


def crystal(batch, origin, tip, radius, palette, rng):
    ax = tuple(end - start for start, end in zip(origin, tip))
    length = math.sqrt(dot(ax, ax))
    ax = tuple(component / length for component in ax)
    u = cross(ax, (0, 0, 1))
    length = math.sqrt(dot(u, u))
    u = tuple(component / length for component in u)
    v = cross(ax, u)
    turn = rng.uniform(0, math.tau)

    def ring(travel, width):
        points = []
        for i in range(5):
            angle = turn + i * math.tau / 5
            points.append(tuple(a + (b - a) * travel + radius * width * (p * math.cos(angle) + q * math.sin(angle))
                                for a, b, p, q in zip(origin, tip, u, v)))
        return points

    root, shoulder = ring(0, .72), ring(.68, 1)
    center = tuple(a + (b - a) * .68 for a, b in zip(origin, tip))
    for i, point in enumerate(shoulder):
        j = (i + 1) % len(shoulder)
        facing = tuple(p - c for p, c in zip(point, center))
        batch.faces[palette[i % len(palette)]].append(outward((root[i], root[j], shoulder[j], point), facing))
        batch.faces[palette[(i + 1) % len(palette)]].append(outward((point, shoulder[j], tip), facing))


def islet(batch, x, y, z, size, depth, stone, grass, crystals, rng):
    angles = [math.tau * i / 7 + rng.uniform(-.19, .19) for i in range(7)]
    edges = [rng.uniform(.70, 1.17) for _ in angles]
    rings = []
    for level, radius, shift in ((0, .74, 0), (.16, 1, .04), (.43, .81, .12), (.81, .46, .28), (1, .12, .31)):
        rings.append([(x + size * (shift + math.cos(angle) * radius * edge),
                       y - depth * level + rng.uniform(-.095, .095),
                       z + size * math.sin(angle) * radius * edge)
                      for angle, edge in zip(angles, edges)])
    for i, a in enumerate(rings[0]):
        j = (i + 1) % len(angles)
        batch.faces[grass[i % len(grass)]].append(outward((a, rings[0][j], (x, y + .09, z)), (0, 1, 0)))
        for level, (top, bottom) in enumerate(zip(rings, rings[1:])):
            tint = stone[min(level + rng.choice((0, 1)), len(stone) - 1)]
            center = (math.cos(angles[i]), 0, math.sin(angles[i]))
            for face in ((top[i], top[j], bottom[i]), (top[j], bottom[j], bottom[i])):
                batch.faces[tint].append(outward(face, center))
    tip = (x + size * .25, y - depth * 1.38, z - size * .11)
    crystal(batch, (x + size * .24, y - depth * .74, z), tip, size * .21, crystals, rng)
    if size > .55:
        crystal(batch, (x - size * .17, y - depth * .32, z + size * .21),
                (x - size * .36, y - depth * .94, z + size * .39), size * .11, crystals, rng)


def add_causeway_chasm(document, binary, terrain):
    rng = Random(913)
    materials = document["materials"]
    grass = next(i for i, value in enumerate(materials) if value["name"] == "Causeway / Sage field")
    palette = tuple(material(document, f"Causeway / {name}", color) for name, color in (
        ("weathered cliff lip", "606563"), ("slate escarpment", "4A5667"), ("split basalt", "39475B"),
        ("blue bedrock", "29374F"), ("shadowed basalt", "1C2A42"), ("deep bedrock", "102037"),
    ))
    crystal_colors = tuple(material(document, f"Causeway / {name}", color, glow, brightness=strength)
                           for name, color, glow, strength in (
        ("blue crystal matrix", "22798F", "09556C", .85),
        ("luminous turquoise crystal", "54CDE4", "1C8FB3", 1.18),
        ("violet crystal facet", "255772", "123954", .58),
    ))
    moss = tuple(material(document, f"Causeway / {name}", color) for name, color in (
        ("islet moss", "536646"), ("islet lichen", "7A8853"),
    ))
    tops, cliffs, shards = Masonry(), Masonry(), Masonry()
    for side in (-1, 1):
        marks = sections(side, rng)
        surface_and_rim(tops, cliffs, side, marks, grass, palette)
        wall(cliffs, shards, side, marks, palette, crystal_colors, rng)
        for z, width, depth in ((-9.2, .50, 9.3), (-6.78, .39, 6.6), (-5.21, .52, 7.9),
                                (4.71, .40, 7.2), (6.24, .48, 8.9), (8.78, .42, 6.9)):
            basalt_spur(cliffs, side, z + rng.uniform(-.33, .33), width, depth, palette, rng)

    for x, y, z, size, depth in (
        (-1.95, -2.15, -6.25, .72, 2.97), (1.87, -3.55, -8.38, .59, 3.13),
        (2.14, -2.70, 6.35, .76, 3.05), (-2.12, -3.30, 8.75, .66, 3.80),
        (.48, -6.72, 5.38, .53, 3.99), (-.39, -6.20, -5.22, .46, 3.18),
        (-1.55, -7.45, 9.96, .46, 4.54), (1.26, -7.82, -10.33, .39, 4.08),
    ):
        islet(shards, x, y, z, size, depth, palette[1:], moss, crystal_colors, rng)

    nodes = document["nodes"]

    def on_land(index):
        node = nodes[index]
        name = node["name"]
        if name.startswith(("Clipped earth board", "Mint river", "Water glint", "Bank stone", "River-bank pebble")):
            return False
        if name.startswith(("Grove plateau", "Sparse grass", "Low grove stone")):
            primitive = document["meshes"][node["mesh"]]["primitives"][0]
            bounds = document["accessors"][primitive["attributes"]["POSITION"]]
            x, _, z = [(low + high) * .5 for low, high in zip(bounds["min"], bounds["max"])]
            side = -1 if x < 0 else 1
            return side * (x - bank_x(side, z)) > .15
        return True

    terrain[:] = [index for index in terrain if on_land(index)]
    publish(document, binary, terrain, "Causeway / split meadow tops", tops, grass=grass)
    publish(document, binary, terrain, "Causeway / stratified cliffs", cliffs)
    publish(document, binary, terrain, "Causeway / suspended shards", shards)
