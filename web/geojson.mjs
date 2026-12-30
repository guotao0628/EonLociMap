// Run from parity.mjs with the same release binaries used for the demo.
import assert from 'node:assert/strict'
import {execFileSync,spawnSync} from 'node:child_process'
import {mkdtempSync,readFileSync,rmdirSync,unlinkSync,writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'

export function verifyGeoJSON(exe,m,call) {
  const scene=process.env.MAP_SCENE || 'fixtures/dateline.geojson'
  const data=JSON.parse(readFileSync(scene))
  const probes=JSON.parse(readFileSync('fixtures/probes.json'))
  const invalid=JSON.parse(readFileSync('fixtures/invalid-geometries.json'))
  const w=960,h=600
  for(const l of call('list'))call('remove',l.name)
  call('add','file',data)
  call('fit','file',w,h)
  const view=()=>[m.value(0),m.value(1),m.value(2)]
  const saved=view()
  assert(Math.abs(Math.abs(saved[0])-180)<1e-8 && Math.abs(saved[1])<1e-8)
  const scale=268/Math.asinh(Math.tan(3*Math.PI/180))
  const project=(lon,lat)=>[(lon<0?lon+180:lon-180)*Math.PI/180*scale,
     -Math.asinh(Math.tan(lat*Math.PI/180))*scale]
  const raster=()=>{
    const ptr=m.overlay(w,h)
    return Buffer.from(new Uint8Array(m.memory.buffer,ptr,w*h*4))
  }
  const first=raster()
  const native=execFileSync(exe,['--rgba',scene],{windowsHide:true,maxBuffer:w*h*4+1024})
  assert.equal(native.length,first.length)
  const checkProbes=()=>{
    for(const [lon,lat,i] of probes) {
      const [x,y]=project(lon,lat)
      const hit=call('pick',x,y)
      const k=4*(Math.floor(300+y)*w+Math.floor(480+x))
      assert.equal(first[k+3]>0,i!==null,'WASM pixel at '+[lon,lat])
      assert.equal(native[k]!==255,i!==null,'Windows pixel at '+[lon,lat])
      const f=data.features[i]
      assert.deepEqual(hit,i===null?null:{index:i,layer:'file',type:f.geometry.type,id:f.id,properties:f.properties})
    }
  }
  checkProbes()
  // Windows draws onto white. Compare coverage with the transparent WASM overlay.
  let coverage=0,changed=0
  for(let i=0;i<first.length;i+=4) {
    const ink=native[i]<245, overlay=first[i+3]>12
    coverage+=Number(ink)
    changed+=Number(ink!==overlay)
  }
  assert(coverage>1000 && changed<coverage*0.005,'GeoJSON coverage '+changed+'/'+coverage)
  const before=call('list')
  const dir=mkdtempSync(join(tmpdir(),'eonloci-geo-')),file=join(dir,'batch.geojson')
  try {
    for(const [label,geometry] of Object.entries(invalid)) {
      const batch={type:'FeatureCollection',features:[data.features[0],{type:'Feature',geometry}]}
      writeFileSync(file,JSON.stringify(batch))
      const result=spawnSync(exe,['--smoke',file],{encoding:'utf8',windowsHide:true})
      if(result.error)throw result.error
      assert.equal(result.status,1,label)
      assert.match(result.stderr,/feature 1/,label)
      assert.throws(()=>call('add','trial',batch),/feature 1/,label)
      assert.deepEqual(call('list'),before)
      assert.deepEqual(view(),saved)
      assert(raster().equals(first),label)
    }
  } finally {
    unlinkSync(file)
    rmdirSync(dir)
  }
  call('add','trial',data.features[0])
  const at=()=>call('pick',...project(177,2)).layer
  assert.equal(at(),'trial')
  call('visible','trial',false)
  assert.equal(at(),'file')
  call('visible','trial',true)
  call('move','trial',0)
  assert.equal(at(),'file')
  assert.throws(()=>call('move','trial',2))
  assert.throws(()=>call('style','file',{fill:'#ff0000',width:0}))
  call('remove','trial')
  assert(raster().equals(first))
  checkProbes()
  console.log('GeoJSON Windows/WASM OK',{features:data.features.length,probes:probes.length,
    rejected:Object.keys(invalid).length,coverage,changed,view:saved})
}
