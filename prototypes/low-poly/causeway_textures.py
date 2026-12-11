# SPDX-License-Identifier: MPL-2.0
"""Bake the native causeway's stylized base color, normal and surface maps."""

import math
import random
import struct
import zlib


LANE_HALF_LENGTH = 24.2
LANE_HALF_WIDTH = 3.20
BRIDGE_HALF_DECK = 4.42


def smooth(low, high, value):
    frac = min(1.0, max(0.0, (value - low) / (high - low)))
    return frac * frac * (3 - 2 * frac)


def mix(a, b, weight):
    return a + (b - a) * weight


def noise_grid(seed, width, height=None):
    height = height or width
    rng = random.Random(seed)
    values = [[rng.random() for _ in range(width)] for _ in range(height)]

    def sample(u, v):
        x, y = u * width, v * height
        i, j = math.floor(x), math.floor(y)
        a, b = smooth(0, 1, x - i), smooth(0, 1, y - j)
        low, high = values[j % height], values[(j + 1) % height]
        left, right = i % width, (i + 1) % width
        return mix(mix(low[left], low[right], a), mix(high[left], high[right], a), b)

    return sample


def make_grass():
    clumps = noise_grid(396, 8)
    loam = noise_grid(76, 13)
    blades = noise_grid(10, 117, 71)

    def sample(u, v):
        broad = clumps(u, v)
        blade = blades(u, v)
        patches = smooth(.48, .77, .64 * broad + .36 * loam(u, v))
        lit = (36 + 37 * broad + 9 * blade,
               58 + 50 * broad + 12 * blade,
               27 + 16 * broad + 9 * blade)
        soil = (76 + 14 * blade, 65 + 12 * blade, 43 + 9 * blade)
        color = tuple(mix(a, b, patches * .25) for a, b in zip(lit, soil))
        return color, .004 * blade, 244, 240

    return sample


def make_stone():
    columns, rows = 110, 16
    rng = random.Random(99)
    stones = [[(rng.uniform(.18, .82), rng.uniform(.20, .80), rng.random())
               for _ in range(columns)] for _ in range(rows)]
    weather = noise_grid(342, 56, 12)
    detail = noise_grid(28, 237, 52)
    large = noise_grid(90, 14, 5)

    def sample(u, v):
        macros = large(u, v)
        weathering, fine = weather(u, v), detail(u, v)
        x = u * columns + .24 * weathering + .10 * fine
        y = v * rows + .22 * weathering - .10 * fine
        i, j = math.floor(x), math.floor(y)
        first = second = math.inf
        tint = .0
        for row in range(j - 1, j + 2):
            for column in range(i - 1, i + 2):
                a, b, tone = stones[row % rows][column % columns]
                distance = (x - column - a) ** 2 + (y - row - b) ** 2
                if distance < first:
                    first, second, tint = distance, first, tone
                elif distance < second:
                    second = distance

        joint = smooth(.008, .099, (second - first) * .65)
        x = (u * 2 - 1) * LANE_HALF_LENGTH
        z = (v * 2 - 1) * LANE_HALF_WIDTH
        plaza = max(1 - smooth(2.95, 3.75, math.hypot(abs(x) - 11, z * .82)),
                    1 - smooth(2.95, 3.85, math.hypot(abs(x) - 22, z * .73)))
        verge = smooth(2.69, 3.11, abs(z))
        tone = 14 * macros + 9 * weathering + 13 * tint + 15 * fine
        lane = (158 + tone, 125 + tone, 96 + tone)
        slate = (75 + tone * .73, 77 + tone * .76, 84 + tone * .81)
        color = tuple(mix(a, b, plaza * .90) * (.87 + .13 * joint) * (1 - .12 * verge)
                      for a, b in zip(lane, slate))
        height = .010 * joint + .004 * tint * joint + .004 * fine + .009 * weathering
        roughness = 191 + 43 * fine + 18 * (1 - joint)
        return color, height, roughness, 208 + 46 * joint

    return sample


def make_wood():
    warp = noise_grid(17, 5, 6)
    wear = noise_grid(487, 21, 13)
    fiber = noise_grid(127, 169, 21)
    knots = ((.22, .21, .047), (.524, .74, .032), (.814, .41, .048))
    plank_tints = (.88, 1.04, .94, .97, 1.09, .90, 1.15, 1.01)

    def sample(u, v):
        slow, worn, pores = warp(u, v), wear(u, v), fiber(u, v)
        lateral = u + .006 * slow + .005 * math.sin(v * math.tau)
        knot = 0
        for x, y, size in knots:
            d = math.hypot((u - x), (v - y) * .62)
            knot += 1 - smooth(.17, 1.12, d / size)
            lateral += (u - x) * .45 * max(0.0, 1 - d / (size * 1.85))
        fiber_line = (.5 + .5 * math.sin(lateral * math.tau * 155 + 2 * slow)) ** 6
        thin_seam = smooth(.009, .033, abs(u * 16 - round(u * 16)))
        seam = thin_seam * (.87 + .13 * smooth(.0, .45, abs(v - .5) + slow * .65))
        shade = (6 * slow + 19 * worn + 13 * pores - 16 * fiber_line - 21 * knot
                 - 28 * (1 - seam))
        tint = plank_tints[int(u * 16) % len(plank_tints)]
        color = tuple((c + shade) * tint for c in (84, 73, 64))
        height = .009 * pores + .013 * seam + .004 * worn - .006 * knot - .003 * fiber_line
        return color, height, 164 + 58 * pores + 22 * (1 - seam), 184 + 71 * seam

    return sample


def png(width, height, pixels):
    def chunk(tag, payload):
        return (struct.pack(">I", len(payload)) + tag + payload
                + struct.pack(">I", zlib.crc32(tag + payload)))

    rows = bytearray()
    stride = width * 3
    for start in range(0, len(pixels), stride):
        # Sub filtering preserves narrow cracks without needlessly inflating the GLB.
        row = pixels[start:start + stride]
        rows.append(1)
        rows.extend(row[:3])
        rows.extend((a - b) % 256 for a, b in zip(row[3:], row))
    header = struct.pack(">2I5B", width, height, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows, 8)) + chunk(b"IEND", b""))


def byte(value):
    return max(0, min(255, round(value)))


def surface_maps(style):
    width, height, author = {
        "grass": (384, 384, make_grass),
        "stone": (1536, 256, make_stone),
        "bridge": (384, 512, make_wood),
    }[style]
    sample = author()
    albedo, surface, heights = bytearray(), bytearray(), []
    for y in range(height):
        for x in range(width):
            color, height_value, roughness, occlusion = sample((x + .5) / width, (y + .5) / height)
            albedo.extend(map(byte, color))
            heights.append(height_value)
            surface.extend((byte(occlusion), byte(roughness), 0))

    result = {"albedo": png(width, height, albedo)}
    if style == "grass":
        return result

    normal = bytearray()
    # The heights above are authored in world units. Gradients here use the
    # actual surface dimensions after the board's 2.5x horizontal scale.
    meters_u, meters_v = {
        "stone": (2 * LANE_HALF_LENGTH * 2.5, 2 * LANE_HALF_WIDTH * 2.5),
        "bridge": (6.88 * 2.5, 2 * BRIDGE_HALF_DECK * 2.5),
    }[style]
    tangent_u, tangent_v = width / (2 * meters_u), height / (2 * meters_v)
    for y in range(height):
        for x in range(width):
            left, right = max(x - 1, 0), min(x + 1, width - 1)
            top, bottom = max(y - 1, 0), min(y + 1, height - 1)
            dx = (heights[y * width + right] - heights[y * width + left]) * tangent_u
            dy = (heights[bottom * width + x] - heights[top * width + x]) * tangent_v
            length = math.sqrt(dx * dx + dy * dy + 1)
            normal.extend(byte(127.5 * (1 + n / length)) for n in (-dx, -dy, 1))
    result["normal"] = png(width, height, normal)
    result["surface"] = png(width, height, surface)
    return result
