# SPDX-License-Identifier: MPL-2.0
"""Model the Shard Causeway crossing in the native board's X/Y/Z space."""

import math

from causeway_surfaces import Masonry, material, put_masonry
from causeway_textures import BRIDGE_HALF_DECK, LANE_HALF_LENGTH, LANE_HALF_WIDTH


BRIDGE_END = 4.82
DECK_HEIGHT = .205
APPROACH_HEIGHT = .035
DECK_WIDTH = 3.44
PIERS = (-3.87, -1.29, 1.29, 3.87)


def block(shapes, finishes, x0, x1, bottom, top, z0, z1, bevel=.036):
    """A rectangular ashlar with real bevels around its bed and top."""
    bevel = min(bevel, (x1 - x0) * .22, (z1 - z0) * .22, (top - bottom) * .28)
    rings = []
    levels = ((bottom, bevel), (bottom + bevel, 0), (top - bevel, 0), (top, bevel))
    if not bevel:
        levels = ((bottom, 0), (top, 0))
    for height, inset in levels:
        rings.append([(x0 + inset, height, z0 + inset), (x1 - inset, height, z0 + inset),
                      (x1 - inset, height, z1 - inset), (x0 + inset, height, z1 - inset)])
    shapes.rings(finishes, rings)


def prism(shapes, face_material, side_material, profile, near, far):
    """Extrude a convex counterclockwise X/Y masonry profile across Z."""
    front = [(x, y, far) for x, y in profile]
    back = [(x, y, near) for x, y in profile]
    shapes.faces[face_material].extend((front, back[::-1]))
    for i in range(len(front)):
        j = (i + 1) % len(front)
        shapes.faces[side_material].append((front[i], back[i], back[j], front[j]))


def road(shapes, painted_stone):
    for side in (-1, 1):
        # The approaches start on land. Only the bridge crosses the gap.
        corners = [(BRIDGE_END, -LANE_HALF_WIDTH), (23.82, -LANE_HALF_WIDTH),
                   (LANE_HALF_LENGTH, -2.75), (LANE_HALF_LENGTH, 2.75),
                   (23.82, LANE_HALF_WIDTH), (BRIDGE_END, LANE_HALF_WIDTH)]
        top = [(x * side, APPROACH_HEIGHT, z) for x, z in corners]
        shapes.faces[painted_stone].append(top[::-1] if side > 0 else top)


def span(shapes, colors):
    stone, trim, recess = (colors[name] for name in ("stone", "edge", "joint"))
    for x in PIERS:
        block(shapes, (recess, stone, trim), x - .24, x + .24, -10.4, -.22, -3.42, 3.42)
        for side in (-1, 1):
            z = side * 3.42
            for low, high, half, depth in ((-8.2, -4.65, .21, .20), (-4.70, -4.42, .28, .37),
                                            (-4.42, -1.02, .25, .32), (-1.05, -.78, .31, .39),
                                            (-.77, -.21, .29, .33), (-.27, .17, .34, .28)):
                block(shapes, (recess, stone, trim), x - half, x + half,
                      low, high, z - depth, z + depth)

    for left, right in zip(PIERS, PIERS[1:]):
        center = (left + right) / 2
        spring = -4.52
        intrados = 3.00
        rim = 3.92

        def point(angle, radius, rise):
            return center + radius * math.cos(angle), spring + rise * math.sin(angle)

        for i in range(14):
            a, b = i * math.pi / 14, (i + 1) * math.pi / 14
            inner_a, inner_b = point(a, 1.09, intrados), point(b, 1.09, intrados)
            outer_a, outer_b = point(a, 1.29, rim), point(b, 1.29, rim)
            prism(shapes, stone, recess, [inner_a, outer_a, outer_b, inner_b], -3.42, 3.42)
            # Fill only the spandrel above the arch and articulate its outer face.
            cap = [outer_a, outer_b, (outer_b[0], -.17), (outer_a[0], -.17)]
            prism(shapes, recess, stone, cap[::-1], -3.40, 3.40)
            for flank in (-1, 1):
                za, zb = sorted((flank * 3.41, flank * 3.79))
                gap = .012
                key = i in (6, 7)
                arc = [point(a + gap, 1.08, intrados), point(a + gap, 1.28, rim + .12 * key),
                       point(b - gap, 1.28, rim + .12 * key), point(b - gap, 1.08, intrados)]
                finish = trim if key else colors["ashlar"][i % len(colors["ashlar"])]
                prism(shapes, finish, stone, arc, za, zb)
                gold = [point(a + gap, 1.10, intrados + .035), point(a + gap, 1.138, intrados + .22),
                        point(b - gap, 1.138, intrados + .22), point(b - gap, 1.10, intrados + .035)]
                za, zb = sorted((flank * 3.788, flank * 3.803))
                prism(shapes, colors["amber seam"], colors["bronze"], gold, za, zb)

        # Small overlaid stone courses sit behind the rim and frame each keystone.
        for flank in (-1, 1):
            for row, high in enumerate((-.44, -.67, -.90, -1.16, -1.43, -1.70, -2.00)):
                for direction in (-1, 1):
                    x0 = 1.33 * math.sqrt(1 - min(1.0, (high - .187 - spring) / rim) ** 2)
                    x0 += .018
                    stops = (x0, (x0 + 1.25) * .5 + .06 * (-1) ** row, 1.25)
                    for index, (a, b) in enumerate(zip(stops, stops[1:])):
                        if b - a < .10:
                            continue
                        ax, bx = sorted((center + direction * (a + .018), center + direction * (b - .014)))
                        za, zb = sorted((flank * 3.394, flank * 3.423))
                        finish = colors["ashlar"][(row + index + (direction > 0)) % 4]
                        block(shapes, (recess, finish, finish), ax, bx, high - .187, high, za, zb, .013)

    block(shapes, (recess, stone, trim), -BRIDGE_HALF_DECK, BRIDGE_HALF_DECK, -.28, DECK_HEIGHT - .009,
          -DECK_WIDTH, DECK_WIDTH)


def lantern(shapes, colors, x, z):
    stone, edge, joint = (colors[name] for name in ("stone", "edge", "joint"))
    for low, high, radius in ((.19, .46, .276), (.46, .59, .235), (.59, .70, .190),
                              (.70, .82, .209), (1.66, 1.74, .204), (1.74, 1.88, .252),
                              (1.88, 1.99, .206), (1.99, 2.06, .122)):
        block(shapes, (joint, stone, edge), x - radius, x + radius, low, high,
              z - radius, z + radius, .048)
    for dx in (-.149, .149):
        for dz in (-.149, .149):
            block(shapes, (joint, colors["bronze"], edge), x + dx - .028, x + dx + .028, .82, 1.70,
                  z + dz - .028, z + dz + .028, .016)
    block(shapes, (colors["glass"], colors["glass"], colors["glass"]), x - .120, x + .120,
          .855, 1.61, z - .120, z + .120, .018)
    for direction in (-1, 1):
        gx, gz = x + direction * .121, z + direction * .121
        block(shapes, (colors["flame"],) * 3, gx - .012, gx + .012, .91, 1.55, z - .026, z + .026)
        block(shapes, (colors["flame"],) * 3, x - .026, x + .026, .91, 1.55, gz - .012, gz + .012)


def balustrades(shapes, colors):
    dark, stone, edge = (colors[name] for name in ("joint", "stone", "edge"))
    for side in (-1, 1):
        rail = side * 3.49
        block(shapes, (dark, stone, edge), -4.60, 4.60, -.16, .34, rail - .191, rail + .191)
        for i in range(20):
            x = -4.56 + i * .48
            block(shapes, (dark, colors["ashlar"][i % 4], edge), x, x + .458, -.04, .12,
                  rail - .197, rail + .197, .024)
        for x in PIERS:
            lantern(shapes, colors, x, rail)
        for left, right in zip(PIERS, PIERS[1:]):
            x0, x1 = left + .21, right - .21
            block(shapes, (dark, stone, edge), x0, x1, .64, .76, rail - .156, rail + .156)
            block(shapes, (dark, stone, edge), x0, x1, .274, .372, rail - .159, rail + .159)
            for i in range(1, 6):
                x = left + i * (right - left) / 6
                block(shapes, (dark, stone, edge), x - .047, x + .047, .35, .66, rail - .087, rail + .087)
            for i in (1, 4):
                x = left + i * (right - left) / 6
                glow = colors["amber seam"]
                z = rail - side * .193
                block(shapes, (glow,) * 3, x - .103, x + .103, .303, .337, z - .018, z + .018)
        for x in (-4.50, 4.50):
            block(shapes, (dark, stone, edge), x - .16, x + .16, .11, .423, rail - .22, rail + .22)
    # Jewel-toned cloth on each elevation, visible from either team camera.
    for side in (-1, 1):
        for x in (-1.29, 1.29):
            z = side * 3.90
            cloth = [(-.218, -.19), (-.209, -1.54), (0, -1.89), (.21, -1.54), (.218, -.19)]
            prism(shapes, colors["cloth"], colors["cloth shade"], [(x + a, b) for a, b in cloth],
                  z - .019, z + .019)
            block(shapes, (dark, colors["bronze"], edge), x - .255, x + .255, -.216, -.151,
                  z - .059, z + .059)
            for direction in (-1, 1):
                zz = z + direction * .021
                shapes.upright_glyph(colors["inlay"], x, zz, direction, -1.35, .260)
                for a, b in zip(cloth[1:-1], cloth[2:]):
                    dx, dy = b[0] - a[0], b[1] - a[1]
                    nx, ny = -.017 * dy, .017 * dx
                    face = [(x + a[0] + nx, a[1] + ny, zz), (x + a[0] - nx, a[1] - ny, zz),
                            (x + b[0] - nx, b[1] - ny, zz), (x + b[0] + nx, b[1] + ny, zz)]
                    shapes.faces[colors["inlay"]].append(face if direction > 0 else face[::-1])


def deck_strip(shapes, finish, side, x0, x1, z0, z1):
    face = [(side * x0, DECK_HEIGHT, z0[1]), (side * x1, DECK_HEIGHT, z1[1]),
            (side * x1, DECK_HEIGHT, z1[0]), (side * x0, DECK_HEIGHT, z0[0])]
    shapes.faces[finish].append(face if side > 0 else face[::-1])


def floor(shapes, colors, wood, paved):
    stone = colors["stone"]
    for side in (-1, 1):
        # Ramps rise from the paths to the deck over one world unit.
        a, b = side * BRIDGE_HALF_DECK, side * BRIDGE_END
        prism(shapes, stone, paved,
              [(min(a, b), -.20), (max(a, b), -.20),
               (max(a, b), APPROACH_HEIGHT if side > 0 else DECK_HEIGHT),
               (min(a, b), DECK_HEIGHT if side > 0 else APPROACH_HEIGHT)],
              -DECK_WIDTH, DECK_WIDTH)
    tongue = [(2.01, .91), (2.67, 1.75), (3.47, 1.86), (4.18, 3.20),
              (BRIDGE_HALF_DECK, 3.20)]
    tip_x, tip_z = tongue[0]
    deck_strip(shapes, wood, 1, -tip_x, tip_x, (-DECK_WIDTH, DECK_WIDTH), (-DECK_WIDTH, DECK_WIDTH))

    gold, bright = colors["inlay"], colors["medallion"]
    y = DECK_HEIGHT + .004
    for side in (-1, 1):
        # Timber and stone share edges exactly at deck height.
        for (x0, z0), (x1, z1) in zip(tongue, tongue[1:]):
            deck_strip(shapes, paved, side, x0, x1, (-z0, z0), (-z1, z1))
            deck_strip(shapes, wood, side, x0, x1, (-DECK_WIDTH, -z0), (-DECK_WIDTH, -z1))
            deck_strip(shapes, wood, side, x0, x1, (z0, DECK_WIDTH), (z1, DECK_WIDTH))
        for flank in (-1, 1):
            border = [(x * side, z * flank) for x, z in tongue]
            for a, b in zip(border, border[1:]):
                shapes.stroke(gold, a, b, .044, y + .004)
        shapes.stroke(gold, (side * tip_x, tip_z), (side * tip_x, -tip_z), .044, y + .004)
    for side in (-1, 1):
        for inset, width in ((0, .042), (.11, .021)):
            outline = [(-3.64, 2.72), (-3.20, 2.40), (-1.88, 2.40),
                       (-1.35, 2.69), (1.35, 2.69), (1.88, 2.40), (3.20, 2.40), (3.64, 2.72)]
            points = [(x, side * (z - inset)) for x, z in outline]
            for a, b in zip(points, points[1:]):
                shapes.stroke(gold, a, b, width, y)
        for direction in (-1, 1):
            for n in range(4):
                x = direction * (2.08 + n * .29)
                z = side * (3.03 - .021 * n)
                shapes.stroke(bright, (x - .07, z), (x + .07, z), .027, y)

    for radius, width, solid in ((1.30, .036, True), (1.52, .025, False)):
        points = [(radius * math.cos(i * math.tau / 56), radius * math.sin(i * math.tau / 56))
                  for i in range(57)]
        for i, (a, b) in enumerate(zip(points, points[1:])):
            if solid or i % 14 not in (0, 1, 12, 13):
                shapes.stroke(gold, a, b, width, y)
    for scale in (1, .61):
        points = [(x * scale, z * scale) for x, z in ((.80, 0), (-.48, .69), (-.48, -.69))]
        for a, b in zip(points, points[1:] + points[:1]):
            shapes.stroke(bright, a, b, .068 if scale == 1 else .043, y + .002)
    for i in range(4):
        angle = i * math.pi / 2
        dx, dz = math.cos(angle), math.sin(angle)
        shapes.stroke(gold, (dx * 1.23, dz * 1.23), (dx * 1.64, dz * 1.64), .040, y + .002)


def add_causeway_bridge(document, binary, terrain):
    nodes = document["nodes"]
    removed = ("Ivory lane.", "Bridge apron.", "Bridge stone.", "Bridge curb.", "Crossing mark.")
    terrain[:] = [i for i in terrain if not nodes[i]["name"].startswith(removed)]
    finishes = {
        "stone": ("dressed stone", "82766C", None, 1),
        "edge": ("cut limestone", "B0A294", None, 1),
        "joint": ("recessed mortar", "47454D", None, 1),
        "bronze": ("aged bronze", "4E3B34", None, 1),
        "glass": ("lantern glass", "FFA548", "FF9E3D", 2.4),
        "flame": ("lantern core", "FFD38E", "FFF0C1", 3.9),
        "amber seam": ("arch lighting", "E9A352", "FFD080", 2.15),
        "inlay": ("brass filigree", "D6AB67", "96602F", .65),
        "medallion": ("medallion gold", "F3CA8B", "E4AA62", 1.08),
        "cloth": ("oxblood pennants", "7B333E", None, 1),
        "cloth shade": ("pennant backing", "44202C", None, 1),
    }
    colors = {key: material(document, f"Causeway / {name}", color, emission, brightness=power)
              for key, (name, color, emission, power) in finishes.items()}
    colors["ashlar"] = [material(document, f"Causeway / ashlar {i + 1}", color)
                        for i, color in enumerate(("776B68", "8A7970", "716765", "948178"))]
    stone, = (i for i, entry in enumerate(document["materials"]) if entry["name"] == "Ivory path")
    wood = material(document, "Bridge deck", "FFFFFF")
    for name, generate, args in (
        ("approach paving", road, (stone,)),
        ("three-arch masonry", span, (colors,)),
        ("parapets, lanterns and pennants", balustrades, (colors,)),
        ("timber deck and bronze inlay", floor, (colors, wood, stone)),
    ):
        shapes = Masonry()
        generate(shapes, *args)
        put_masonry(document, binary, terrain, f"Causeway / {name}", shapes)
