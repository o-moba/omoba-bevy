"""Geometry and skinning checks for the shipped Crimson Warrior."""
import unittest
from collections import defaultdict
from pathlib import Path

from validate_avatar_assets import load_glb_json
from validate_avatar_face import accessor


MODEL = Path(__file__).resolve().parents[1] / "client/assets/avatars/set01-warrior.glb"
FLOAT = {5126: "f"}
UNSIGNED = {5121: "B", 5123: "H", 5125: "I"}


def primitives(document, data):
    for mesh in document["meshes"]:
        for number, primitive in enumerate(mesh["primitives"]):
            attrs = primitive["attributes"]
            positions = accessor(document, data, attrs["POSITION"], "VEC3", FLOAT)
            # Weld normal, UV and material splits at micrometre precision.
            points = [tuple(round(x * 1_000_000) for x in p) for p in positions]
            indices = accessor(document, data, primitive["indices"], "SCALAR", UNSIGNED)
            parts = [p for p in mesh["extras"]["parts"] if p["primitive"] == number]
            yield primitive, points, [i for i, in indices], parts


class WarriorMeshTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.document, cls.data = load_glb_json(MODEL)

    def test_closed_oriented_surfaces(self):
        faces = set()
        fans = defaultdict(dict)
        volume = defaultdict(int)
        for primitive, points, indices, _ in primitives(self.document, self.data):
            self.assertEqual(primitive.get("mode", 4), 4)
            self.assertEqual(len(indices) % 3, 0)
            for i in range(0, len(indices), 3):
                a, b, c = (points[j] for j in indices[i:i + 3])
                face = tuple(sorted((a, b, c)))
                self.assertNotIn(face, faces, f"Duplicate triangle {face}")
                faces.add(face)
                x, y, z = (b[k] - a[k] for k in range(3))
                u, v, w = (c[k] - a[k] for k in range(3))
                cross = (y * w - z * v, z * u - x * w, x * v - y * u)
                self.assertTrue(any(cross), f"Zero area {face}")
                # Six times the signed volume from this triangle to the origin.
                volume[a] += sum(x * y for x, y in zip(a, cross))
                for start, end, opposite in ((a, b, c), (b, c, a), (c, a, b)):
                    self.assertNotIn(end, fans[start], f"Repeated directed edge {start} → {end}")
                    fans[start][end] = opposite

        self.assertTrue(faces)
        for point, fan in fans.items():
            for neighbor in fan:
                self.assertIn(point, fans[neighbor], f"Open edge {point} → {neighbor}")
            # A single cycle excludes shells pinched together at just one vertex.
            first = current = next(iter(fan))
            visited = set()
            while current not in visited:
                visited.add(current)
                current = fan[current]
            self.assertEqual(current, first)
            self.assertEqual(len(visited), len(fan), f"Disconnected fan at {point}")

        # Edge pairing alone would also accept a whole inside-out garment.
        unseen = set(fans)
        while unseen:
            root = unseen.pop()
            stack = [root]
            total = 0
            while stack:
                point = stack.pop()
                total += volume[point]
                for neighbor in fans[point]:
                    if neighbor in unseen:
                        unseen.remove(neighbor)
                        stack.append(neighbor)
            self.assertGreater(total, 0, f"Inverted shell at {root}")

    def test_skin_weights_and_cape_ownership(self):
        skin, = self.document["skins"]
        cape = set(skin["extras"]["omobaCapeV1"])
        self.assertEqual(len(cape), 12)
        used = set()
        bindings = {}
        for primitive, points, indices, parts in primitives(self.document, self.data):
            attrs = primitive["attributes"]
            joints = accessor(self.document, self.data, attrs["JOINTS_0"], "VEC4", UNSIGNED)
            weights = accessor(self.document, self.data, attrs["WEIGHTS_0"], "VEC4", FLOAT)
            self.assertEqual(len(joints), len(points))
            self.assertEqual(len(weights), len(points))
            helpers = []
            for point, js, ws in zip(points, joints, weights):
                self.assertAlmostEqual(sum(ws), 1.0, delta=1e-6)
                influence = defaultdict(float)
                for joint, weight in zip(js, ws):
                    self.assertGreaterEqual(weight, 0)
                    if weight:
                        self.assertLess(joint, len(skin["joints"]))
                        node = skin["joints"][joint]
                        self.assertTrue(0 <= node < len(self.document["nodes"]))
                        influence[node] += weight
                binding = {node: round(w, 6) for node, w in influence.items()}
                self.assertEqual(bindings.setdefault(point, binding), binding, f"Split seam at {point}")
                helpers.append(cape.intersection(binding))
            offset = 0
            for part in sorted(parts, key=lambda p: p["primitiveFirstIndex"]):
                self.assertEqual(part["primitiveFirstIndex"], offset)
                end = offset + part["indexCount"]
                active = {node for i in indices[offset:end] for node in helpers[i]}
                if active:
                    self.assertTrue(part["name"].startswith("Cape "), part["name"])
                    used.update(active)
                offset = end
            self.assertEqual(offset, len(indices))
        self.assertEqual(used, cape)


if __name__ == "__main__":
    unittest.main()
