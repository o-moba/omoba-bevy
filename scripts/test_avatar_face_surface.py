import struct
import unittest
from pathlib import Path

from validate_avatar_assets import load_glb_json
from validate_avatar_face import validate_portrait_surface


AVATARS = Path(__file__).resolve().parents[1] / "client/assets/avatars"


class PortraitSurfaceTests(unittest.TestCase):
    def test_shipped_portraits_support_the_in_game_image_swap(self):
        for model in sorted(AVATARS.glob("set01-*.glb")):
            with self.subTest(model=model.name):
                validate_portrait_surface(*load_glb_json(model))

    def test_inward_bow_is_rejected(self):
        document, data = load_glb_json(AVATARS / "set01-warrior.glb")
        material = next(i for i, mat in enumerate(document["materials"]) if mat["name"] == "OMOBA_Face")
        face = next(p for mesh in document["meshes"] for p in mesh["primitives"] if p["material"] == material)
        position = document["accessors"][face["attributes"]["POSITION"]]
        view = document["bufferViews"][position["bufferView"]]
        binary = bytearray(data)
        for i in range(position["count"]):
            z = view.get("byteOffset", 0) + position.get("byteOffset", 0) + i * view.get("byteStride", 12) + 8
            struct.pack_into("<f", binary, z, -struct.unpack_from("<f", binary, z)[0])
        with self.assertRaisesRegex(ValueError, "bow outward"):
            validate_portrait_surface(document, binary)
