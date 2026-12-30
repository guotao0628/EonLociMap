// Run from the repository root after the release builds. Paths can refer
// to a baseline build compiled with the same native example.
import {readFileSync, writeFileSync, mkdtempSync, unlinkSync, rmdirSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir,cpus} from 'node:os'
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import assert from 'node:assert/strict'

const [,,output='points.json',exe='target/release/examples/points'+(process.platform==='win32'?'.exe':''),wasm='target/wasm32-unknown-unknown/release/eonloci_wasm.wasm',runs='5']=process.argv
const geo={type:'FeatureCollection',features:Array.from({length:10000},(_,id)=>({
  type:'Feature',id,geometry:{type:'Point',coordinates:[(id%100-50)/20,(Math.floor(id/100)-50)/20]},
  properties:{station:id}
}))}
const bytes=readFileSync(wasm)
const digest=b=>createHash('sha256').update(b).digest('hex')
const fixture=JSON.stringify(geo)
const result={node:process.version,cpu:cpus()[0].model.trim(),platform:process.platform,
  wasmSha256:digest(bytes),fixtureSha256:digest(fixture),windows:[],wasm:[]}
const mod=await WebAssembly.compile(bytes)
async function benchWasm(){
  const {exports:m}=await WebAssembly.instantiate(mod)
  function call(...args){
    const buf=Buffer.from(JSON.stringify(args))
    const p=m.input(buf.length)
    new Uint8Array(m.memory.buffer,p,buf.length).set(buf)
    const q=m.command()
    const r=JSON.parse(Buffer.from(m.memory.buffer,q,m.output_len()).toString())
    if(r.error)throw Error(r.error)
    return r.value
  }
  m.reset(0,0,12)
  const start=performance.now()
  call('add','grid',geo,null)
  const load=performance.now()-start
  assert.equal(call('list')[0].count,10000)
  function sample(f,n){
    for(let i=0;i<20;i++) f(i)
    return Array.from({length:n},(_,i)=>{
      const t=performance.now()
      f(i)
      return performance.now()-t
    })
  }
  const render=sample(i=>{m.pan(i%20<10?3:-3,0);m.overlay(960,600)},120)
  const hit=sample(()=>assert.equal(call('pick',0,0).id,5050),300)
  const miss=sample(()=>assert.equal(call('pick',64,64),null),300)
  const peak=m.memory.buffer.byteLength
  const ptr=m.overlay(960,600)
  const frame=digest(Buffer.from(m.memory.buffer,ptr,960*600*4))
  return {render,hit,miss,load,peak,frame}
}
const dir=mkdtempSync(join(tmpdir(),'eonlocimap-'))
const file=join(dir,'points.json')
writeFileSync(file,fixture)
try {
  for(let i=0;i<Number(runs);i++){
    result.windows.push(JSON.parse(execFileSync(exe,[file],{windowsHide:true})))
    result.wasm.push(await benchWasm())
  }
} finally {unlinkSync(file);rmdirSync(dir)}
const quantile=(a,p)=>a.sort((x,y)=>x-y)[Math.ceil(a.length*p)-1]
result.summary={}
for(const target of ['windows','wasm']){
  const samples=result[target], s=result.summary[target]={}
  for(const metric of ['render','hit','miss','load']){
    const times=samples.flatMap(x=>x[metric])
    s[metric]=[0.5,0.95].map(p=>+quantile(times,p).toFixed(6))
  }
  s.peakBytes=Math.max(...samples.map(x=>x.peak))
}
writeFileSync(output,JSON.stringify(result)+'\n')
console.log(result.summary,result.wasm[0].frame)
