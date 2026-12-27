"""Build the small level-picker previews from the checked-in campaign."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAMES = ["bloom", "leaf", "star", "butterfly", "harbor", "lantern",
         "koi", "garden", "moonrise", "mushroom", "sailfish", "orchid"]


def previews():
    result = []
    for name in NAMES:
        level = json.loads((ROOT / "assets/levels" / (name+".json")).read_text())
        sums = [[0,0,0,0] for _ in range(64)]
        for stitch in level["stitches"]:
            x,y = (min(7, int(v*8)) for v in stitch["position"])
            color = level["palette"][stitch["color"]]
            row = sums[y*8+x]
            for k, shift in enumerate((16,8,0)): row[k] += (color >> shift) & 255
            row[3] += 1
        colors = [sum((row[k]//row[3]) << shift for k,shift in enumerate((16,8,0)))
                  if row[3] else 0 for row in sums]
        result.append({"colors":colors, "spools":len(level["rack"])+sum(map(len,level.get("queues",[])))})
    return result


if __name__ == "__main__":
    (ROOT / "assets/level-previews.json").write_text(
        json.dumps(previews(), separators=(",",":"))+"\n", encoding="utf-8")
