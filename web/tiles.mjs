// One numbered fixture for the native PNG renderer, WASM request planner and browser.
import assert from 'node:assert/strict'
import {execFile} from 'node:child_process'
import {promisify} from 'node:util'
import {mkdtempSync,unlinkSync,rmdirSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {writeTiles,pixel} from '../fixtures/xyz.mjs'
import {tileServer} from './tile-server.mjs'

export async function verifyTiles(exe,m,call) {
  const bytes=256*256*4
  const plan=(w,h,time=0,done=[])=>call('tilePlan',w,h,time,done)
  const stats=()=>call('tileStats')
  const reset=()=>call('tileReset')
  m.reset(0,0,1)
  call('tileInit',4,4*bytes,2,2)
  const first=plan(960,600)
  assert.equal(first.start.length,2)
  const second=plan(960,600,1,first.start.map(([id])=>[id,bytes]))
  const warm=plan(960,600,2,second.start.map(([id])=>[id,bytes]))
  const keys=new Map([...first.start,...second.start].map(([id,z,x,y])=>[id,2*y+x]))
  assert.deepEqual([...keys.values()].sort(),[0,1,2,3])
  assert.equal(warm.draw.length,8)
  assert.equal(stats().bytes,4*bytes)
  assert.equal(plan(1536,512).draw.length,12)
  assert.equal(stats().started,4)
  const run=(...args)=>promisify(execFile)(exe,args,{encoding:'buffer',maxBuffer:4*1024*1024,windowsHide:true,timeout:45000})
  const dir=mkdtempSync(join(tmpdir(),'eonloci-xyz-'))
  try {
    if(!process.env.MAP_TILES)writeTiles(dir)
    const template=join(process.env.MAP_TILES||dir,'{z}','{x}','{y}.png')
    const {stdout:rgba}=await run('--rgba','--xyz',template)
    assert.equal(rgba.length,960*600*4)
    const expected=Buffer.alloc(rgba.length,255)
    for(const [id,u,v,size,left,top,side] of warm.draw){
      assert.deepEqual([u,v,size,side],[0,0,1,256])
      for(let y=0;y<256;y++)for(let x=0;x<256;x++){
        if(left+x>=0 && left+x<960)expected.set(pixel(keys.get(id),x,y),4*(960*(top+y)+left+x))
      }
    }
    assert(rgba.equals(expected),'numbered XYZ frame differs')
    assert.match((await run('--smoke','--xyz',template)).stdout.toString(),/started: 4, retries: 0/)
    await assert.rejects(run('--smoke','--xyz',template,'--tile-cache-bytes',String(bytes)),e=>/failed: 3/.test(e.stderr))
    console.log('XYZ numbered frame OK: 576000 pixels, 4 requests, 8 placements, 12 on a wider view')
    if(process.platform==='win32'){
      const server=await tileServer()
      try{
        const request=source=>run('--smoke','--xyz',server.base+'/'+source+'/{z}/{x}/{y}.png','--tile-concurrency','2')
        const count=source=>server.requests.filter(r=>r.source===source).length
        const info=(await request('retry')).stdout.toString()
        assert.match(info,/started: 8, retries: 4/)
        assert.equal(count('retry'),8)
        assert(server.peak()<=2)
        for(const [name,n] of [['missing',4],['busy',12],['broken',4],['large',4]]){
          await assert.rejects(request(name),e=>/failed: 4/.test(e.stderr))
          assert.equal(count(name),n)
        }
        console.log('Windows loopback OK: concurrency, retry, 404, exhausted 503, invalid and oversize PNG')
      }finally{server.close()}
    }
  }finally{
    if(!process.env.MAP_TILES){
      for(const x of ['0','1']){
        for(const y of ['0','1'])unlinkSync(join(dir,'1',x,y+'.png'))
        rmdirSync(join(dir,'1',x))
      }
      rmdirSync(join(dir,'1'))
    }
    rmdirSync(dir)
  }

  reset()
  const old=plan(256,256).start
  const empty=plan(0,0)
  assert.equal(empty.cancel.length,2)
  const next=plan(256,256,0,old.map(([id])=>[id,bytes]))
  assert.equal(stats().stale,2)
  assert.equal(next.draw.length,0)
  reset()
  const fresh=plan(256,256,0,next.start.map(([id])=>[id,bytes]))
  assert.equal(stats().stale,2)
  const pending=plan(256,256,10,fresh.start.map(([id])=>[id,0,500]))
  assert.equal(pending.start.length,2)
  const failed=plan(256,256,11,pending.start.map(([id])=>[id,0,null]))
  assert.equal(failed.delay,499)
  assert.equal(failed.failed.length,2)
  assert.equal(plan(256,256,509).start.length,0)
  assert.equal(plan(256,256,510).start.length,2)
  reset()
  assert.equal(stats().active+stats().bytes,0)
  console.log('WASM XYZ cancellation, stale results, delayed retries and cleanup OK')
}
