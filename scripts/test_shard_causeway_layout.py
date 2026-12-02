#!/usr/bin/env python3
"""Check that the shipped Shard Causeway art shares the gameplay axis."""

from pathlib import Path
import runpy
import unittest

ROOT = Path(__file__).resolve().parents[1]
read_glb = runpy.run_path(str(ROOT / "prototypes/low-poly/export_vrm.py"))["read_glb"]


class ShardCausewayLayoutTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.asset, _ = read_glb(ROOT / "client/src/verdant3d/aram.glb")
        nodes = cls.asset["nodes"]
        cls.board = nodes[cls.asset["scenes"][0]["nodes"][0]]
        cls.pieces = [nodes[i] for i in cls.board["children"]]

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

    def test_bridge_is_centered_on_both_axes(self):
        for name, count in (("Bridge apron", 1), ("Bridge stone", 5), ("Bridge curb", 2)):
            with self.subTest(piece=name):
                parts = [part for part in self.pieces if part["name"].split(".", 1)[0] == name]
                self.assertEqual(len(parts), count)
                for axis in (0, 2):
                    extents = [self.mesh_bounds(part, axis) for part in parts]
                    self.assertAlmostEqual(min(low for low, _ in extents) + max(high for _, high in extents),
                                           0.0, places=6)


if __name__ == "__main__":
    unittest.main()
