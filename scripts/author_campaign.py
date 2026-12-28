"""Hand-composed ThreadBloom illustrations and certified rack authoring.

The paths and motifs below are original artwork, drawn in a 100 × 100 picture
space. Pillow is required only for this offline tool. Run with --preview PATH
to inspect a contact sheet, or --write to update the bundled campaign.
"""
import argparse
import collections
import math
import random
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
NAMES = ["bloom", "leaf", "star", "butterfly", "harbor", "lantern", "koi",
         "garden", "moonrise", "mushroom", "sailfish", "orchid"]
PALETTES = [
    ["F8E8E4","F3C9C8","E89DAE","D47491","995B71","729585","B5C9A6","F6CE83"],
    ["E7EEDC","C7D9AD","8DB59A","568A77","386C62","F1DDA3","B68764","E6B28A"],
    ["DDDFF4","B8B8E5","8889C6","645DA2","F6D38F","F9E9B5","E8A6BA","FAF3DD"],
    ["E8E6F4","C5C4E8","857AC2","ED9EB5","F4CC8D","77639B","96BAB5","F8E6CB"],
    ["F3C8BA","ECA99C","F5D391","A7C6C9","6C9EAE","487D97","765E82","F9E6C6"],
    ["E6C9DF","C69AC2","A26A9C","F2A288","F5C47F","FFE2A4","775E83","F6DDD1"],
    ["D6ECE9","A3D1D1","6CAFB9","518DA4","F29B80","E37B71","F5CF91","F9E9D1"],
    ["E5EBD8","B9D2A9","80AC91","F3A5AE","DA7897","F5CC87","9C84B4","F6E5CB"],
    ["DADDF1","AAB9DD","7E96C2","5E78A4","F1D69D","E9AFC5","6575A3","E8E9F5"],
    ["E8EBD7","B5C79C","7EAA8A","E89086","CA6E71","F2C98E","F6E4BD","8B786C"],
    ["D5EBEE","A2CFDD","70A9C6","5280AC","837DB6","F09E9F","F2CB8F","E8E5D5"],
    ["E8DFF1","C6B3DE","A184C3","DC91B9","B96C9C","F0C48F","789F91","F5E5D5"],
]
CONFIG = [(48,32,5),(64,64,5),(64,64,5),(128,128,6),(128,128,6),
          (128,128,6),(128,128,5),(128,128,5),(128,128,5),(64,64,7),
          (64,64,7),(128,128,5)]
LABELS = ["easy","easy","easy","medium","medium","medium","hard","hard",
          "nightmare","easy","easy","hard"]


def bezier(points, n=36):
    a,b,c,d = points
    return [tuple((1-t)**3*a[k]+3*(1-t)**2*t*b[k]+3*(1-t)*t*t*c[k]+t**3*d[k]
                  for k in (0,1)) for t in (i/n for i in range(n+1))]


class Art:
    def __init__(self, palette):
        self.palette = [tuple(bytes.fromhex(c)) for c in palette]
        self.image = Image.new("RGB",(800,800),self.palette[0])
        self.draw = ImageDraw.Draw(self.image)

    def xy(self, p):
        return tuple(v*8 for v in p)

    def poly(self, points, c):
        self.draw.polygon([self.xy(p) for p in points], fill=self.palette[c])

    def line(self, points, c, w=0.5):
        self.draw.line([self.xy(p) for p in points], fill=self.palette[c],
                       width=max(1,round(w*8)), joint="curve")

    def curve(self, points, c, w=0.5):
        self.line(bezier(points), c, w)

    def blob(self, a, b, c, d, color):
        self.poly(bezier(a)+bezier(b)+bezier(c)+bezier(d),color)

    def oval(self,x,y,rx,ry,c):
        self.draw.ellipse((self.xy((x-rx,y-ry)),self.xy((x+rx,y+ry))),fill=self.palette[c])

    def leaf(self,x,y,angle,length,width,c,vein):
        co,si=math.cos(angle),math.sin(angle)
        def p(u,v): return (x+u*co-v*si,y+u*si+v*co)
        upper=bezier([p(0,0),p(length*.32,-width),p(length*.74,-width),p(length,0)])
        lower=bezier([p(length,0),p(length*.65,width*.8),p(length*.28,width),p(0,0)])
        self.poly(upper+lower,c)
        self.curve([p(0,0),p(length*.3,0),p(length*.7,-width*.08),p(length*.93,0)],vein,.35)
        for u in (.34,.53,.70):
            self.line([p(length*u,0),p(length*(u+.12),-width*.37)],vein,.22)
            self.line([p(length*u,0),p(length*(u+.11),width*.32)],vein,.22)

    def flower(self,x,y,r,petal,shade,center,n=5,phase=0):
        for j in range(n):
            a=phase+math.tau*j/n
            u,v=math.cos(a),math.sin(a)
            def p(t,s): return (x+r*(t*u-s*v),y+r*(t*v+s*u))
            self.poly(bezier([p(.03,0),p(.18,-.60),p(1.13,-.65),p(.91,0)])+
                      bezier([p(.91,0),p(1.08,.55),p(.25,.62),p(.03,0)]),petal)
            self.curve([p(.13,0),p(.30,-.10),p(.53,-.08),p(.69,0)],shade,.27)
        self.oval(x,y,r*.18,r*.18,center)
        for j in range(5):
            a=math.tau*j/5
            self.oval(x+r*.27*math.cos(a),y+r*.27*math.sin(a),r*.035,r*.035,center)

    def star(self,x,y,r,c,n=4):
        self.poly([(x+math.cos(math.pi*i/n-math.pi/2)*r*(1 if i%2==0 else .30),
                    y+math.sin(math.pi*i/n-math.pi/2)*r*(1 if i%2==0 else .30))
                   for i in range(n*2)],c)

    def waves(self, rows, color):
        for y in rows:
            for x in range(-5,105,19):
                self.curve([(x,y),(x+5,y-2.1),(x+9,y+2),(x+15,y-.4)],color,.5)


def draw(name, a):
    if name=="bloom":
        a.poly([(0,78),(20,69),(43,76),(68,62),(100,68),(100,100),(0,100)],1)
        a.curve([(-4,88),(25,65),(32,34),(92,18)],4,3.8)
        a.curve([(23,62),(37,59),(58,48),(73,38)],4,2)
        a.curve([(41,40),(32,29),(26,16),(14,10)],4,1.8)
        for x,y,r in [(17,13,8),(28,22,9),(38,34,8),(49,31,9),(60,24,8),
                       (74,19,10),(87,16,7),(57,49,8),(70,41,9),(82,36,6),(28,53,7)]:
            a.flower(x,y,r,2,3,7,5,x*.15)
        for x,y,t in [(15,72,-2.5),(40,47,-.5),(64,33,-1.7),(79,42,.3)]:
            a.leaf(x,y,t,9,3,6,5)
    elif name=="leaf":
        a.poly([(0,82),(22,74),(48,81),(77,68),(100,73),(100,100),(0,100)],1)
        a.curve([(13,94),(33,68),(53,32),(82,8)],4,1.5)
        for x,y,l,ang in [(24,79,25,-2.8),(31,69,28,-.35),(39,58,27,-2.8),
                          (48,46,26,-.38),(58,34,23,-2.65),(69,23,20,-.5)]:
            a.leaf(x,y,ang,l,6,2 if ang<-1 else 3,5)
        a.leaf(76,15,-.95,15,4,3,5)
        for x,y in [(15,44),(79,64),(88,39),(23,29)]:
            a.oval(x,y,1.1,1.1,7)
    elif name=="star":
        a.oval(50,49,35,35,1); a.oval(50,49,32,32,2)
        a.oval(50,49,27,27,3)
        a.star(50,49,26,4,5); a.star(50,49,15,5,5)
        for x,y,r in [(14,18,4),(86,17,5),(14,67,3),(86,70,4),(25,88,3),(73,89,3)]:
            a.star(x,y,r,4)
        for x,y in [(20,33),(76,28),(39,12),(90,45),(12,51),(62,86)]:
            a.oval(x,y,1,1,6)
    elif name=="butterfly":
        for sign in (-1,1):
            def p(x,y): return (50+sign*x,y)
            def wing(points,c): a.poly([p(x,y) for x,y in bezier(points)],c)
            wing([(2,49),(8,9),(46,3),(44,32)],5)
            wing([(44,32),(42,45),(20,53),(2,51)],5)
            wing([(3,49),(10,15),(42,9),(41,31)],3)
            wing([(41,31),(36,41),(17,48),(3,49)],3)
            wing([(2,50),(20,43),(43,52),(37,72)],5)
            wing([(37,72),(25,92),(10,76),(2,53)],5)
            wing([(5,53),(20,48),(39,55),(33,70)],2)
            wing([(33,70),(23,82),(11,69),(5,53)],2)
            for x,y,rx,ry in [(30,27,5,7),(23,37,4,4),(24,63,5,5),(15,68,3,3)]:
                a.oval(50+sign*x,y,rx,ry,4); a.oval(50+sign*x,y,rx*.45,ry*.45,5)
            a.curve([p(2,50),p(12,37),p(24,22),p(38,23)],1,.65)
            a.curve([p(1,43),p(5,32),p(8,28),p(11,26)],5,.7)
        a.oval(50,51,2.4,14,5); a.oval(50,39,3,3,5)
    elif name=="harbor":
        a.oval(69,28,13,13,2)
        a.poly([(0,55),(13,42),(23,48),(34,40),(54,55),(100,50),(100,70),(0,70)],3)
        a.poly([(0,61),(19,53),(35,61),(51,53),(68,58),(85,48),(100,54),(100,74),(0,74)],4)
        a.poly([(0,67),(100,67),(100,100),(0,100)],5)
        a.waves([72,79,88,96],4)
        for x,y in [(35,63),(78,69)]:
            a.poly([(x-13,y),(x+13,y),(x+8,y+5),(x-8,y+5)],6)
            a.line([(x,y),(x,y-28)],6,.8)
            a.poly([(x-1,y-26),(x-1,y-2),(x-13,y-2)],7)
            a.poly([(x+1,y-23),(x+11,y-3),(x+1,y-3)],2)
        for x,y in [(9,20),(26,14),(40,26)]:
            a.curve([(x,y),(x+2,y-2),(x+4,y-2),(x+6,y)],6,.5)
    elif name=="lantern":
        for x,y in [(12,18),(86,26),(18,73),(88,78)]: a.star(x,y,3,5)
        a.curve([(50,0),(46,11),(54,13),(50,20)],6,1)
        a.oval(50,48,29,30,2); a.oval(50,47,26,27,3); a.oval(46,45,19,23,4)
        for dx in (-20,-12,0,12,20):
            a.curve([(50+dx*.6,22),(50+dx*1.6,32),(50+dx*1.6,62),(50+dx*.6,73)],3,.7)
        for y in (35,46,57,66):
            a.curve([(24,y),(37,y+4),(64,y+4),(76,y)],5,.55)
        a.poly([(36,18),(64,18),(66,23),(34,23)],6)
        a.poly([(35,72),(65,72),(62,77),(38,77)],6)
        a.line([(50,77),(50,84)],6,1)
        for x in range(45,56,2): a.curve([(50,82),(x,87),(x,91),(x,95)],3,.65)
    elif name=="koi":
        a.waves([9,21,34,50,66,82,94],1)
        for cx,cy,angle,body,patch in [(37,37,.55,7,4),(67,67,3.70,6,5)]:
            co,si=math.cos(angle),math.sin(angle)
            def p(x,y): return (cx+x*co-y*si,cy+x*si+y*co)
            def poly(points,c): a.poly([p(x,y) for x,y in points],c)
            poly(bezier([(10,0),(19,-1),(19,-11),(25,-10)])+
                 bezier([(25,-10),(21,-3),(20,0),(25,9)])+
                 bezier([(25,9),(17,9),(17,2),(10,0)]),patch)
            poly(bezier([(-17,0),(-15,-11),(4,-11),(14,0)])+
                 bezier([(14,0),(5,10),(-13,10),(-17,0)]),body)
            for x,y,r in [(-8,-3,4),(1,3,4),(8,-2,3)]:
                px,py=p(x,y); a.oval(px,py,r,r*.75,patch)
            px,py=p(-13,-3); a.oval(px,py,1.1,1.1,3)
            poly([(-4,6),(3,13),(5,6)],patch)
            for x in (-5,0,5):
                a.curve([p(x,-2),p(x+1,-1),p(x+1,1),p(x,2)],6,.35)
    elif name=="garden":
        a.poly([(0,79),(20,72),(40,78),(64,69),(83,74),(100,67),(100,100),(0,100)],1)
        for x,y,r,c in [(15,49,10,3),(36,34,12,6),(61,48,13,3),(83,30,10,4),(87,66,8,6)]:
            a.curve([(x,98),(x-8,78),(x+3,y+12),(x,y)],2,1.2)
            a.leaf(x-1,y+26,-2.7,12,4,2,1)
            a.leaf(x,y+20,-.5,11,3.5,2,1)
            a.flower(x,y,r,c,4 if c==3 else 2,5,6,x*.2)
        for x,y in [(8,19),(53,15),(72,22)]: a.star(x,y,2,5)
    elif name=="moonrise":
        a.oval(66,26,15,15,4); a.oval(69,23,13,13,0)
        for x,y in [(14,16),(31,24),(44,10),(84,12),(91,34)]: a.star(x,y,2.4,5)
        a.poly([(0,62),(18,34),(32,48),(49,27),(75,54),(88,39),(100,53),(100,80),(0,80)],2)
        a.poly([(31,49),(49,27),(64,45),(53,39),(48,43),(44,38)],7)
        a.poly([(0,63),(19,43),(32,54),(43,48),(62,66),(79,49),(100,58),(100,83),(0,83)],3)
        a.poly([(0,74),(16,66),(36,72),(51,63),(70,72),(92,63),(100,67),(100,100),(0,100)],6)
        a.waves([79,86,94],2)
        for x,y in [(9,69),(16,67),(25,71),(80,68),(89,65)]:
            a.poly([(x-3,y),(x,y-9),(x+3,y)],3)
    elif name=="mushroom":
        a.poly([(0,76),(20,69),(45,74),(73,64),(100,74),(100,100),(0,100)],1)
        for x,y,s in [(23,71,.52),(52,59,1),(80,76,.43)]:
            def p(u,v): return (x+u*s,y+v*s)
            a.poly([p(-5,-8),p(5,-8),p(7,15),p(-8,15)],6)
            a.poly([p(-23,-8),p(-17,-18),p(-9,-25),p(0,-29),p(12,-23),p(22,-12),p(24,-7),p(10,-4),p(-10,-4)],3)
            a.curve([p(-23,-8),p(-8,-2),p(9,-2),p(24,-7)],4,1)
            for u,v,r in [(-12,-14,3),(-1,-22,3),(9,-14,3.5),(16,-10,2)]:
                xx,yy=p(u,v);a.oval(xx,yy,r*s,r*.8*s,6)
        for x in (8,17,35,67,91): a.leaf(x,94,-1.1,9,3,2,5)
    elif name=="sailfish":
        a.waves([10,22,37,53,70,86,96],1)
        a.poly([(66,48),(81,40),(91,31),(87,47),(94,60),(80,54),(66,54)],4)
        a.poly([(34,46),(42,24),(60,14),(68,29),(66,47)],4)
        for x in (43,49,55,61):
            a.line([(x,43),(x+3,23)],5,.6)
        a.poly([(6,51),(28,46),(36,40),(54,40),(70,47),(73,51),(63,58),(44,61),(28,57)],2)
        a.poly([(10,51),(32,49),(44,54),(65,54),(56,59),(42,60),(28,56)],6)
        a.poly([(34,56),(45,70),(52,58)],4)
        a.oval(32,48,2,2,3);a.oval(32,48,0.75,.75,7)
        for x,y in [(42,46),(50,48),(59,48),(66,50)]: a.line([(x,y),(x+2,y+2)],1,.6)
    elif name=="orchid":
        a.curve([(43,100),(58,80),(56,48),(72,14)],6,1.6)
        for x,y,t in [(48,90,-2.9),(52,83,-.5),(57,69,-2.7)]:
            a.leaf(x,y,t,18,6,6,1)
        for x,y,r in [(44,39,19),(66,25,15)]:
            for dx,dy,rx,ry in [(-.62,-.23,.57,.53),(.62,-.23,.57,.53),
                               (0,-.66,.47,.59),(-.39,.45,.43,.55),(.39,.45,.43,.55)]:
                a.oval(x+dx*r,y+dy*r,rx*r,ry*r,3)
                a.oval(x+dx*r,y+dy*r,rx*r*.70,ry*r*.68,2)
            a.oval(x,y+r*.20,r*.34,r*.43,4)
            a.oval(x,y+r*.04,r*.14,r*.18,5)


def pixels_for(name, palette, side, capacity):
    art=Art(palette); draw(name,art)
    im=art.image.resize((side,side),Image.Resampling.LANCZOS)
    pal=art.palette
    def dist(p,c): return sum((p[k]-pal[c][k])**2 for k in range(3))
    pixels=list(im.getdata())
    colors=[min(range(len(pal)),key=lambda c:dist(p,c)) for p in pixels]
    # The outermost row is the first exposed row. A continuous foreground
    # edge gives the later levels deliberate opening color choices.
    if side == 128:
        edge = collections.Counter(colors[-side:]).most_common(1)[0][0]
        colors[-side:] = [edge] * side
    counts=collections.Counter(colors)
    targets=[counts[c]//capacity*capacity for c in range(len(pal))]
    extra=(len(colors)-sum(targets))//capacity
    for c in sorted(range(len(pal)),key=lambda c:(-(counts[c]%capacity),c))[:extra]:
        targets[c]+=capacity
    # Move only boundary pixels, minimizing color error. No random recoloring.
    for c in range(len(pal)):
        while counts[c]>targets[c]:
            deficits=[d for d in range(len(pal)) if counts[d]<targets[d]]
            _,i,d=min((dist(pixels[i],d)-dist(pixels[i],c),i,d)
                      for i,v in enumerate(colors) if v==c and i < len(colors)-side for d in deficits)
            colors[i]=d;counts[c]-=1;counts[d]+=1
    return colors, [int(c,16) for c in palette]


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


def distinct_palette(palette, seed):
    # Deterministically separate adjacent shades while minimizing drift from
    # their original artistic hue. The artwork indices never change.
    rng = random.Random(seed)
    original = list(map(oklab,palette))
    colors = palette[:]
    labs = original[:]
    def cost():
        return (sum(math.dist(a,b)**2 for a,b in zip(labs,original))
                + 100*sum(max(0,.105-math.dist(a,b))**2
                          for i,a in enumerate(labs) for b in labs[i+1:]))
    score = cost()
    for step in range(16000):
        i=rng.randrange(len(colors))
        old=colors[i]; old_lab=labs[i]
        channels=[(old>>shift)&255 for shift in (16,8,0)]
        j=rng.randrange(3)
        channels[j]=min(255,max(0,channels[j]+rng.randint(-18,18)))
        colors[i]=(channels[0]<<16)|(channels[1]<<8)|channels[2]
        labs[i]=oklab(colors[i])
        new=cost()
        temp=.003*(1-step/16000)**3+.000001
        if new < score or rng.random() < math.exp(min(0,(score-new)/temp)):
            score=new
        else:
            colors[i]=old; labs[i]=old_lab
    assert palette_distance(colors) >= .095, palette_distance(colors)
    return colors


def winding_batch(colors, stacks, active, cursor):
    side = len(stacks)
    targets=[]; assigned=set()
    for columns in (range(cursor,side),range(cursor)):
        for col in columns:
            if not stacks[col]: continue
            i=stacks[col][-1]
            matching=[j for j,spool in enumerate(active) if spool and spool[0]==colors[i]]
            slot=next((j for j in matching if j not in assigned),None)
            if slot is not None:
                targets.append((col,slot)); assigned.add(slot)
            elif matching:
                return targets
        if targets: break
    return targets


def certificate(colors, side, capacity, slots, seed, opening_decoys):
    counts=collections.Counter(colors)
    for attempt in range(150):
        rng=random.Random(seed+attempt)
        stacks=[list(range(x,side*side,side)) for x in range(side)]
        active=[None]*slots
        remaining={c:n//capacity for c,n in counts.items()}
        order=[]; cursor=0; removed=0
        while removed<len(colors):
            targets=winding_batch(colors,stacks,active,cursor)
            if targets:
                for col,slot in targets:
                    stacks[col].pop();removed+=1;cursor=(col+1)%side
                    active[slot][1]+=1
                    if active[slot][1]==capacity: active[slot]=None
                continue
            if None not in active: break
            visible=collections.Counter(colors[col[-1]] for col in stacks if col)
            choices=[c for c in visible if remaining.get(c,0)]
            if not choices: break
            c=max(choices,key=lambda c:visible[c]+rng.random()*(2+attempt%9)*side/8)
            remaining[c]-=1; active[active.index(None)]=[c,0];order.append(c)
        if removed==len(colors) and not any(remaining.values()): return order
    raise RuntimeError("No certified rack")


def prepare(index, source=None):
    name=NAMES[index];side,cap,slots=CONFIG[index]
    if source is None:
        colors,palette=pixels_for(name,PALETTES[index],side,cap)
    else:
        colors=[stitch["color"] for stitch in source["stitches"]]
        palette=source["palette"]
    palette=distinct_palette(palette,index+451)
    wanted={"medium":2,"hard":4,"nightmare":5}.get(LABELS[index],0)
    order=certificate(colors,side,cap,slots,index*123+17,wanted)
    assert len(order)==side*side//cap
    # Place unproductive opening choices in the top row for harder pictures.
    visible=set(colors[-side:])
    selected=sorted([j for j in range(len(order)-1, -1, -1) if order[j] not in visible][:wanted])
    assert len(selected)==wanted
    reserved=list(range(8-wanted,8))
    reserved_at=dict(zip(selected,reserved))
    free=iter(i for i in range(64) if i not in reserved)
    rack=[None]*64; queues=[[] for _ in range(64)]; witness=[]
    queue_cursor=0
    queue_cells=[i for i in (0, 10, 15, 20, 25, 30, 35, 44, 49, 59) if i not in reserved]
    for j,c in enumerate(order):
        if j in reserved_at:
            cell=reserved_at[j]
            rack[cell]=c
        else:
            cell=next(free,None)
            if cell is not None:
                rack[cell]=c
            else:
                eligible=[i for i in queue_cells if rack[i] is not None and len(queues[i])<9]
                assert eligible
                cell=eligible[queue_cursor%len(eligible)]
                queues[cell].append(c)
                queue_cursor+=1
        witness.append(cell)
    assert all(c is not None for c in rack)
    stitches=[{"id":i,"position":[(i%side+.5)/side,(i//side+.5)/side],
               "color":c,"requires":[]} for i,c in enumerate(colors)]
    return dict(name=name.title(),palette=palette,cell_size=1/side,slots=slots,columns=8,
                spool_capacity=cap,queues=queues,theme=["dawn","meadow","lavender","lavender",
                "dawn","dawn","lagoon","meadow","lavender","meadow","lagoon","lavender"][index],
                difficulty=LABELS[index],parallel_winding=True,scan_winding=True,
                witness=witness,rack=rack,stitches=stitches,obstacles=[])


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write",action="store_true")
    parser.add_argument("--preview",type=Path)
    args=parser.parse_args()
    if args.preview:
        sheet=Image.new("RGB",(4*220,3*240),"#f5e6e4")
        d=ImageDraw.Draw(sheet)
        for i,name in enumerate(NAMES):
            art=Art(PALETTES[i]);draw(name,art)
            x,y=i%4*220,i//4*240
            sheet.paste(art.image.resize((200,200),Image.Resampling.LANCZOS),(x+10,y+8))
            d.text((x+12,y+215),name,fill="#493b45")
        sheet.save(args.preview)
    if args.write:
        import json
        for i,name in enumerate(NAMES):
            source=json.loads((ROOT/"assets/revision-4-levels"/(name+".json")).read_text())
            level=prepare(i,source)
            (ROOT/"assets/levels"/(name+".json")).write_text(json.dumps(level,separators=(",",":"))+"\n")
            print(name,len(level["stitches"]),flush=True)


if __name__=="__main__":
    main()

