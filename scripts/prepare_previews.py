"""Build the small level-picker previews from the checked-in campaign."""
import json
from pathlib import Path

SIZE = 48
ROOT = Path(__file__).resolve().parents[1]
NAMES = ["bloom", "leaf", "star", "butterfly", "harbor", "lantern",
         "koi", "garden", "moonrise", "mushroom", "sailfish", "orchid"]


def previews():
    result = []
    for name in NAMES:
        level = json.loads((ROOT / "assets/levels" / (name+".json")).read_text())
        side = round(1 / level["cell_size"])
        source = {}
        sums = [[0,0,0,0] for _ in range(SIZE * SIZE)]
        for stitch in level["stitches"]:
            x,y = (min(SIZE-1, int(v*SIZE)) for v in stitch["position"])
            color = level["palette"][stitch["color"]]
            sx, sy = (min(side-1, int(v*side)) for v in stitch["position"])
            source[(sx,sy)] = color
            row = sums[y*SIZE+x]
            for k, shift in enumerate((16,8,0)): row[k] += (color >> shift) & 255
            row[3] += 1
        colors = [sum((row[k]//row[3]) << shift for k,shift in enumerate((16,8,0)))
                  if row[3] else source.get((min(side-1, int((i%SIZE+0.5)*side/SIZE)),
                                             min(side-1, int((i//SIZE+0.5)*side/SIZE))), 0xF5EFE7)
                  for i,row in enumerate(sums)]
        result.append({"colors":colors, "spools":len(level["rack"])+sum(map(len,level.get("queues",[])))})
    return result


if __name__ == "__main__":
    (ROOT / "assets/level-previews.json").write_text(
        json.dumps(previews(), separators=(",",":"))+"\n", encoding="utf-8")
