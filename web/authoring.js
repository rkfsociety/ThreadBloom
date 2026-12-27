// Offline image authoring. Exported levels contain the resulting pixels and rack.
export function makeImageLevel(image, options) {
    const {side, colors, capacity, slots, theme, difficulty} = options;
    if (![48,64,96,128].includes(side) || !Number.isInteger(colors) || colors < 1 || colors > 6 ||
        !Number.isInteger(capacity) || capacity < 30 || side*side % capacity ||
        !Number.isInteger(slots) || slots < 5 || slots > 8)
        throw Error("Invalid resolution, color count, capacity or slots");
    const count = side*side/capacity;
    if (count < 64 || count > 154) throw Error("The rack requires 64 to 154 spools");
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = side;
    const ctx = canvas.getContext("2d", {willReadFrequently:true});
    ctx.fillStyle = "#fff";
    ctx.fillRect(0,0,side,side);
    ctx.drawImage(image,0,0,side,side);
    const rgba = ctx.getImageData(0,0,side,side).data;
    const pixels = Array.from({length:side*side}, (_,i)=>Array.from(rgba.slice(i*4,i*4+3)));
    const dist = (a,b)=>a.reduce((s,v,k)=>s+(v-b[k])**2,0);
    const sorted = [...pixels].sort((a,b)=>a.reduce((s,v)=>s+v,0)-b.reduce((s,v)=>s+v,0));
    let palette = Array.from({length:colors},(_,i)=>sorted[Math.floor((i+0.5)*sorted.length/colors)]);
    let indices = [];
    for (let iteration=0; iteration<12; iteration++) {
        indices = pixels.map(p=>palette.reduce((best,c,i)=>dist(p,c)<dist(p,palette[best])?i:best,0));
        const sums = palette.map(()=>[0,0,0,0]);
        indices.forEach((c,i)=>{for(let k=0;k<3;k++) sums[c][k]+=pixels[i][k]; sums[c][3]++});
        palette = sums.map((s,i)=>s[3]?s.slice(0,3).map(v=>Math.round(v/s[3])):palette[i]);
    }
    const amounts = palette.map((_,c)=>indices.filter(i=>i===c).length);
    const targets = amounts.map(n=>Math.floor(n/capacity)*capacity);
    let extra = (indices.length-targets.reduce((a,b)=>a+b,0))/capacity;
    const ranked = amounts.map((n,c)=>[n%capacity,c]).sort((a,b)=>b[0]-a[0]||a[1]-b[1]);
    for (let j=0;j<extra;j++) targets[ranked[j][1]]+=capacity;
    while (amounts.some((n,c)=>n>targets[c])) {
        let best = null, cost = Infinity;
        indices.forEach((c,i)=>{
            if(amounts[c]<=targets[c]) return;
            targets.forEach((n,d)=>{
                if(amounts[d]>=n) return;
                const delta=dist(pixels[i],palette[d])-dist(pixels[i],palette[c]);
                if(delta<cost){cost=delta;best=[i,c,d]}
            });
        });
        if(!best) throw Error("Cannot balance colors");
        const [i,c,d]=best; indices[i]=d; amounts[c]--; amounts[d]++;
    }
    const stitches = indices.map((color,id)=>({id,color,
        position:[(id%side+0.5)/side,(Math.floor(id/side)+0.5)/side],requires:[]}));
    let order = null;
    for(let attempt=0;attempt<100&&!order;attempt++){
        let seed=attempt+1;
        const random=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296};
        const rows=Array(side).fill(side-1), remaining=amounts.map(n=>n/capacity);
        const active=Array(slots).fill(null), sequence=[];
        let removed=0;
        while(removed<indices.length){
            const targets=[];
            active.forEach((spool,slot)=>{
                if(!spool) return;
                let match=-1;
                for(let x=0;x<side;x++){
                    if(rows[x]<0) continue;
                    const i=rows[x]*side+x;
                    if(indices[i]===spool[0]&&!targets.some(([j])=>j===i)&&(match<0||i<match)) match=i;
                }
                if(match>=0) targets.push([match,slot]);
            });
            if(targets.length){
                for(const [match,slot] of targets){
                    rows[match%side]--;removed++;
                    if(++active[slot][1]===capacity) active[slot]=null;
                }
                continue;
            }
            const slot=active.indexOf(null);
            if(slot<0) break;
            const visible=palette.map(()=>0);
            rows.forEach((y,x)=>{if(y>=0) visible[indices[y*side+x]]++});
            let choice=-1, score=-Infinity;
            visible.forEach((n,c)=>{
                if(n&&remaining[c]){const v=n+random()*(2+attempt%9);if(v>score){score=v;choice=c}}
            });
            if(choice<0) break;
            remaining[choice]--;active[slot]=[choice,0];sequence.push(choice);
        }
        if(removed===indices.length) order=sequence;
    }
    if(!order) throw Error("No certified rack found. Try fewer colors or more slots.");
    const rack=order.slice(0,64), queues=Array.from({length:64},()=>[]);
    order.slice(64).forEach((c,i)=>queues[i%10].push(c));
    return {name:"Image level", palette:palette.map(c=>(c[0]<<16)|(c[1]<<8)|c[2]),
        cell_size:1/side,slots,columns:8,spool_capacity:capacity,theme,difficulty,parallel_winding:true,
        rack,queues,stitches,obstacles:[]};
}
