const fs=require('fs'),{createCanvas,ImageData}=require('@napi-rs/canvas'),sharp=require('sharp'),assert=require('node:assert/strict')
const file=fs.openSync(process.argv[2],'r'),frame=Buffer.alloc(205*312*4)
const sheet=createCanvas(720,1600),g=sheet.getContext('2d')
const src=createCanvas(205,312),small=createCanvas(41,63)
function label(y,s,size,col){g.fillStyle=col;g.font='bold '+size+'px "Noto Sans"';g.textAlign='center';g.fillText(s,360,y)}
;(async()=>{
for(let t=0;t<=480;t++){
 assert.equal(fs.readSync(file,frame),frame.length)
 const mini=await sharp(frame,{raw:{width:205,height:312,channels:4}}).resize(41,63,{fit:'fill',kernel:'linear'}).raw().toBuffer()
 for(let j=0;j<mini.length;j+=4)if(mini[j+3]<4||j<164||j>=164*62||j%164===0||j%164===160)mini.fill(0,j,j+4)
 if(t%120===0){
 const n=String(t/120*25).padStart(3,'0')
 for(const [suffix,buf] of [['',frame],['-63',mini]])assert(buf.equals(await sharp(n+suffix+'.png').raw().toBuffer()))
 }
 src.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(frame),205,312),0,0)
 small.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(mini),41,63),0,0)
 for(let row=0;row<2;row++){
 const y=row*800,fg=row?'#fff6e6':'#471022'
 g.fillStyle=row?'#471022':'#fff6e6';g.fillRect(0,y,720,800)
 label(y+78,Math.round(t/4.8)+' %',40,fg)
 g.drawImage(src,206,y+118,308,468)
 g.drawImage(small,340,y+640)
 label(y+752,'41 × 63 px',23,fg)
 }
 if(!process.stdout.write(sheet.data()))await new Promise(r=>process.stdout.once('drain',r))
}
})()
