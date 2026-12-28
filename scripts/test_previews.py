import json
import unittest

from prepare_previews import ROOT, SIZE, previews


class PreviewTests(unittest.TestCase):
    def test_bundled_previews_match_campaign(self):
        stored = json.loads((ROOT / "assets/level-previews.json").read_text())
        self.assertEqual(stored, previews())
        self.assertEqual(len(stored), 12)
        self.assertTrue(all(len(p["colors"]) == SIZE * SIZE and p["spools"] >= 64 for p in stored))


if __name__ == "__main__":
    unittest.main()
