const {writeFileSync}=require('node:fs')
const assert=require('node:assert/strict')
const {join}=require('node:path')

module.exports=async function verifyXYZ(browser,dpr,js,wasm){
 const {tileServer}=await import('./tile-server.mjs')
 const server=await tileServer({
   '/':['text/html','<canvas style="width:960px;height:600px"></canvas>'],
   '/map.js':['text/javascript',js],'/map.wasm':['application/wasm',wasm]
 })
 const page=await browser.newPage({deviceScaleFactor:dpr,viewport:{width:1100,height:800}})
 const errors=[]
 page.on('pageerror',e=>errors.push(e.message))
 try{
   await page.goto(server.base+'/')
   const summary=await page.evaluate(async()=>{
     const {createMap}=await import('/map.js')
     const bytes=await (await fetch('/map.wasm')).arrayBuffer()
     const c=document.querySelector('canvas')
     const color=(x,y)=>Array.from(c.getContext('2d').getImageData(x,y,1,1).data).join()
     const issues=[]
     const tpl=name=>'/'+name+'/{z}/{x}/{y}.png'
     const make=(name,options={})=>createMap(c,bytes,{
        center:[0,0],zoom:1,xyz:tpl(name),tileOptions:{concurrency:2,...options},onError:u=>issues.push(u)
     })
     const tick=()=>new Promise(resolve=>requestAnimationFrame(resolve))
     const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms))
     const check=(b,label)=>{if(!b)throw Error(label)}
     let map=await make('retry')
     const wait=async(test,label)=>{
        const until=performance.now()+20000
        do{
          await tick()
          if(test(map.tileStats()))return
        }while(performance.now()<until)
        throw Error(label+' '+JSON.stringify(map.tileStats()))
     }
     const idle=s=>!s.active&&!s.queued
     await wait(s=>idle(s)&&s.ready===4,'temporary errors')
     const retry=map.tileStats()
     check(retry.started===8&&retry.retries===4&&issues.length===0&&retry.bytes===1048576,'retry accounting')
     check(color(250,80)==='40,115,166,255' && color(762,80)===color(250,80),'horizontal wrap')
     check(color(200,10)==='0,0,0,0','outside world')
     const png=c.toDataURL().split(',')[1]
     map.reset()
     await tick()
     check(map.tileStats().started===8,'warm redraw should be free')
     map.addGeoJSON('pin',{type:'Point',coordinates:[0,0]})
     check(map.pick(480,300)?.layer==='pin','vector on top')
     map.setXYZ(tpl('slow'))
     await wait(s=>s.active===2,'start old source')
     map.setXYZ(tpl('alt'))
     await wait(s=>idle(s)&&s.ready===4,'switch')
     await sleep(800)
     check(color(250,80)==='115,166,40,255' && map.pick(480,300)?.layer==='pin','old response after switch')
     map.refreshXYZ()
     await wait(s=>idle(s)&&s.ready===4,'refresh')
     map.setXYZ(tpl('missing'))
     await wait(s=>idle(s)&&s.failed===4,'404')
     check(issues.length===4 && map.tileStats().retries===0,'permanent error')
     map.setXYZ(tpl('parent'))
     await wait(s=>idle(s)&&s.ready===4,'load parents')
     map.zoom(1)
     await wait(s=>idle(s)&&s.failed>0,'child failure')
     check(color(40,70)==='40,115,166,255','parent crop')
     map.setXYZ(tpl('pan'))
     map.zoom(2)
     await wait(s=>s.active===2,'start pan')
     for(let i=0;i<28;i++)c.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight'}))
     await wait(s=>s.cancelled>0,'pan cancellation')
     map.setBlank(true)
     await wait(s=>idle(s),'hidden')
     const paused=map.tileStats()
     map.setBlank(false)
     await wait(s=>s.active>0,'resume')
     map.destroy()
     map.destroy()
     const before=issues.length
     map=await make('cap',{maxEntries:1,maxBytes:262144})
     await wait(s=>idle(s)&&s.failed===3,'limited budget')
     const cap=map.tileStats()
     await sleep(500)
     check(cap.bytes===262144&&cap.ready===1&&map.tileStats().started===4,'avoid eviction loop')
     check(issues.length===before+3,'release on destroy')
     map.destroy()
     map=await make('hang',{retries:1,timeoutMs:150})
     await wait(s=>idle(s)&&s.failed===4,'timeout')
     check(map.tileStats().retries===4,'bounded timeout')
     map.setXYZ(null)
     await tick()
     check(map.tileStats().active===0 && map.tileStats().bytes===0,'clear source')
     map.destroy()
     return {retry,cap,cancelled:paused.cancelled,png}
   })
   assert.equal(server.requests.filter(r=>r.source==='retry').length,8)
   assert.equal(server.requests.filter(r=>r.source==='missing').length,4)
   assert.equal(server.requests.filter(r=>r.source==='alt').length,8)
   assert.deepEqual(errors,[])
   if(process.env.MAP_EVIDENCE)writeFileSync(join(process.env.MAP_EVIDENCE,'xyz-dpr'+dpr+'.png'),Buffer.from(summary.png,'base64'))
   console.log('Edge XYZ OK',dpr,'DPR',summary.retry.ready,'recovered',summary.cap.bytes,'capped bytes',summary.cancelled,'cancelled')
 }finally{await page.close();server.close()}
}
