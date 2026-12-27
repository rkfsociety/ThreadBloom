"""Prepare the dense campaign from the checked-in, original revision-one artwork.
This is an offline authoring conversion. The game never generates levels.
"""
import collections
import json
import random
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAMES = ["bloom", "leaf", "star", "butterfly", "harbor", "lantern",
         "koi", "garden", "moonrise", "mushroom", "sailfish", "orchid"]
THEMES = ["meadow", "meadow", "dawn", "lavender", "dawn", "lavender",
          "meadow", "meadow", "lavender", "dawn", "dawn", "lavender"]
DIFFICULTIES = ["easy", "easy", "easy", "medium", "medium", "medium",
                "hard", "hard", "nightmare", "easy", "easy", "hard"]

def covers(rect, p):
    x,y,w,h = rect
    return x <= p[0] <= x+w and y <= p[1] <= y+h

def prepare(index, name):
    old = json.loads((ROOT / "assets/revision-1-levels" / (name+".json")).read_text())
    old_side = round(1 / old["cell_size"])
    scale = 3 if index == 0 else 2
    side = old_side * scale
    capacity = 64 if index in (1, 2) else 32
    slots = 5 if index < 3 else 6 if index < 8 else 8
    original = {s["id"]: s for s in old["stitches"]}
    cells = {}
    representatives = {}
    for s in old["stitches"]:
        x,y = (min(old_side-1, int(v*old_side)) for v in s["position"])
        representatives[s["id"]] = (y*scale)*side + x*scale
        for yy in range(y*scale,(y+1)*scale):
            for xx in range(x*scale,(x+1)*scale):
                cells[yy*side+xx] = s
    colors = {i:s["color"] for i,s in cells.items()}
    counts = collections.Counter(colors.values())
    # Round each color to complete bobbins, minimizing the total rounding error.
    targets = {c: n//capacity*capacity for c,n in counts.items()}
    extra = (len(colors)-sum(targets.values()))//capacity
    for c in sorted(counts, key=lambda c: (-(counts[c]%capacity), c))[:extra]:
        targets[c] += capacity
    palette = old["palette"]
    def distance(a,b):
        return sum((((palette[a]>>k)&255)-((palette[b]>>k)&255))**2 for k in (0,8,16))
    while counts != collections.Counter({c:n for c,n in targets.items() if n}):
        surplus = [c for c in counts if counts[c] > targets[c]]
        deficit = [c for c in targets if counts[c] < targets[c]]
        if not surplus or not deficit:
            break
        options = []
        for i,c in colors.items():
            if c not in surplus: continue
            x,y = i%side,i//side
            near = [colors.get(yy*side+xx) for xx,yy in ((x-1,y),(x+1,y),(x,y-1),(x,y+1)) if 0<=xx<side and 0<=yy<side]
            for d in deficit:
                options.append((0 if d in near else 1, distance(c,d), i, c,d))
        _,_,i,c,d = min(options)
        colors[i] = d
        counts[c] -= 1
        counts[d] += 1
        counts = +counts
    stitches = []
    for i,s in sorted(cells.items()):
        deps = set(s.get("requires", []))
        for gate in old.get("obstacles", []):
            if covers(gate["rect"], s["position"]):
                deps.update(gate["unlock_after"])
        stitches.append({"id":i, "position":[(i%side+0.5)/side,(i//side+0.5)/side],
                         "color":colors[i], "requires":sorted(representatives[d] for d in deps)})
    by_id = {s["id"]:s for s in stitches}
    initial = [[] for _ in range(side)]
    for s in stitches: initial[s["id"]%side].append(s["id"])
    total = collections.Counter(s["color"] for s in stitches)
    assert all(n%capacity==0 for n in total.values())
    # Search for an explicit legal winding witness before arranging the rack.
    for seed in range(100):
        rng = random.Random(seed)
        stacks = [v.copy() for v in initial]
        removed = set()
        remaining = {c:n//capacity for c,n in total.items()}
        active = []
        order = []
        while len(removed) < len(stitches):
            available = [col[-1] for col in stacks if col and all(d in removed for d in by_id[col[-1]]["requires"])]
            matching = [(i,j) for i in available for j,(c,_) in enumerate(active) if by_id[i]["color"]==c]
            if matching:
                i,j = min(matching)
                stacks[i%side].pop()
                removed.add(i)
                active[j][1] += 1
                if active[j][1] == capacity: active.pop(j)
                continue
            if len(active) >= slots: break
            visible = collections.Counter(by_id[i]["color"] for i in available)
            choices = [c for c in visible if remaining.get(c,0)>0]
            if not choices: break
            c = max(choices, key=lambda c: visible[c] + rng.random()* (2+seed%9))
            remaining[c] -= 1
            active.append([c,0])
            order.append(c)
        if len(removed)==len(stitches) and not any(remaining.values()):
            break
    else:
        raise RuntimeError(f"No witness for {name}")
    assert 64 <= len(order) <= 144
    rack = order[:64]
    queues = [[] for _ in rack]
    for j,c in enumerate(order[64:]): queues[j%8].append(c)
    level = {"name":old["name"], "palette":palette, "cell_size":1/side,
             "slots":slots, "columns":8, "spool_capacity":capacity,
             "theme":THEMES[index], "difficulty":DIFFICULTIES[index], "rack":rack, "queues":queues,
             "stitches":stitches, "obstacles":[]}
    return level

if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="directory for generated revision-one layouts")
    output = parser.parse_args().output
    output.mkdir(parents=True, exist_ok=True)
    for index,name in enumerate(NAMES):
        level = prepare(index,name)
        path = output / (name+".json")
        path.write_text(json.dumps(level, separators=(",",":"))+"\n", encoding="utf-8")
        print(name, len(level["stitches"]), flush=True)
