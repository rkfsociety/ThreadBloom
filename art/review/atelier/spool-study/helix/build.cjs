// Fixed maple, precomputed projected winding and a travelling tip. Run from this directory.
const sharp=require('sharp'),fs=require('fs'),assert=require('node:assert/strict')
const {createCanvas:C,loadImage}=require('@napi-rs/canvas')
const W=205,H=312,N=W*H,raw={width:W,height:H,channels:4}
const enc=p=>sharp(p,{raw}).png().toBuffer()
const clamp=x=>Math.min(1,Math.max(0,x))
const {sin,cos,asin,sqrt,PI}=Math
const matte=['#fff6e6','#471022']
;(async()=>{
 const wood=await sharp('../000.png').raw().toBuffer()
 const tex=await sharp('../../yarn.png').raw().toBuffer()
 const layer=Buffer.alloc(N*4),start=new Float32Array(N).fill(2),mask=Buffer.alloc(N),active=[]
 // Protect the curved inner lips and the backing wood at the outer shoulders.
 for(let i=0;i<N;i++){
  const x=i%W,y=i/W|0,u=(x-102)/80
  if(Math.abs(u)>1||y<72-8*u*u||y>258-23*u**4)continue
  const theta=asin(u),s=.5+theta/PI,z=sqrt(1-u*u)
  // Twenty equal turns. Unwrap the visible half cylinder in winding order.
  const pitch=9.48,arc=253-12*u*u,v=(arc-y)/pitch-.5*(s-.5)
  const turn=Math.round(v),r=(turn-v)*2
  if(turn<0||turn>=20)continue
  const a=clamp(80.5-Math.abs(x-102)-.55*r*r)*clamp(1.7-(Math.abs(r)-.9)*8)
  const along=80*theta+turn*PI*160
  const twist=along*1.14+r*4.8+.24*sin(along*.34)
  const grain=tex[((y-40)*229+x+12)*4]/255-.57
  const diffuse=.57+.48*sqrt(1-r*r)-.16*r
  const light=(.65+.37*z-.17*u)*diffuse*(1+.095*cos(twist+grain)+.046*sin(3*twist)+.39*grain)
  const glint=Math.max(0,light-.94)
  const j=i*4
  layer[j]=Math.min(255,Math.round(163*light+glint*37))
  layer[j+1]=Math.round(14*light+glint*90)
  layer[j+2]=Math.round(37*light+glint*86)
  layer[j+3]=Math.round(255*a)
  start[i]=(turn+.012+.976*s)/20
  mask[i]=Math.round(start[i]*255)
  active.push(i)
 }
 fs.writeFileSync('thread.png',await enc(layer))
 await sharp(mask,{raw:{width:W,height:H,channels:1}}).toColourspace('b-w').png().toFile('phase.png')
 const render=f=>{
  const p=Buffer.from(wood)
  for(const i of active){
   const j=i*4,a=layer[j+3]/255*clamp((f-start[i])*850+.5)
   if(!a)continue
   const b=wood[j+3]/255*(1-a)
   for(let k=0;k<3;k++)p[j+k]=Math.round((layer[j+k]*a+wood[j+k]*b)/(a+b))
   p[j+3]=Math.round(255*(a+b))
  }
  return p
 }
 const checks=[],sheet=C(1080,860),g=sheet.getContext('2d')
 for(let row=0;row<2;row++){g.fillStyle=matte[row];g.fillRect(0,row*430,1080,430)}
 const video=process.env.MOVIE?fs.openSync(process.env.MOVIE,'w'):null;let prev=wood,peak=0,fixed=0
 const frames=480
 for(let tick=0;tick<=frames;tick++){
  const p=render(tick/frames)
  let delta=0
  for(let i=0;i<N;i++){
   const j=i*4,x=i%W,y=i/W|0,u=Math.abs(x-102)/80
   if(u>1||y<72-8*u*u||y>258-23*u**4){
    assert.equal(p.readUInt32LE(j),wood.readUInt32LE(j));if(!tick)fixed++
   }
   if(prev.readUInt32LE(j)!==p.readUInt32LE(j))delta++
   for(let k=0;k<4;k++)assert(Math.abs(p[j+k]-wood[j+k])>=Math.abs(prev[j+k]-wood[j+k]))
  }
  peak=Math.max(peak,delta)
  if(tick%120===0){
   const n=tick/120,id=String(n*25).padStart(3,'0'),b=await enc(p)
   const reduced=await sharp(b).resize(41,63,{fit:'fill',kernel:'linear'}).ensureAlpha().raw().toBuffer()
   for(let j=0;j<reduced.length;j+=4)if(reduced[j+3]<4||j<164||j>=164*62||j%164===0||j%164===160)reduced.fill(0,j,j+4)
   const mini=await sharp(reduced,{raw:{width:41,height:63,channels:4}}).png().toBuffer()
   if(!tick)assert((await sharp('../000-63.png').raw().toBuffer()).equals(reduced))
   fs.writeFileSync(id+'.png',b);fs.writeFileSync(id+'-63.png',mini)
   const im=await loadImage(b),small=await loadImage(mini)
   for(let row=0;row<2;row++){
    const x=n*216,y=row*430
    g.drawImage(im,x+5,y+5);g.drawImage(small,x+87,y+320)
    g.fillStyle=matte[1-row];g.font='bold 22px "Noto Sans"';g.textAlign='center';g.fillText(n*25+'%',x+108,y+414)
   }
   checks.push(active.filter(i=>start[i]<tick/frames).length)
  }
  if(video!==null)fs.writeSync(video,p)
  prev=p
 }
 if(video!==null)fs.closeSync(video)
 console.log({fixed,peak,checks})
 fs.writeFileSync('comparison.png',sheet.toBuffer('image/png'))
})()
