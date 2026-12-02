# SPDX-License-Identifier: MPL-2.0
"""Stage Shard Causeway's painted surfaces and static lane-side masonry."""

import copy
import math
import random
import struct
import zlib
from collections import defaultdict


TILE_SIZE = 384


def linear_rgb(hex_color):
    srgb = [int(hex_color[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in srgb]


def noise_grid(seed, size):
    rng = random.Random(seed)
    values = [[rng.random() for _ in range(size)] for _ in range(size)]

    def sample(u, v):
        x, y = u * size, v * size
        i, j = math.floor(x), math.floor(y)
        a, b = x - i, y - j
        a, b = a * a * (3 - 2 * a), b * b * (3 - 2 * b)
        low, high = values[j % size], values[(j + 1) % size]
        left, right = i % size, (i + 1) % size
        return (1 - b) * ((1 - a) * low[left] + a * low[right]) + b * (
            (1 - a) * high[left] + a * high[right])

    return sample


def plank_color(u, v, broad, grain):
    # Width is authored by the existing deck slabs. This pigment follows the boards.
    fiber = 4.5 * math.sin(2 * math.pi * (82 * u + 0.55 * math.sin(v * math.tau)))
    split = max(0.0, math.sin(36 * math.tau * u + broad * 3)) ** 22
    value = broad * 25 + grain * 15 + fiber - 14 * split
    return (86 + value, 69 + value, 55 + value)


def surface_image(kind):
    broad = noise_grid(72, 6)
    detail = noise_grid(95, 32)
    rng = random.Random(151)
    sites = [[(rng.uniform(.15, .85), rng.uniform(.15, .85), rng.random())
              for _ in range(9)] for _ in range(9)]

    def color(u, v):
        macro, fine = broad(u, v), detail(u, v)
        grit = rng.uniform(-4, 4)
        if kind == "grass":
            value = 0.65 * macro + 0.35 * fine
            stalk = max(0.0, math.sin((119 * u + 51 * v) * math.tau + fine * 8)) ** 8
            return (36 + 55 * value + 8 * stalk + grit,
                    61 + 70 * value + 11 * stalk + grit,
                    26 + 27 * value + grit)
        if kind == "bridge":
            return tuple(c + grit for c in plank_color(u, v, macro, fine))

        # Periodic stone cells with irregular hairline joints and shallow bright edges.
        x, y = u * 9 + .22 * fine, v * 9 - .22 * fine
        i, j = math.floor(x), math.floor(y)
        first = second = float("inf")
        tint = 0
        for row in range(j - 1, j + 2):
            for column in range(i - 1, i + 2):
                a, b, variation = sites[row % 9][column % 9]
                squared = (x - column - a) ** 2 + (y - row - b) ** 2
                if squared < first:
                    first, second, tint = squared, first, variation
                elif squared < second:
                    second = squared
        joint = second - first
        edge = -21 * max(0, 1 - joint * 35) + 9 * max(0, 1 - abs(joint - .065) * 23)
        tone = 17 * macro + 7 * fine + 13 * tint + edge + grit
        return (178 + tone, 139 + tone, 99 + tone)

    rows = bytearray()
    for y in range(TILE_SIZE):
        rows.append(0)  # PNG filter method None.
        for x in range(TILE_SIZE):
            rows.extend(round(max(0, min(255, c))) for c in color(x / TILE_SIZE, y / TILE_SIZE))

    def chunk(tag, payload):
        return (struct.pack(">I", len(payload)) + tag + payload
                + struct.pack(">I", zlib.crc32(tag + payload)))

    header = struct.pack(">2I5B", TILE_SIZE, TILE_SIZE, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def add_view(document, binary, payload):
    binary.extend(b"\0" * (-len(binary) % 4))
    views = document["bufferViews"]
    views.append({"buffer": 0, "byteOffset": len(binary), "byteLength": len(payload)})
    binary.extend(payload)
    return len(views) - 1


def add_accessor(document, binary, data, kind):
    components = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[kind]
    indices = kind == "SCALAR"
    if indices:
        payload = struct.pack(f"<{len(data)}I", *data)
    else:
        payload = b"".join(struct.pack(f"<{components}f", *value) for value in data)
    entry = {"bufferView": add_view(document, binary, payload), "count": len(data),
             "componentType": 5125 if indices else 5126, "type": kind}
    if kind == "VEC3":
        entry.update(min=list(map(min, zip(*data))), max=list(map(max, zip(*data))))
    accessors = document["accessors"]
    accessors.append(entry)
    return len(accessors) - 1


def texture(document, binary, name, data, sampler):
    images = document.setdefault("images", [])
    textures = document.setdefault("textures", [])
    images.append({"name": name, "mimeType": "image/png", "bufferView": add_view(document, binary, data)})
    textures.append({"name": name, "source": len(images) - 1, "sampler": sampler})
    return len(textures) - 1


def material(document, name, color, emission=None):
    entry = {"name": name, "pbrMetallicRoughness": {
        "baseColorFactor": [*linear_rgb(color), 1], "metallicFactor": 0, "roughnessFactor": .88}}
    if emission is not None:
        entry["emissiveFactor"] = linear_rgb(emission)
    document["materials"].append(entry)
    return len(document["materials"]) - 1


def primitive_positions(document, binary, primitive):
    source = document["accessors"][primitive["attributes"]["POSITION"]]
    view = document["bufferViews"][source["bufferView"]]
    offset = view.get("byteOffset", 0) + source.get("byteOffset", 0)
    stride = view.get("byteStride", 12)
    return [struct.unpack_from("<3f", binary, offset + i * stride) for i in range(source["count"])]


def paint_surfaces(document, binary, terrain):
    samplers = document.setdefault("samplers", [])
    sampler = len(samplers)
    samplers.append({"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497})
    treatments = {
        "Sage field": ("grass", 8, 8), "Cool grove": ("grass", 8, 8),
        "Warm grove": ("grass", 8, 8), "Ivory path": ("stone", 6.5, 6.5),
        "Bridge deck": ("bridge", 2.44, 6.8),
    }
    tints = {"Plateau edge": "516933", "Board clay edge": "725A3E", "Board deep edge": "394035",
             "Bridge edge": "6B5344", "Bridge limestone": "A98D6F", "River stone": "7E827C",
             "Path inlays": "F3DAB0", "Tree stem": "493128", "Juniper": "3E651F",
             "Juniper tips": "75A041", "Honey leaves": "6C8426", "Honey tips": "A5AF3B"}
    materials = document["materials"]
    deck = material(document, "Bridge deck", "FFFFFF")
    original = {m["name"]: i for i, m in enumerate(materials)}
    images = {style: texture(document, binary, f"Causeway / {style}", surface_image(style), sampler)
              for style in ("grass", "stone", "bridge")}
    painted = {}
    for name, (style, _, _) in treatments.items():
        # Duplicate shared originals to preserve the four live structure scenes.
        authored = original[name]
        destination = deck
        if name != "Bridge deck":
            destination = len(materials)
            materials.append(copy.deepcopy(materials[authored]))
            materials[destination]["name"] = f"Causeway / {name}"
        target = materials[destination]
        target["emissiveFactor"] = [0, 0, 0]
        target["pbrMetallicRoughness"].update(
            baseColorFactor=[1, 1, 1, 1], baseColorTexture={"index": images[style]})
        painted[name] = destination
    tinted = {name: material(document, f"Causeway / {name}", color) for name, color in tints.items()}
    for node_index in terrain:
        node = document["nodes"][node_index]
        for primitive in document["meshes"][node["mesh"]]["primitives"]:
            name = materials[primitive["material"]]["name"]
            if node["name"].startswith("Bridge stone."):
                name = "Bridge deck"
            if name not in treatments:
                if name in tinted:
                    primitive["material"] = tinted[name]
                continue
            _, sx, sz = treatments[name]
            uv = [(x / sx, z / sz) for x, _, z in primitive_positions(document, binary, primitive)]
            primitive["material"] = painted[name]
            primitive["attributes"]["TEXCOORD_0"] = add_accessor(document, binary, uv, "VEC2")


class Masonry:
    def __init__(self):
        self.faces = defaultdict(list)

    def stroke(self, material, start, finish, width, height):
        x, z = start
        ex, ez = finish
        length = math.hypot(ex - x, ez - z)
        a, b = (ez - z) / length * width / 2, (x - ex) / length * width / 2
        self.faces[material].append([(x - a, height, z - b), (x + a, height, z + b),
                                     (ex + a, height, ez + b), (ex - a, height, ez - b)][::-1])

    def rings(self, materials, rings):
        self.faces[materials[0]].append(rings[0])
        for level, (bottom, top) in enumerate(zip(rings, rings[1:])):
            for i, low in enumerate(bottom):
                j = (i + 1) % len(bottom)
                index = min(level, len(materials) - 1)
                self.faces[materials[index]].append((low, top[i], top[j], bottom[j]))
        self.faces[materials[-1]].append(rings[-1][::-1])

    def post(self, x, z, levels, materials):
        self.rings(materials, [[(x + dx * radius, y, z + dz * radius)
                                for dx, dz in [(-1, -1), (1, -1), (1, 1), (-1, 1)]]
                               for y, radius in levels])

    def rock(self, x, z, rx, rz, height, materials, rng):
        outline = [rng.uniform(.8, 1.14) for _ in range(7)]
        angles = [math.tau * i / len(outline) + rng.uniform(-.14, .14) for i in range(len(outline))]
        rings = []
        for y, radius, shift in ((-.09, .62, 0), (.11, 1, 0), (.56, .81, .08), (.88, .42, .22)):
            rings.append([(x + (shift + math.cos(a) * p * radius) * rx,
                           y * height + (rng.uniform(-.08, .08) * height if y > 0 else 0),
                           z + math.sin(a) * p * radius * rz) for a, p in zip(angles, outline)])
        top = materials[-1] if rng.random() < .66 else materials[-2]
        self.rings([*materials[:-1], top], rings)

    def export(self, document, binary):
        primitives = []
        for material_index, faces in sorted(self.faces.items()):
            positions, normals, indices = [], [], []
            for face in faces:
                u, v = [[p[d] - face[0][d] for d in range(3)] for p in face[1:3]]
                normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2],
                          u[0] * v[1] - u[1] * v[0]]
                length = math.sqrt(sum(c * c for c in normal))
                if length < 1e-9:
                    continue
                offset = len(positions)
                positions.extend(face)
                normals.extend([tuple(c / length for c in normal)] * len(face))
                for i in range(1, len(face) - 1):
                    indices.extend((offset, offset + i, offset + i + 1))
            primitives.append({"material": material_index,
                               "attributes": {"POSITION": add_accessor(document, binary, positions, "VEC3"),
                                              "NORMAL": add_accessor(document, binary, normals, "VEC3")},
                               "indices": add_accessor(document, binary, indices, "SCALAR")})
        return primitives


def add_shore_stones(document, binary, terrain, shapes, materials, rng):
    river, = [document["nodes"][i] for i in terrain if document["nodes"][i]["name"].startswith("Mint river.")]
    primitive, = document["meshes"][river["mesh"]]["primitives"]
    outline = primitive_positions(document, binary, primitive)
    for side in (-1, 1):
        bank = sorted((z, x) for x, _, z in outline if x * side > 0)
        for (z0, x0), (z1, x1) in zip(bank, bank[1:]):
            count = max(1, round((z1 - z0) * 3.4))
            for n in range(count):
                weight = (n + rng.uniform(.18, .82)) / count
                z = z0 + (z1 - z0) * weight
                if abs(z) < 3.68 or abs(z) > 10.65:
                    continue
                x = x0 + (x1 - x0) * weight
                width = rng.uniform(.13, .40)
                shapes.rock(x + side * width * .66, z, width, rng.uniform(.19, .43),
                            rng.uniform(.08, .31), materials, rng)


def detail_masonry(document, binary, terrain):
    brass = material(document, "Causeway / inlaid brass", "D0A24D", "493211")
    ivory = material(document, "Causeway / worn ivory enamel", "E5CFAD")
    slate = material(document, "Causeway / cut slate", "596064")
    edge = material(document, "Causeway / slate edges", "78817D")
    rock = material(document, "Causeway / fractured bank stone", "626965")
    moss = material(document, "Causeway / moss on bank stone", "74824A")
    amber = material(document, "Causeway / amber glass", "FFC16A", "FFA835")
    shapes = Masonry()
    for side in (-1, 1):
        for flank in (-1, 1):
            z = flank * 2.99
            shapes.stroke(brass, (side * 1.96, z), (side * 23.62, z), .045, .039)
            for x in (5.3, 6.0, 6.7, 7.4, 8.1, 9.0, 10.1, 11.1, 15.0, 16.1, 17.2, 20.5, 21.6):
                z = flank * 2.61
                shapes.stroke(ivory, (side * (x - .14), z), (side * (x + .14), z), .065, .044)
            x, z = side * 1.64, flank * 3.21
            shapes.post(x, z, [(.40, .127), (.429, .122), (.436, .082)], [brass, brass, amber])
            for position in (2.55, 8.2, 16.7):
                x, z = side * position, flank * 3.56
                shapes.post(x, z, [(0, .22), (.12, .22), (.22, .125), (.98, .105),
                                   (1.03, .15), (1.24, .15), (1.31, .20), (1.42, .127)],
                            [slate, edge, slate, brass, amber, slate, edge])
        for x in (11, 22):
            radius = 1.44 if x == 11 else 2.02
            for offset, width in ((0, .029), (.19, .019)):
                angles = [math.tau * i / 40 for i in range(41)]
                points = [(side * x + (radius + offset) * math.cos(a),
                           (radius + offset) * math.sin(a)) for a in angles]
                for i, (a, b) in enumerate(zip(points, points[1:])):
                    if i % 10 not in (0, 1):
                        shapes.stroke(brass, a, b, width, .044)

    for z in (-2.53, 2.53):
        shapes.stroke(brass, (-1.72, z), (1.78, z), .045, .211)
        for x in (-1.39, -.68, .74, 1.45):
            shapes.stroke(ivory, (x - .10, z * .90), (x + .025, z * .85), .041, .211)
            shapes.stroke(ivory, (x + .025, z * .85), (x + .12, z * .90), .041, .211)
    for scale in (1.0, .51):
        triangle = [(.03 + x * scale, z * scale) for x, z in ((.62, 0), (-.48, .70), (-.48, -.70))]
        for a, b in zip(triangle, triangle[1:] + triangle[:1]):
            shapes.stroke(ivory, a, b, .067, .214)

    rng = random.Random(85)
    add_shore_stones(document, binary, terrain, shapes, (rock, slate, edge, moss), rng)
    for x, z, size in [(-3.1, -5.45, .95), (3.95, -4.8, 1.15), (-3.8, 5.47, 1.05),
                       (4.72, 5.55, 1.12), (-7.0, -4.52, 1.10), (7.7, 4.64, 1.03),
                       (-2.6, 8.34, .82), (2.7, -8.3, .76)]:
        for dx, dz, factor in ((0, 0, 1), (-.68, .29, .53), (.51, -.51, .45)):
            r = size * factor
            shapes.rock(x + dx, z + dz, r, r * .73, r, (rock, slate, edge, moss), rng)

    name = "Causeway / bridge inlays and bank masonry"
    mesh = len(document["meshes"])
    document["meshes"].append({"name": name, "primitives": shapes.export(document, binary)})
    terrain.append(len(document["nodes"]))
    document["nodes"].append({"name": name, "mesh": mesh})


def add_causeway_surfaces(document, binary, terrain):
    paint_surfaces(document, binary, terrain)
    detail_masonry(document, binary, terrain)
