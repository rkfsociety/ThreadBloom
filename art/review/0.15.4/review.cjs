const fs=require("fs"),{createCanvas,loadImage}=require("@napi-rs/canvas");
(async()=>{
const dir=__dirname+'/',assets={},levels={};
for(const name of ['bloom','leaf','butterfly']){
 const a=JSON.parse(fs.readFileSync(process.env.LEVELS?process.env.LEVELS+'/'+name+'.json':dir+'../../../assets/levels/'+name+'.json'));
 levels[name]={...a,stitches:a.stitches.map(s=>s.color??s)}
}
for(const n of 'spool-empty available locked vacant hole coral orange gold leaf teal blue violet berry panel button'.split(' ')) assets[n]='data:image/png;base64,'+fs.readFileSync(dir+n+'.png','base64');
const results=await (async({assets,levels})=>{
const C=(w,h=w)=>createCanvas(w,h),out={},A={},ink='#252548';
function save(n,c){out[n]=c.toDataURL().split(',')[1]}
for(const [n,url] of Object.entries(assets)){
 const im=await loadImage(url);
 const c=C(im.width,im.height),g=c.getContext('2d');g.drawImage(im,0,0);
 if(!process.env.CLEAN && !(process.env.FIXLEAF && n==='leaf')){A[n]=c;continue}const d=g.getImageData(0,0,c.width,c.height),p=d.data;
 for(let i=0;i<p.length;i+=4){
 if(p[i+3]<12){p.fill(0,i,i+4);continue}
 if(p[i+3]<245){
 let best=Infinity,src=i;
 for(let y=-3;y<=3;y++)for(let x=-3;x<=3;x++){
 const j=i+4*(x+y*c.width);if(p[j+3]===255&&x*x+y*y<best){best=x*x+y*y;src=j}}
 if(src===i)p.fill(0,i,i+4);else p.set(p.slice(src,src+3),i)
 }}
 g.putImageData(d,0,0);A[n]=c;save(n,c)
}
let c,g;
function begin(w=720,h=1600){c=C(w,h);g=c.getContext('2d');g.imageSmoothingQuality='high'}
function grad(x,y,u,v,...colors){let t=g.createLinearGradient(x,y,u,v);colors.forEach((s,i)=>t.addColorStop(i/(colors.length-1),s));return t}
function box(x,y,w,h,r,col,shadow=0){g.save();if(shadow){g.shadowColor='#302D5625';g.shadowBlur=shadow*2;g.shadowOffsetY=shadow}g.fillStyle=col;g.beginPath();g.roundRect(x,y,w,h,r);g.fill();g.restore()}
function label(s,x,y,size,color=ink,weight=700){g.fillStyle=color;g.font=weight+' '+size+'px "Noto Sans"';g.textAlign='center';g.textBaseline='middle';g.fillText(s,x,y)}
function pic(im,x,y,s,h=s){g.drawImage(im,x-s/2,y-h/2,s,h)}
function bg(){begin();box(0,0,720,1600,0,grad(0,0,200,1600,'#E1F7F1','#F3F6FF','#E8E4FA'))}
function action(s,y,w=504){box(360-w/2,y-54,w,118,60,'#6BBD95',8);box(360-w/2,y-58,w,114,58,grad(0,y-58,0,y+56,'#B3EACB','#91DCA6'));label(s,360,y,42)}
const colors=['#FF7079','#FF922C','#FFCE32','#94CF51','#20BEB4','#389FF1','#AC69DA','#ED427E'];
function tint(im,col,body=false){
 let t=C(im.width,im.height),b=t.getContext('2d');b.drawImage(im,0,0);
 let d=b.getImageData(0,0,t.width,t.height),p=d.data;
 for(let i=0;i<p.length;i+=4){
 if(!p[i+3])continue;
 let a=body?Math.min(1,Math.max(0,(p[i]-p[i+1]-35)/45)):1;
 for(let k=0;k<3;k++){
 let v=parseInt(col.slice(1+2*k,3+2*k),16),base=[255,112,121][k],diff=p[i+k]-base;
 p[i+k]=p[i+k]*(1-a)+a*(v+(p[i+1]-112)*.8+diff*.2)
 }}
 b.putImageData(d,0,0);return t
}
const cache={};
function spool(x,y,s,col,f=0){
 const body=cache[col]??=tint(A['spool-empty'],col,true);
 pic(body,x,y,s);
 if(f>0){g.save();g.translate(x-s/2,y-s/2);g.scale(s/176,s/176);
 g.beginPath();const turns=4*Math.min(1,f),whole=Math.floor(turns);g.rect(0,136-22*whole,176,22*whole);if(turns>whole)g.roundRect(35,114-22*whole,106*(turns-whole),22,11);g.clip();
 pic(cache['wrap'+col]??=tint(A.wrap,col),88,88,176);g.restore()}
}
begin(176,176);
for(let i=0;i<4;i++){let y=48+i*22;box(35,y,106,22,11,grad(35,y,39,y+20,'#FF969C','#FF7079','#DB495D'));box(35,y,106,22,11,grad(35,y,141,y,'#78234429','#FFFFFF15','#78234440'))}
A.wrap=c;save('wrap',c);begin(176,176);spool(88,88,176,colors[0],1);save('spool-full',c);
function board(a,x,y){
 const n=Math.round(1/a.cell_size),s=Math.floor(640/n),w=n*s;
 const pal=a.palette.map(p=>'#'+p.toString(16).padStart(6,'0'));
 const tiles=pal.map(col=>{
 const t=C(s),b=t.getContext('2d');b.imageSmoothingQuality='high';b.fillStyle=col;b.fillRect(0,0,s,s);
 if(s>=8){b.globalAlpha=.54;b.drawImage(tint(A.coral,col),0,0,s,s)}
 else{b.fillStyle="#FFFFFF17";for(let j=1;j<4;j++)b.fillRect(4-j,j,1,1);b.fillStyle="#302D5610";b.fillRect(1,1,1,1);b.fillRect(3,3,1,1)}
 return t});
 a.stitches.forEach((k,i)=>g.drawImage(tiles[k],x+(640-w)/2+i%n*s,y+(640-w)/2+Math.floor(i/n)*s))
}
function icon(menu){
 box(598,36,84,84,32,'#FFFFFF',5);
 if(menu){for(let i=-1;i<=1;i++)box(620,75+i*13,40,6,3,ink)}
 else{for(let i=0;i<3;i++){let y=62+i*16;box(619,y-2,42,4,2,ink);box(i===1?640:626,y-6,12,12,6,ink)}}
}
function home(){
 bg();icon(false);
 label('Thread',222,267,82);label('Bloom',490,267,82,'#C34D73');
 box(125,469,470,510,78,'#FFF4E0',15);
 g.save();g.translate(360,656);g.rotate(-.16);spool(0,0,258,colors[0],1);g.restore();
 pic(A.teal,220,590,54);pic(A.gold,502,715,62);pic(A.violet,488,530,42);
 label('Уровень 4',360,875,54);
 action('Играть',1400)
}
home();save('home',c);
bg();box(50,232,620,945,62,'#FFF9F0',18);label('Настройки',360,336,52);label('Язык',360,437,32,'#48476C');
for(const [i,t] of ['Системный','Русский','English'].entries()){
 let y=544+208*i;box(88,y-72,544,144,48,i===0?'#B3EACB':'#FFFFFF',5);label(t,360,y,38);
 if(!i){box(526,y-19,38,38,19,ink);box(537,y-8,16,16,8,'#FFFFFF')}
}
action('Назад',1400,448);save('settings',c);
for(const [name,a] of Object.entries(levels)){
 bg();icon(true);label('Уровень '+({bloom:1,leaf:2,butterfly:4})[name],360,78,36);
 box(24,140,672,672,30,'#FFF9F0',7);board(a,40,156);
 for(let i=0;i<a.slots;i++)pic(A.vacant,360+(i-(a.slots-1)/2)*80,880,80);
 for(let i=0;i<a.rack.length;i++){
 let x=80+i%8*80,y=978+Math.floor(i/8)*80,q=a.queues[i].length;
 pic(A[i<8?'available':'locked'],x,y,80);
 if(q)pic(A.hole,x,y,72);
 spool(x,y,68,'#'+a.palette[a.rack[i]].toString(16).padStart(6,'0'));
 if(q){box(x+5,y+5,30,30,14,ink);label(q,x+20,y+20,20,'#FFF4E0')}
 }
 save(name==='butterfly'?'game':'density-'+name,c)
}
begin(840,650);box(0,0,840,650,0,'#F3F6FF');
for(let i=0;i<4;i++){let x=120+200*i;spool(x,115,176,colors[0],i/3);pic(A[['available','locked','vacant','hole'][i]],x,315,176);if(i<2)spool(x,315,142,colors[5]);if(i===3){box(x+28,344,52,52,24,ink);label(7,x+54,370,32,'white')}}
'coral orange gold leaf teal blue violet berry'.split(' ').forEach((n,i)=>pic(A[n],70+100*i,470,92));
pic(A.button,270,575,190,139);pic(A.panel,560,575,170,125);save('preview',c);
return out
})({assets,levels});
for(let [n,data] of Object.entries(results))fs.writeFileSync(dir+n+'.png',Buffer.from(data,'base64'));
})()
