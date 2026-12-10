# SPDX-License-Identifier: MPL-2.0
"""Static, soft mist ribbons inside the native Shard Causeway ravine."""

import math
import struct
import zlib

from causeway_surfaces import add_accessor, linear_rgb, texture
from causeway_textures import byte, noise_grid, smooth


def mist_png():
    width, height = 192, 96
    billows = noise_grid(61, 8, 5)
    wisps = noise_grid(947, 19, 11)
    grain = noise_grid(251, 33, 21)
    rows = bytearray()
    for row in range(height):
        rows.append(0)
        v = row / (height - 1)
        for column in range(width):
            u = column / (width - 1)
            drift = .12 * math.sin(u * math.tau * 1.6) + .07 * math.sin(u * math.tau * 3.1)
            plume = (.61 * billows(u, v + drift) + .28 * wisps(u, v + drift)
                     + .11 * grain(u, v))
            across = abs(2 * v - 1 - drift)
            along = abs(2 * u - 1)
            mask = (1 - smooth(.12, .98, across)) * (1 - smooth(.46, .99, along))
            edge = smooth(0, .12, v) * (1 - smooth(.88, 1, v))
            alpha = byte(212 * mask * edge * smooth(.23, .74, plume))
            rows.extend((255, 255, 255, alpha))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    header = struct.pack(">2I5B", width, height, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows, 8)) + chunk(b"IEND", b""))


def mist_material(document, texture_index, name, color, opacity):
    materials = document["materials"]
    materials.append({
        "name": f"Causeway / {name}",
        "alphaMode": "BLEND",
        "doubleSided": True,
        "extensions": {"KHR_materials_unlit": {}},
        "pbrMetallicRoughness": {
            "baseColorFactor": [*linear_rgb(color), opacity],
            "baseColorTexture": {"index": texture_index},
            "metallicFactor": 0,
            "roughnessFactor": 1,
        },
    })
    return len(materials) - 1


def add_ribbon(document, binary, terrain, material_index, number, curve):
    x, y, z_start, z_end, half_width, phase = curve
    length_steps, width_steps = 12, 4
    positions, uv, indices = [], [], []
    for step in range(length_steps + 1):
        u = step / length_steps
        sweep = u * math.tau + phase
        bend = .43 * math.sin(sweep) + .11 * math.sin(sweep * 2.3)
        raised = .40 * math.cos(sweep * .84) + .14 * math.sin(sweep * 2)
        width = half_width * (.70 + .30 * math.sin(u * math.pi))
        for across in range(width_steps + 1):
            v = across / width_steps
            lateral = 2 * v - 1
            positions.append((
                x + bend + lateral * width,
                y + raised + .28 * (1 - lateral ** 2) + .19 * lateral * math.sin(sweep),
                z_start + u * (z_end - z_start) + .26 * lateral * math.cos(sweep),
            ))
            uv.append((u if number % 2 == 0 else 1 - u, v))
            if step < length_steps and across < width_steps:
                a = step * (width_steps + 1) + across
                b = a + 1
                c = a + width_steps + 1
                d = c + 1
                indices.extend((a, c, b, b, c, d))

    name = f"Causeway / ravine mist {number + 1}"
    mesh = len(document["meshes"])
    document["meshes"].append({
        "name": name,
        "primitives": [{
            "material": material_index,
            "attributes": {
                "POSITION": add_accessor(document, binary, positions, "VEC3"),
                "NORMAL": add_accessor(document, binary, [(0, 1, 0)] * len(positions), "VEC3"),
                "TEXCOORD_0": add_accessor(document, binary, uv, "VEC2"),
            },
            "indices": add_accessor(document, binary, indices, "SCALAR"),
        }],
    })
    terrain.append(len(document["nodes"]))
    document["nodes"].append({"name": name, "mesh": mesh})


def add_causeway_mist(document, binary, terrain):
    samplers = document.setdefault("samplers", [])
    sampler = len(samplers)
    samplers.append({"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071})
    texture_index = texture(document, binary, "Causeway / mist density", mist_png(), sampler)
    extensions = document.setdefault("extensionsUsed", [])
    if "KHR_materials_unlit" not in extensions:
        extensions.append("KHR_materials_unlit")
    upper = mist_material(document, texture_index, "cool slate mist", "91B3CB", .46)
    lower = mist_material(document, texture_index, "blue depth haze", "426F92", .40)

    # Stagger the pockets across the ravine and leave the arches clean.
    ribbons = (
        (upper, (-1.02, -4.25, -11.6, -3.6, 1.69, .20)),
        (upper, (1.00, -4.65, 3.3, 11.8, 1.65, 2.90)),
        (upper, (.98, -6.30, -9.6, -2.8, 1.44, 4.7)),
        (upper, (-1.00, -7.10, 2.8, 10.9, 1.69, 1.45)),
        (lower, (-.51, -9.65, -8.7, -.40, 2.24, 1.15)),
        (lower, (.55, -11.20, .15, 11.8, 2.30, 3.30)),
    )
    for number, (material_index, curve) in enumerate(ribbons):
        add_ribbon(document, binary, terrain, material_index, number, curve)
