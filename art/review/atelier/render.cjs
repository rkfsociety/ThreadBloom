// Offline art study. Run with Node and @napi-rs/canvas.
const {createCanvas:C,loadImage}=require('@napi-rs/canvas'),fs=require('fs')
const dir=__dirname+'/',level=JSON.parse(fs.readFileSync(process.env.BLOOM||dir+'../../../assets/levels/bloom.json'))
;(async()=>{
let c,g,seed=2181
const a={},rand=()=>((seed=seed*16807%2147483647)/2147483647)
for(const n of ['body','yarn','flower','cross','action','panel'])a[n]=await loadImage(dir+n+'.png')
function start(w=720,h=1600){c=C(w,h);g=c.getContext('2d');g.imageSmoothingQuality='high'}
function save(n,j=false){a[n]=c;fs.writeFileSync(dir+n+(j?'.jpg':'.png'),j?c.toBuffer('image/jpeg',94):c.toBuffer('image/png'))}
const cream='#FFEDC4',gold='#F4C982',dark='#411C15'
function grad(x,y,u,v,...p){let t=g.createLinearGradient(x,y,u,v);p.forEach((s,i)=>t.addColorStop(i/(p.length-1),s));return t}
function rect(x,y,w,h,r,col){g.fillStyle=col;g.beginPath();g.roundRect(x,y,w,h,r);g.fill()}
function sew(x,y,w,h,r,s,col,d=[]){g.save();g.strokeStyle=col;g.lineWidth=s;g.setLineDash(d);g.beginPath();g.roundRect(x,y,w,h,r);g.stroke();g.restore()}
function pic(n,x,y,w,h,shadow=0,rot=0){let im=a[n]||n;h=h||w*im.height/im.width;g.save();g.translate(x,y);g.rotate(rot);if(shadow){g.shadowColor='#21060498';g.shadowBlur=shadow;g.shadowOffsetY=shadow*.6}g.drawImage(im,-w/2,-h/2,w,h);g.restore()}
function label(s,x,y,size,color=cream,font='Noto Sans'){g.save();g.font='bold '+size+'px "'+font+'"';g.textAlign='center';g.textBaseline='middle';g.fillStyle=color;g.shadowColor=color===dark?'#FFF5D899':'#17060A99';g.shadowOffsetY=2;g.fillText(s,x,y);g.restore()}
function weave(amp){let d=g.getImageData(0,0,c.width,c.height),p=d.data;for(let i=0;i<p.length;i+=4){if(!p[i+3])continue;let x=i/4%c.width,y=Math.floor(i/4/c.width),v=amp*(rand()-.5+.18*Math.sin(x*2.15+y*.028)+.16*Math.sin(y*2.3));for(let k=0;k<3;k++)p[i+k]+=v}g.putImageData(d,0,0)}
start();let t=g.createRadialGradient(284,510,35,324,620,1040);t.addColorStop(0,'#8C3041');t.addColorStop(.63,'#661E32');t.addColorStop(1,'#370E1B');rect(0,0,720,1600,0,t);weave(15);save('wine',true)
start(624,624);rect(0,0,624,624,0,grad(0,0,624,624,'#FAEBCD','#EAD0A9'));weave(13);save('linen',true)
function timber(size,edge){
for(let i=0;i<edge;i++){let f=i/edge,light=20*Math.sin(i*1.6)+60*Math.sin(f*Math.PI)+rand()*12;let rgb=[85+light,31+light*.69,12+light*.35].map(Math.round);sew(i+1,i+1,size-i*2-2,size-i*2-2,Math.max(3,edge+8-i),2,'rgb('+rgb.join(',')+')')}
for(let i of [3,edge-4])sew(i,i,size-2*i,size-2*i,edge+8-i,1.6,grad(0,0,size,size,'#FFE3A5','#BC682D','#7C3514'))
}
start(676,676);g.translate(2,2);timber(672,25);save('wood')
for(const [n,p] of Object.entries({available:['#FFE6A6','#B7773D','#E0AC6A'],dormant:['#9E633F','#31161A','#723524'],empty:['#C0935E','#210B11','#45171F'],tunnel:['#DBA365','#10060A','#280F14']})){
start(144,144);rect(3,3,138,138,32,grad(0,0,25,142,p[0],'#804420','#3B1A16'));rect(9,9,126,126,27,grad(12,9,24,138,'#351514',p[1],p[2]));sew(10,10,124,124,26,3,grad(0,0,0,138,'#280C09',p[0]));if(n==='tunnel')sew(20,20,104,104,23,6,'#160707');weave(9);save(n)}
function dye(im,color,body=false){
const key=im+color;if(a[key])return a[key]
let b=a[im],m=C(b.width,b.height),ctx=m.getContext('2d');ctx.drawImage(b,0,0)
let d=ctx.getImageData(0,0,b.width,b.height),p=d.data
for(let i=0;i<p.length;i+=4){if(!p[i+3])continue
let y=Math.floor(i/4/b.width),x=i/4%b.width
if(body&&y>69&&y<261&&x>37&&x<168&&p[i+1]>p[i]*.48)continue
let light=(p[i]*.65+p[i+1]*.35)/(body?118:107)
for(let k=0;k<3;k++){let v=color>>(16-k*8)&255;p[i+k]=v*Math.min(1,.32+light*.68)+Math.max(0,light-1)*68}}
ctx.putImageData(d,0,0);a[key]=m;return m}
function spool(x,y,h,col,f=0){pic(dye('body',col,true),x,y,h*205/312,h,h*.05)
if(f>0){g.save();let w=.57*h,b=y+.344*h;g.beginPath();g.roundRect(x-w/2,b-h*.633*f,w,h*.633*f,h*.055);g.clip();pic(dye('yarn',col),x,y+.025*h,w,h*.64);g.restore()}}
function icon(settings){pic('dormant',642,78,82,82,6);for(let i=-1;i<=1;i++){rect(622,76+i*12,40,4,2,cream);if(settings)rect(i?629:645,72+i*12,12,12,6,cream)}}
function stage(){start();pic('wine',360,800,720,1600)}
stage()
sew(28,30,664,1540,51,2,'#EFB48185',[8,7])
icon(true)
label('ThreadBloom',360,252,82,cream,'Noto Serif')
sew(241,342,238,1,0,2,gold,[6,6])
pic('linen',360,765,496,496,18);pic('wood',360,765,534,534,6)
pic('flower',238,886,346,346,5,-.23);pic('flower',488,640,272,272,4,2.95)
g.save();g.translate(360,751);g.rotate(-.16);spool(0,0,238,0xbe293d,1);g.restore()
pic('panel',360,1134,422,null,10);label('Уровень 1',360,1132,38,dark)
pic('action',360,1400,510,null,14);label('Играть',360,1396,49)
save('home',true)
const pal=level.palette,st=level.stitches.map(s=>s.color??s)
if(st.length!==48*48||level.slots!==5||level.rack.length!==64)throw Error('check review layout')
stage();icon(false);label('Уровень 1',360,75,38)
pic('linen',360,474,624,624,12)
const tiles=await Promise.all(pal.map(async col=>{let b=C(13,13),ctx=b.getContext('2d');ctx.fillStyle='#'+col.toString(16).padStart(6,'0');ctx.fillRect(0,0,13,13);ctx.fillStyle='#45180719';ctx.fillRect(0,0,13,13);ctx.imageSmoothingQuality='high';ctx.globalAlpha=.92;ctx.drawImage(await loadImage(await require('sharp')(dye('cross',col).toBuffer('image/png')).resize(12,12).png().toBuffer()),0,0);return b}))
const wound=23
for(let i=0;i<st.length;i++){let x=i%48,y=Math.floor(i/48);if(y===0&&x<wound)continue;g.drawImage(tiles[st[i-(x<wound?48:0)]],48+x*13,162+y*13)}
pic('wood',360,474,676,676,5)
for(let i=0;i<5;i++)pic('empty',200+i*80,870,80,80,3)
spool(200,870,63,pal[level.rack[0]],wound/level.spool_capacity)
for(let i=0;i<64;i++){let x=80+i%8*80,y=970+80*Math.floor(i/8),q=level.queues[i].length
pic(i<9?'available':'dormant',x,y,80,80,3)
if(q&&i!==0)pic('tunnel',x,y,70,70)
spool(x,y,63,pal[i===0?level.queues[0][0]:level.rack[i]])
if(q&&i!==0){rect(x+7,y+6,30,30,14,'#321017');label(q,x+22,y+20,20)}}
save('game',true)
start(880,650);pic('wine',440,325,880,650)
for(let i=0;i<4;i++){let x=128+i*208;spool(x,142,214,0xbf253b,i/3);pic(['available','dormant','empty','tunnel'][i],x,364,158);if(i<2)spool(x,364,122,0x299393)}
;[0xce344b,0xeda637,0x288675,0x3974a3,0x87509a].forEach((col,i)=>pic(dye('cross',col),95+i*111,543,96))
pic('flower',733,540,196);save('proof',true)
})()
