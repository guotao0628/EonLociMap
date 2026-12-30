import {verifyTiles} from './tiles.mjs'
// Compare the release executable's offscreen frame and the WASM frame.
import {verifyGeoJSON} from './geojson.mjs'
import {readFileSync,writeFileSync} from 'node:fs'
import {execFileSync} from 'node:child_process'
import assert from 'node:assert/strict'
const exe = process.env.MAP_EXE || 'target/release/eonloci-map'+(process.platform==='win32'?'.exe':'')
const binary = readFileSync(process.env.MAP_WASM || 'target/wasm32-unknown-unknown/release/eonloci_wasm.wasm')
const {instance:{exports:m}}=await WebAssembly.instantiate(binary)
const run=(...args)=>execFileSync(exe,args,{maxBuffer:4*1024*1024,windowsHide:true})
function call(...args){
  const b=Buffer.from(JSON.stringify(args))
  const ptr=m.input(b.length)
  new Uint8Array(m.memory.buffer,ptr,b.length).set(b)
  const result=m.command()
  const r=JSON.parse(Buffer.from(m.memory.buffer,result,m.output_len()).toString())
  if(r.error)throw Error(r.error)
  return r.value
}
assert.match(run('--smoke').toString(),/station=3/)
call('demo')
assert.deepEqual(call('list').map(l=>[l.name,l.count]),[['park',1],['route',1],['stops',5]])
assert.equal(call('pick',-35,66).id,3)
const w=960,h=600
const native=run('--rgba')
assert.equal(native.length,w*h*4)
const ptr=m.frame(w,h,false)
const web=Buffer.from(m.memory.buffer,ptr,native.length)
let changed=0,peak=0,sum=0
for(let i=0;i<native.length;i+=4){
  let diff=0
  for(let c=i;c<i+4;c++){
    const d=Math.abs(native[c]-web[c])
    diff=Math.max(diff,d)
    sum+=d
  }
  if(diff)changed++
  peak=Math.max(peak,diff)
}
console.log({width:w,height:h,station:3,changed,peak,mean:sum/native.length})
if(process.env.MAP_EVIDENCE){
  for(const [name,frame] of [['native',native],['wasm',web]])
    writeFileSync(process.env.MAP_EVIDENCE+'/'+name+'.rgba',frame)
}
const pixel=(buf,x,y)=>buf.subarray((y*w+x)*4,(y*w+x+1)*4)
for(const [x,y] of [[445,366],[180,426],[750,182],[480,300],[0,0]])
  assert.deepEqual(pixel(native,x,y),pixel(web,x,y))
assert.ok(changed<=w*h*0.005 && sum/native.length<0.05,'Raster mismatch exceeds edge tolerance')
verifyGeoJSON(exe,m,call)
await verifyTiles(exe,m,call)
