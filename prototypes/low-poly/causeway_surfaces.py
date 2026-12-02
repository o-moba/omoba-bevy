# SPDX-License-Identifier: MPL-2.0
"""Stage Shard Causeway's painted surfaces and static lane-side masonry."""

import copy
import math
import random
import struct
from collections import defaultdict

from causeway_textures import LANE_HALF_LENGTH, LANE_HALF_WIDTH, surface_maps


def linear_rgb(hex_color):
    srgb = [int(hex_color[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in srgb]


def add_view(document, binary, payload):
    binary.extend(b"\0" * (-len(binary) % 4))
    views = document["bufferViews"]
    views.append({"buffer": 0, "byteOffset": len(binary), "byteLength": len(payload)})
    binary.extend(payload)
    return len(views) - 1


def add_accessor(document, binary, data, kind):
    components = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[kind]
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


def material(document, name, color, emission=None, *, brightness=1):
    entry = {"name": name, "pbrMetallicRoughness": {
        "baseColorFactor": [*linear_rgb(color), 1], "metallicFactor": 0, "roughnessFactor": .88}}
    if emission is not None:
        entry["emissiveFactor"] = linear_rgb(emission)
        if brightness != 1:
            extension = "KHR_materials_emissive_strength"
            entry["extensions"] = {extension: {"emissiveStrength": brightness}}
            extensions = document.setdefault("extensionsUsed", [])
            if extension not in extensions:
                extensions.append(extension)
    document["materials"].append(entry)
    return len(document["materials"]) - 1


def primitive_vectors(document, binary, primitive, attribute="POSITION"):
    source = document["accessors"][primitive["attributes"][attribute]]
    view = document["bufferViews"][source["bufferView"]]
    offset = view.get("byteOffset", 0) + source.get("byteOffset", 0)
    stride = view.get("byteStride", 12)
    return [struct.unpack_from("<3f", binary, offset + i * stride) for i in range(source["count"])]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def center_bridge(document, terrain):
    """Align the baked bridge assembly with the native lane midpoint."""
    parts = [
        document["nodes"][i] for i in terrain
        if document["nodes"][i]["name"].split(".", 1)[0] in {"Bridge apron", "Bridge stone", "Bridge curb"}
    ]
    if not parts:
        raise ValueError("Missing the authored Shard Causeway bridge")
    extents = []
    for part in parts:
        x = part.get("translation", [0, 0, 0])[0]
        for primitive in document["meshes"][part["mesh"]]["primitives"]:
            positions = document["accessors"][primitive["attributes"]["POSITION"]]
            extents.append((x + positions["min"][0], x + positions["max"][0]))
    midpoint = (min(low for low, _ in extents) + max(high for _, high in extents)) / 2
    for part in parts:
        part.setdefault("translation", [0, 0, 0])[0] -= midpoint


def surface_coordinates(document, binary, primitive, style, x_offset):
    positions = primitive_vectors(document, binary, primitive)
    if style == "grass":
        return [(x / 7.2, z / 7.2) for x, _, z in positions], None

    normals = primitive_vectors(document, binary, primitive, "NORMAL")
    half_x, half_z = {
        "stone": (LANE_HALF_LENGTH, LANE_HALF_WIDTH),
        "bridge": (1.79, 3.18),
    }[style]
    uv, tangents = [], []
    for (x, y, z), normal in zip(positions, normals):
        if abs(normal[1]) >= .5:
            u = (x + x_offset + half_x) / (2 * half_x)
            v = (z + half_z) / (2 * half_z)
            u_dir, v_dir = (1, 0, 0), (0, 0, 1)
        elif abs(normal[2]) > abs(normal[0]):
            u = (x + x_offset + half_x) / (2 * half_x)
            v = .12 + y * .65
            u_dir, v_dir = (1, 0, 0), (0, 1, 0)
        else:
            u = (z + half_z) / (2 * half_z)
            v = .12 + y * .65
            u_dir, v_dir = (0, 0, 1), (0, 1, 0)
        projection = dot(normal, u_dir)
        tangent = tuple(a - b * projection for a, b in zip(u_dir, normal))
        magnitude = math.sqrt(dot(tangent, tangent))
        tangent = tuple(c / magnitude for c in tangent)
        hand = 1.0 if dot(cross(normal, tangent), v_dir) > 0 else -1.0
        uv.append((u, v))
        tangents.append((*tangent, hand))
    return uv, tangents


def paint_surfaces(document, binary, terrain):
    samplers = document.setdefault("samplers", [])
    repeat = len(samplers)
    for wrap in (10497, 33071):
        samplers.append({"magFilter": 9729, "minFilter": 9987, "wrapS": wrap, "wrapT": wrap})
    treatments = {"Sage field": "grass", "Cool grove": "grass", "Warm grove": "grass",
                  "Ivory path": "stone", "Bridge deck": "bridge"}
    tints = {"Plateau edge": "516933", "Board clay edge": "725A3E", "Board deep edge": "394035",
             "Bridge edge": "6B5344", "Bridge limestone": "A98D6F", "River stone": "7E827C",
             "Path inlays": "F3DAB0", "Tree stem": "493128", "Juniper": "3E651F",
             "Juniper tips": "75A041", "Honey leaves": "6C8426", "Honey tips": "A5AF3B"}
    materials = document["materials"]
    deck = material(document, "Bridge deck", "FFFFFF")
    original = {m["name"]: i for i, m in enumerate(materials)}
    images = {}
    for style in ("grass", "stone", "bridge"):
        sampler = repeat if style == "grass" else repeat + 1
        images[style] = {kind: texture(document, binary, f"Causeway / {style} {kind}", payload, sampler)
                         for kind, payload in surface_maps(style).items()}
    painted = {}
    for name, style in treatments.items():
        # Duplicate shared originals to preserve the four live structure scenes.
        authored = original[name]
        destination = deck
        if name != "Bridge deck":
            destination = len(materials)
            materials.append(copy.deepcopy(materials[authored]))
            materials[destination]["name"] = f"Causeway / {name}"
        target = materials[destination]
        target["emissiveFactor"] = [0, 0, 0]
        maps = images[style]
        pbr = target["pbrMetallicRoughness"]
        pbr.update(baseColorFactor=[1, 1, 1, 1], baseColorTexture={"index": maps["albedo"]})
        if "normal" in maps:
            target["normalTexture"] = {"index": maps["normal"]}
            target["occlusionTexture"] = {"index": maps["surface"], "strength": .47}
            pbr.update(roughnessFactor=1, metallicFactor=0,
                       metallicRoughnessTexture={"index": maps["surface"]})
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
            x_offset = node.get("translation", [0, 0, 0])[0]
            uv, tangents = surface_coordinates(document, binary, primitive, treatments[name], x_offset)
            primitive["material"] = painted[name]
            primitive["attributes"]["TEXCOORD_0"] = add_accessor(document, binary, uv, "VEC2")
            if tangents is not None:
                primitive["attributes"]["TANGENT"] = add_accessor(document, binary, tangents, "VEC4")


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

    def rock(self, x, z, rx, rz, height, materials, rng, base=0):
        shadow, stone, light, seam, moss, lichen = materials
        sides = 8
        outline = [rng.uniform(.79, 1.16) for _ in range(sides)]
        turn = rng.uniform(-.50, .50)
        angles = [turn + math.tau * i / sides + rng.uniform(-.16, .16) for i in range(sides)]
        lean = rng.uniform(-.23, .23)
        slope = rng.uniform(-.23, .23) * height
        rings = []
        for rise, radius, tilt in ((-.13, .68, 0), (.23, 1, .12), (.45, .90, .57),
                                   (.53, .88, .74), (.72, .86, .92), (.96, .51, 1)):
            rings.append([(x + (lean * tilt + math.cos(a) * p * radius) * rx,
                           base + rise * height + tilt * (slope * math.cos(a) + rng.uniform(-.06, .06) * height),
                           z + math.sin(a) * p * radius * rz) for a, p in zip(angles, outline)])
        for level, (bottom, top) in enumerate(zip(rings, rings[1:])):
            for i, low in enumerate(bottom):
                j = (i + 1) % sides
                tone = rng.random()
                if level == 0:
                    color = shadow if tone < .63 else stone
                elif level == 2:
                    color = seam if tone < .70 else stone
                elif level > 2 and tone < .19:
                    color = moss if tone < .10 else lichen
                else:
                    color = stone if tone < .77 else light
                self.faces[color].append((low, top[i], top[j]))
                self.faces[color if rng.random() < .67 else stone].append((low, top[j], bottom[j]))
        peak = (x + rx * (lean + .13), base + height * 1.013, z - .12 * rz)
        top = rings[-1]
        for i, a in enumerate(top):
            b = top[(i + 1) % sides]
            color = rng.choice((stone, stone, light, light, moss, lichen))
            self.faces[color].append((a, peak, b))

    def upright_glyph(self, material, x, z, side, bottom, width):
        # The sigil is inlaid on a lane-facing slab and reads from both ends.
        corners = [(-.51, 0), (0, .91), (.51, 0)]
        for a, b in zip(corners, corners[1:] + corners[:1]):
            x0, y0 = a[0] * width, bottom + a[1] * width
            x1, y1 = b[0] * width, bottom + b[1] * width
            length = math.hypot(x1 - x0, y1 - y0)
            nx, ny = (y1 - y0) * .023 / length, (x0 - x1) * .023 / length
            face = [(x + x0 + nx, y0 + ny, z), (x + x0 - nx, y0 - ny, z),
                    (x + x1 - nx, y1 - ny, z), (x + x1 + nx, y1 + ny, z)]
            self.faces[material].append(face if side > 0 else face[::-1])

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
    outline = primitive_vectors(document, binary, primitive)
    for side in (-1, 1):
        bank = sorted((z, x) for x, _, z in outline if x * side > 0)
        for (z0, x0), (z1, x1) in zip(bank, bank[1:]):
            count = max(1, round((z1 - z0) * 2.55))
            for n in range(count):
                weight = (n + rng.uniform(.15, .85)) / count
                z = z0 + (z1 - z0) * weight
                if abs(z) < 3.86 or abs(z) > 10.54:
                    continue
                x = x0 + (x1 - x0) * weight
                shelf = math.sin(z * 2.2 + side * 3.1) + math.sin(z * .71)
                reach = rng.uniform(.11, .35)
                if shelf > .24:
                    width = rng.uniform(.30, .53)
                    shapes.rock(x + side * reach, z, width, rng.uniform(.27, .59),
                                rng.uniform(.23, .45), materials, rng, base=-.045)
                    if n % 3 == 0 and abs(z) < 9.6:
                        shapes.rock(x - side * .24, z + .12, width * .62, .27, .18,
                                    materials, rng, base=-.060)
                else:
                    width = rng.uniform(.12, .24)
                    shapes.rock(x + side * reach * 1.57, z, width, rng.uniform(.16, .39),
                                rng.uniform(.08, .19), materials, rng, base=-.028)


def detail_masonry(document, binary, terrain):
    brass = material(document, "Causeway / inlaid brass", "D0A24D", "493211")
    ivory = material(document, "Causeway / worn ivory enamel", "E5CFAD")
    slate = material(document, "Causeway / cut slate", "596064")
    edge = material(document, "Causeway / slate edges", "78817D")
    layers = (
        ("wet stone", "374A51"), ("granite", "666A75"), ("granite bevel", "949198"),
        ("dark stratum", "4D505F"), ("dense moss", "55654A"), ("warm lichen", "7C8669"),
    )
    stone_layers = tuple(material(document, f"Causeway / {name}", color) for name, color in layers)
    amber = material(document, "Causeway / amber glass", "FFCE7A", "FFB14C", brightness=2.25)
    shade = material(document, "Causeway / oxidised iron", "38333A")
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
                shapes.post(x, z, [(-.04, .23), (.075, .23), (.14, .172), (.24, .135),
                                   (1.03, .098), (1.075, .119), (1.28, .119), (1.32, .155),
                                   (1.41, .163), (1.54, .101)],
                            [slate, edge, slate, slate, brass, amber, shade, slate, edge])
            # A taller symbol stone breaks the grove silhouette without entering the lane.
            x, z = side * (5.9 + .85 * flank), flank * (5.12 + .55 * side)
            shapes.post(x, z, [(-.06, .48), (.10, .48), (.25, .335), (1.48, .335),
                               (1.69, .248), (1.75, .145)], [slate, edge, slate, edge, shade])
            shapes.upright_glyph(amber, x, z - flank * .341, flank, .97, .38)
        for x in (11, 22):
            radius = 1.44 if x == 11 else 2.02
            for offset, width in ((0, .029), (.19, .019)):
                angles = [math.tau * i / 40 for i in range(41)]
                points = [(side * x + (radius + offset) * math.cos(a),
                           (radius + offset) * math.sin(a)) for a in angles]
                for i, (a, b) in enumerate(zip(points, points[1:])):
                    if i % 10 not in (0, 1):
                        shapes.stroke(brass, a, b, width, .044)

    for z in (-2.88, 2.88):
        shapes.stroke(shade, (-1.76, z), (1.76, z), .13, .210)
        shapes.stroke(brass, (-1.76, z), (1.76, z), .044, .214)
        for n in range(14):
            x = (n - 6.5) * .252
            shapes.stroke(edge, (x - .024, z), (x + .024, z), .037, .219)
    for z in (-2.53, 2.53):
        for x in (-1.42, -.71, .71, 1.42):
            shapes.stroke(ivory, (x - .10, z * .90), (x + .025, z * .85), .041, .211)
            shapes.stroke(ivory, (x + .025, z * .85), (x + .12, z * .90), .041, .211)
    for scale in (1.0, .51):
        triangle = [(x * scale, z * scale) for x, z in ((2.2 / 3, 0), (-1.1 / 3, .70), (-1.1 / 3, -.70))]
        for a, b in zip(triangle, triangle[1:] + triangle[:1]):
            shapes.stroke(ivory, a, b, .067, .214)

    rng = random.Random(85)
    add_shore_stones(document, binary, terrain, shapes, stone_layers, rng)
    clusters = ((-2.63, -5.85, 1.32), (2.90, -5.21, 1.50), (-2.67, 5.66, 1.41),
                (3.30, 5.36, 1.36), (-7.00, -4.57, 1.44), (7.82, 4.66, 1.39),
                (-3.42, 8.40, 1.24), (2.76, -8.33, 1.22),
                (-10.1, 4.62, .92), (10.45, -4.57, .94))
    for x, z, size in clusters:
        flank = math.copysign(1, z)
        for dx, dz, factor in ((0, .17, 1), (-.76, .28, .68), (.75, .41, .47),
                               (.34, -.47, .61), (-.51, -.42, .37), (-1.07, .71, .30)):
            r = size * factor
            shapes.rock(x + dx * size, z + flank * dz, r, r * .79,
                        r * rng.uniform(.82, 1.17), stone_layers, rng)

    name = "Causeway / bridge inlays and bank masonry"
    mesh = len(document["meshes"])
    document["meshes"].append({"name": name, "primitives": shapes.export(document, binary)})
    terrain.append(len(document["nodes"]))
    document["nodes"].append({"name": name, "mesh": mesh})


def add_causeway_surfaces(document, binary, terrain):
    center_bridge(document, terrain)
    paint_surfaces(document, binary, terrain)
    detail_masonry(document, binary, terrain)
