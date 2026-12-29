import unittest

try:
    from . import generate_material_textures as materials
except ImportError:
    import generate_material_textures as materials


class MaterialTextureTests(unittest.TestCase):
    def test_material_maps_have_stable_runtime_dimensions(self):
        self.assertEqual(len(materials.tile("wine-velvet")), 128 * 128)
        self.assertEqual(len(materials.tile("linen-weave")), 128 * 128)
        self.assertEqual(len(materials.maple()), 64 * 96)

    def test_material_maps_are_deterministic(self):
        self.assertEqual(materials.tile("wine-velvet"), materials.tile("wine-velvet"))
        self.assertEqual(materials.tile("linen-weave"), materials.tile("linen-weave"))
        self.assertEqual(materials.maple(), materials.maple())
        for path, expected in materials.outputs().items():
            self.assertEqual(path.read_bytes(), expected, path.name)

    def test_tile_edges_join_without_a_visible_seam(self):
        for name in ("wine-velvet", "linen-weave"):
            data = materials.tile(name)
            for y in range(materials.TILE_SIDE):
                self.assertLessEqual(
                    abs(
                        data[y * materials.TILE_SIDE]
                        - data[y * materials.TILE_SIDE + materials.TILE_SIDE - 1]
                    ),
                    18,
                )
            for x in range(materials.TILE_SIDE):
                self.assertLessEqual(
                    abs(data[x] - data[(materials.TILE_SIDE - 1) * materials.TILE_SIDE + x]),
                    18,
                )


if __name__ == "__main__":
    unittest.main()
