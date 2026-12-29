// Run with Node, sharp and @napi-rs/canvas. All inputs are existing Atelier layers.
const sharp=require('sharp'),assert=require('node:assert/strict')
const {createCanvas:C,loadImage}=require('@napi-rs/canvas')
const dir=__dirname+'/',W=205,H=312,raw={width:W,height:H,channels:4}
const png=p=>sharp(p,{raw}).png().toBuffer()
const fs=require('fs')
function connected(p,w,h){
 const queue=[],seen=new Set()
 let count=0
 for(let i=0;i<w*h;i++)if(p[4*i+3]){count++;if(!queue.length){queue.push(i);seen.add(i)}}
 for(let i of queue)for(let j of [i-w,i+w,i-1,i+1])if(p[4*j+3]&&!seen.has(j)){seen.add(j);queue.push(j)}
 assert.equal(seen.size,count)
 for(let i=0;i<w*h;i++){
 const a=p[4*i+3]
 if(!a)assert.equal(p.readUInt32LE(i*4),0)
 if(!(i%w)||i%w===w-1||i<w||i>=w*(h-1))assert.equal(a,0)
 }
}
;(async()=>{
 const src=await sharp(dir+'../body.png').raw().toBuffer(),body=Buffer.from(src)
 for(let i=0;i<src.length;i+=4){
 const a=src[i+3];if(a>=250)body[i+3]=255;if(!a){body.fill(0,i,i+4);continue}
 // Extend wood chroma into coverage pixels only. Keep edge coverage and close near-opaque pinholes.
 let j=i
 if(a<235){
 let best=Infinity
 for(let y=-4;y<=4;y++)for(let x=-4;x<=4;x++){
 let k=i+4*(y*W+x),dist=x*x+y*y
 if(src[k+3]===255&&dist<best){j=k;best=dist}}
 assert(j!==i)
 }
 let lum=.2126*src[j]+.7152*src[j+1]+.0722*src[j+2]
 let gain=1-.085*Math.max(0,Math.min(1,(lum-156)/76))
 for(let k=0;k<3;k++)body[i+k]=Math.round(src[j+k]*gain)
 }
 const yarn=await sharp(dir+'../yarn.png').extract({left:18,top:25,width:193,height:195}).resize(166,214,{fit:'fill'}).raw().toBuffer()
 const sheets=['transparent','ivory','wine'].map(()=>C(1080,330))
 const phone=C(720,1600),g=phone.getContext('2d')
 const bg=['#00000000','#fff6e6','#471022']
 function label(t,y,size=28){g.fillStyle='#ffe9be';g.font='bold '+size+'px "Noto Sans"';g.textAlign='center';g.fillText(t,360,y)}
 g.fillStyle='#2e0c18';g.fillRect(0,0,720,1600)
 label('ThreadBloom',83,44)
 label('Намотка пряжи',139)
 for(let k=0;k<3;k++){
 const ctx=sheets[k].getContext('2d');ctx.fillStyle=bg[k];ctx.fillRect(0,0,1080,330)
 const top=216+315*k
 g.fillStyle=bg[k];g.fillRect(0,top,720,256)
 if(!k)for(let y=0;y<16;y++)for(let x=0;x<45;x++){g.fillStyle=(x+y)%2?'#dedbd7':'#f1efeb';g.fillRect(x*16,top+y*16,16,16)}
 }
 label('Игровой размер · 63 px',1210)
 for(let k=1;k<=2;k++){g.fillStyle=bg[k];g.fillRect(0,1240+(k-1)*126,720,115)}
 const large=[],small=[]
 let previous=body
 for(let n=0;n<5;n++){
 const f=n/4,p=Buffer.from(body)
 for(let y=0;y<H;y++)for(let x=0;x<W;x++){
 let i=(y*W+x)*4,u=(x-102)/81
 const bottom=262-15*u*u,top=bottom-193*f
 if(f&&Math.abs(u)<=1&&y>=top-1&&y<=bottom+1){
 const dx=Math.max(0,Math.abs(x-102)-72),dy=Math.max(0,9-Math.min(y-top,bottom-y))
 const cov=Math.min(1,9.5-Math.hypot(dx,dy))
 if(cov>0){
 const j=((y-50)*166+x-19)*4
 
 const a=cov*yarn[j+3]/255
 const under=body[i+3]/255*(1-a),alpha=a+under; p[i+3]=Math.round(255*alpha);for(let k=0;k<3;k++)p[i+k]=alpha?Math.round((body[i+k]*under+a*yarn[j+k])/alpha):0
 }}
 assert(p[i+3]>=body[i+3])
 if(y<53||y>263||Math.abs(u)>1)assert(p.readUInt32LE(i)===body.readUInt32LE(i))
 if(previous[i]!==body[i]&&y>bottom-193*(f-.25)+10)assert.equal(previous.readUInt32LE(i),p.readUInt32LE(i))
 }
 connected(p,W,H);previous=p
 const b=await png(p),name=String(n*25).padStart(3,'0')
 fs.writeFileSync(dir+name+'.png',b)
 // Premultiplied area reduction without a coloured matte or ringing.
 const reduced=await sharp(b).resize(41,63,{fit:'fill',kernel:'linear'}).ensureAlpha().raw().toBuffer()
 for(let j=0;j<reduced.length;j+=4)if(reduced[j+3]<4||j<164||j>=164*62||j%164===0||j%164===160)reduced.fill(0,j,j+4)
 connected(reduced,41,63)
 const mini=await sharp(reduced,{raw:{width:41,height:63,channels:4}}).png().toBuffer()
 fs.writeFileSync(dir+name+'-63.png',mini)
 large.push(b);small.push(mini)
 const im=await loadImage(b),thumb=await loadImage(mini)
 const x=88+n*136
 g.fillStyle='#ffe9be';g.font='bold 24px "Noto Sans"';g.fillText(n*25+'%',x,196)
 for(let k=0;k<3;k++){
 sheets[k].getContext('2d').drawImage(im,n*216+5,9)
 g.drawImage(im,x-68,242+k*315,136,207)
 if(k)g.drawImage(thumb,x-20,1266+(k-1)*126)
 }
 g.fillStyle='#ffe9be';g.fillText(n*25+'%',x,1543)
 }
 for(let list of [large,small]){
 const alphas=await Promise.all(list.map(b=>sharp(b).extractChannel(3).raw().toBuffer()))
 for(let a of alphas){const w=a.length===W*H?W:41; const rows=w===W?49:9; assert(a.subarray(0,w*rows).equals(alphas[0].subarray(0,w*rows)));assert(a.subarray(-w*rows).equals(alphas[0].subarray(-w*rows)))}
 }
 for(const [k,s] of sheets.entries())fs.writeFileSync(dir+['transparent','ivory','wine'][k]+'.png',s.toBuffer('image/png'))
 fs.writeFileSync(dir+'phone.png',phone.toBuffer('image/png'))
 console.log('5 full and 5 reduced flange masks identical within each size. Connected silhouettes and clean margins.')
})()
