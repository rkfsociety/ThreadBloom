"""Audit the immutable geometry, authored extraction order and palette separation."""
import json
import unittest
from collections import Counter
from pathlib import Path
import math

NAMES = ["bloom", "leaf", "star", "butterfly", "harbor", "lantern",
         "koi", "garden", "moonrise", "mushroom", "sailfish", "orchid"]

def oklab(rgb):
    r,g,b = [(v/255/12.92 if v/255 <= .04045 else ((v/255+.055)/1.055)**2.4)
             for v in ((rgb>>16)&255,(rgb>>8)&255,rgb&255)]
    l=(.4122214708*r+.5363325363*g+.0514459929*b)**(1/3)
    m=(.2119034982*r+.6806995451*g+.1073969566*b)**(1/3)
    s=(.0883024619*r+.2817188376*g+.6299787005*b)**(1/3)
    return (.2104542553*l+.793617785*m-.0040720468*s,
            1.9779984951*l-2.428592205*m+.4505937099*s,
            .0259040371*l+.7827717662*m-.808675766*s)


def palette_distance(palette):
    labs = list(map(oklab, palette))
    return min(math.dist(a,b) for i,a in enumerate(labs) for b in labs[i+1:])





class CampaignRevisionFive(unittest.TestCase):
    def test_all_witnesses(self):
        for name in NAMES:
            with self.subTest(name=name):
                current = json.loads(Path(f"assets/levels/{name}.json").read_text())
                old = json.loads(Path(f"assets/revision-4-levels/{name}.json").read_text())
                self.assertEqual(current["stitches"], old["stitches"])
                self.assertGreaterEqual(palette_distance(current["palette"]), .095)
                side = round(1 / current["cell_size"])
                cap = current["spool_capacity"]
                colors = [s["color"] for s in current["stitches"]]
                queues = [[head] + tail for head, tail in zip(current["rack"], current["queues"])]
                self.assertLessEqual(sum(len(q) > 1 for q in queues), 10)
                self.assertLessEqual(max(map(len, queues)), 10)
                self.assertEqual(Counter(colors), Counter({
                    color: count * cap for color, count in
                    Counter(c for q in queues for c in q).items()
                }))
                columns = [list(range(x, side * side, side)) for x in range(side)]
                slots = [None] * current["slots"]
                depths = [0] * len(queues)
                cursor = 0
                for cell in current["witness"]:
                    row, col = divmod(cell, 8)
                    neighbors = ([cell - 8] if row else []) + ([cell + 8] if row < 7 else [])
                    neighbors += ([cell - 1] if col else []) + ([cell + 1] if col < 7 else [])
                    self.assertTrue(row == 0 or depths[cell] or any(depths[n] for n in neighbors))
                    self.assertLess(depths[cell], len(queues[cell]))
                    self.assertIn(None, slots)
                    slots[slots.index(None)] = [queues[cell][depths[cell]], cap]
                    depths[cell] += 1
                    while True:
                        selected = []
                        used = set()
                        # A batch cannot cross the edge; stop at an eligible
                        # column if all matching spools are already reserved.
                        for indexes in (range(cursor, side), range(cursor)):
                            for x in indexes:
                                if not columns[x]:
                                    continue
                                color = colors[columns[x][-1]]
                                matching = [i for i, sp in enumerate(slots) if sp and sp[0] == color]
                                if not matching:
                                    continue
                                free = [i for i in matching if i not in used]
                                if not free:
                                    break
                                selected.append((x, free[0]))
                                used.add(free[0])
                            if selected:
                                break
                        if not selected:
                            break
                        for x, slot in selected:
                            columns[x].pop()
                            cursor = (x + 1) % side
                            slots[slot][1] -= 1
                            if not slots[slot][1]:
                                slots[slot] = None
                self.assertFalse(any(columns))
                self.assertFalse(any(slots))
                self.assertEqual(depths, list(map(len, queues)))
