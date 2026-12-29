// Run from the repository root after building eonloci-wasm.
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
const bytes=readFileSync('target/wasm32-unknown-unknown/release/eonloci_wasm.wasm')
const {instance:{exports:m}}=await WebAssembly.instantiate(bytes)
function call(...args) {
  const b=Buffer.from(JSON.stringify(args)), addr=m.input(b.length)
  new Uint8Array(m.memory.buffer,addr,b.length).set(b)
  const ptr=m.command()
  const r=JSON.parse(Buffer.from(m.memory.buffer,ptr,m.output_len()).toString())
  if(r.error)throw Error(r.error)
  return r.value
}
call('demo')
assert.deepEqual(call('list').map(l=>l.count),[1,1,5])
assert.equal(call('pick',-35,66).id,3)
call('visible','stops',false)
assert.equal(call('pick',-35,66).layer,'route')
call('move','park',2)
assert.equal(call('pick',-35,66).layer,'park')
call('remove','park')
call('style','route',{stroke:'#ff0000',width:10})
const frame=m.frame(960,600,false)
assert.deepEqual([...new Uint8Array(m.memory.buffer,frame+4*(366*960+445),4)],[255,0,0,255])
assert.throws(()=>call('add','bad',{type:'Point',coordinates:[0,91]}))
call('add','test',{type:'Point',coordinates:[20,40]})
call('fit','test',960,600)
assert.equal(call('pick',0,0).layer,'test')
console.log('WASM vector smoke OK')
