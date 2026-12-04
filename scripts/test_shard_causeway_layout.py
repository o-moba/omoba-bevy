#!/usr/bin/env python3
"""Check that the shipped Shard Causeway art shares the gameplay axis."""

from pathlib import Path
import runpy
import struct
import unittest

ROOT = Path(__file__).resolve().parents[1]
read_glb = runpy.run_path(str(ROOT / "prototypes/low-poly/export_vrm.py"))["read_glb"]


class ShardCausewayLayoutTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.asset, cls.binary = read_glb(ROOT / "client/src/verdant3d/aram.glb")
        nodes = cls.asset["nodes"]
        cls.board = nodes[cls.asset["scenes"][0]["nodes"][0]]
        cls.pieces = [nodes[i] for i in cls.board["children"]]
        cls.by_name = {part["name"]: part for part in cls.pieces}

    def mesh_bounds(self, part, axis):
        attrs = self.asset["accessors"]
        mesh = self.asset["meshes"][part["mesh"]]
        positions = [attrs[primitive["attributes"]["POSITION"]] for primitive in mesh["primitives"]]
        shift = part.get("translation", [0, 0, 0])[axis]
        return min(a["min"][axis] for a in positions) + shift, max(a["max"][axis] for a in positions) + shift

    def test_masonry_centers_are_equally_spaced_on_the_midline(self):
        platform_names = ("Green Nexus platform", "Green Tower platform", "Blue Tower platform", "Blue Nexus platform")
        centers = []
        for name in platform_names:
            platform, = (node for node in self.pieces if node["name"] == name)
            footprint, = (self.asset["nodes"][i] for i in platform["children"])
            coordinates = []
            for axis in (0, 2):
                center = sum(self.mesh_bounds(footprint, axis)) / 2
                board_coordinate = center * platform["scale"][axis] + platform["translation"][axis]
                coordinates.append(board_coordinate * self.board["scale"][axis] + self.board["translation"][axis])
            self.assertAlmostEqual(coordinates[1], 0.0, places=5)
            centers.append(coordinates[0])
        centers.insert(2, 0.0)
        for left, right in zip(centers, centers[1:]):
            self.assertAlmostEqual(right - left, 27.5, places=5)

    def vectors(self, accessor, fmt):
        descriptor = self.asset["accessors"][accessor]
        view = self.asset["bufferViews"][descriptor["bufferView"]]
        offset = view.get("byteOffset", 0) + descriptor.get("byteOffset", 0)
        stride = view.get("byteStride", struct.calcsize(fmt))
        return [struct.unpack_from(fmt, self.binary, offset + i * stride) for i in range(descriptor["count"])]

    def triangles(self, name):
        part = self.by_name[f"Causeway / {name}"]
        for primitive in self.asset["meshes"][part["mesh"]]["primitives"]:
            points = self.vectors(primitive["attributes"]["POSITION"], "<3f")
            indices = self.vectors(primitive["indices"], "<I")
            for index in range(0, len(indices), 3):
                yield tuple(points[i] for (i,) in indices[index:index + 3])

    @staticmethod
    def overlaps(triangle, axes, point):
        coordinates = [(vertex[axes[0]], vertex[axes[1]]) for vertex in triangle]
        area = sum(ax * by - bx * ay for (ax, ay), (bx, by) in
                   zip(coordinates, coordinates[1:] + coordinates[:1]))
        if abs(area) < 1e-8:
            return False
        distances = [(bx - ax) * (point[1] - ay) - (by - ay) * (point[0] - ax)
                     for (ax, ay), (bx, by) in zip(coordinates, coordinates[1:] + coordinates[:1])]
        return (max(distances) > 1e-5 and min(distances) >= -1e-5
                or min(distances) < -1e-5 and max(distances) <= 1e-5)

    def test_bridge_centers_and_deck_joins_both_paths(self):
        deck = self.by_name["Causeway / timber deck and bronze inlay"]
        for axis in (0, 2):
            self.assertAlmostEqual(sum(self.mesh_bounds(deck, axis)), 0.0, places=6)

        # The longest visual ramp and the authoritative walkable half-width
        # are expressed in board units here. Layout scales X and Z by 2.5.
        approaches = tuple(self.triangles("approach paving"))
        floor = tuple(self.triangles("timber deck and bronze inlay"))
        for side in (-1, 1):
            for z in (-3.199, 0.1, 3.199):
                with self.subTest(side=side, z=z):
                    for x in (4.01, 4.78, 4.82):
                        self.assertTrue(any(self.overlaps(t, (0, 2), (side * x, z)) for t in floor))
                    for x in (4.82, 5.07, 22.61):
                        self.assertTrue(any(self.overlaps(t, (0, 2), (side * x, z)) for t in approaches))
        heights = self.mesh_bounds(deck, 1)
        self.assertLessEqual(heights[0], 0.035)
        self.assertAlmostEqual(heights[1], .213, places=5)

    def test_full_depth_gap_and_three_open_arches(self):
        # Trace a line from either elevation into each arch opening. At the
        # neighboring pier the same line must hit masonry.
        arches = tuple(self.triangles("three-arch masonry"))
        for x in (-2.58, 0.0, 2.58):
            self.assertFalse(any(self.overlaps(t, (0, 1), (x, -2.25)) for t in arches), x)
        for x in (-3.87, -1.29, 1.29, 3.87):
            self.assertTrue(any(self.overlaps(t, (0, 1), (x, -2.25)) for t in arches), x)

        cliff = self.by_name["Causeway / stratified cliffs"]
        self.assertLess(self.mesh_bounds(cliff, 1)[0], -14.0)
        self.assertFalse(any(name.startswith(("Mint river", "Water glint", "Clipped earth board"))
                             for name in self.by_name))
        meadow = tuple(self.triangles("split meadow tops"))
        for z in (-8.1, -4.9, 0.02, 4.2, 9.4):
            self.assertFalse(any(self.overlaps(t, (0, 2), (0, z)) for t in meadow), z)
            for x in (-6.2, 6.2):
                self.assertTrue(any(self.overlaps(t, (0, 2), (x, z)) for t in meadow), (x, z))


if __name__ == "__main__":
    unittest.main()
