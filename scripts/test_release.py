import unittest

from publish_release import older_tags
from release_version import choose_version, parse_tag


class ReleaseTests(unittest.TestCase):
    def test_versions(self):
        self.assertEqual(choose_version((0, 1, 0), None, []), (0, 1, 0))
        self.assertEqual(choose_version((0, 1, 0), (1, 2, 3), ["fix: bug"]), (1, 2, 4))
        self.assertEqual(choose_version((0, 1, 0), (1, 2, 3), ["feat(ui): menu"]), (1, 3, 0))
        self.assertEqual(choose_version((0, 1, 0), (1, 2, 3), ["feat!: change"]), (2, 0, 0))
        self.assertEqual(choose_version((0, 1, 0), (1, 2, 3), [], "minor"), (1, 3, 0))

    def test_cleanup(self):
        self.assertEqual(older_tags(["v1.9.9", "v2.0.0", "v2.1.0", "demo", "v1.0.0-beta", "v1.9.9"],
                                    "v2.0.0"), ["v1.9.9"])
        self.assertIsNone(parse_tag("release-v1.0.0"))
        with self.assertRaises(ValueError):
            older_tags([], "invalid")


if __name__ == "__main__":
    unittest.main()
