const sharp=require('sharp'),fs=require('fs'),assert=require('node:assert/strict')
;(async()=>{
 const png=fs.readdirSync(__dirname).filter(n=>n.endsWith('.png'))
 assert.equal(png.length,11)
 for(const name of png){
  const {data,info:{width:w,height:h,channels}}=await sharp(__dirname+'/'+name).raw().toBuffer({resolveWithObject:true})
  assert.equal(channels,4,name)
  let opaque=0,partial=0
  for(let i=0;i<data.length;i+=4){
   let x=i/4%w,y=Math.floor(i/4/w),a=data[i+3]
   if(!x||!y||x===w-1||y===h-1)assert.equal(a,0,name)
   if(!a)assert.equal(data[i]+data[i+1]+data[i+2],0,name)
   else if(a===255)opaque++
   else partial++
  }
  assert(opaque&&partial,name)
 }
 for(const name of ['game','home','parts','spools']){
  let {width,height}=await sharp(__dirname+'/'+name+'.jpg').metadata()
  assert.deepEqual([width,height],[720,1600])
 }
 for(let count=5;count<=8;count++){
  let first=360-(count-1)*40
  assert(first>=40 && first+80*(count-1)<=680)
 }
 console.log('11 RGBA assets, four 720x1600 reviews and slot fit OK')
})()
