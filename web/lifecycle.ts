// Browser-side assertions. The driver supplies real pointer sequences in Edge.
import {createMap, type MapView, type Options} from './map.js'

const canvas=document.querySelector('canvas')!
const frame=()=>new Promise<void>(done=>requestAnimationFrame(()=>done()))
async function settle(){await frame();await frame();await frame()}
function check(ok:unknown,label:string){
  if(!ok)throw new Error('Lifecycle: '+label)
}
async function rejects(p:Promise<MapView>,pattern:RegExp){
  try { (await p).destroy() } catch(e){check(pattern.test(String(e)),String(e));return}
  throw new Error('Expected rejection '+pattern)
}
function throws(fn:()=>unknown){
  try{fn()}catch(e){return String(e).includes('Map destroyed')}
  return false
}
async function until(condition:()=>boolean,label:string){
  const limit=performance.now()+8000
  while(!condition()){
    if(performance.now()>limit)throw new Error(label)
    await frame()
  }
}

export async function verifyHost(){
  const bytes=await (await fetch('/map.wasm')).arrayBuffer()
  canvas.width=310
  canvas.height=180
  canvas.style.setProperty('touch-action','pan-y','important')
  const mount=(options:Options={})=>createMap(canvas,bytes,options)
  const before=new AbortController()
  before.abort()
  await rejects(mount({signal:before.signal}),/AbortError/)
  await rejects(createMap(canvas,new Uint8Array([0,1])),/CompileError/)
  await rejects(mount({xyz:'/missing'}),/template/)
  const locked=document.createElement('canvas')
  locked.getContext('bitmaprenderer')
  await rejects(createMap(locked,bytes),/2D context/)
  const control=new AbortController()
  const pending=mount({signal:control.signal})
  const duplicate=rejects(mount(),/already/)
  control.abort()
  const replacement=mount()
  await rejects(pending,/AbortError/)
  await duplicate
  const active=await replacement
  await rejects(mount(),/already/)
  await settle()
  check(active.pick(445,366)?.id===3,'replacement lost ownership')
  const other=document.createElement('canvas')
  other.style.cssText='width:320px;height:240px'
  document.body.append(other)
  const second=await createMap(other,bytes,{blank:true})
  second.addGeoJSON('p',{type:'Point',coordinates:[120,30]})
  active.destroy()
  check(second.pick(160,120)?.layer==='p','isolated instances')
  second.destroy()
  check(!other.hasAttribute('width')&&!other.hasAttribute('height'),'absent attributes restored')
  other.remove()

  let callbacks=0
  const count=()=>{callbacks++}
  const held:MapView[]=[]
  let late=0
  for(let i=0;i<100;i++){
    const owner=new AbortController()
    const view=await mount({signal:owner.signal,onView:count,onPick:count,onError:count,blank:true})
    const started=callbacks
    await frame()
    check(callbacks>started,'mount must render before teardown')
    view.resize()
    view.zoom(1)
    if(i%2)owner.abort()
    else view.destroy()
    view.destroy()
    owner.abort()
    held.push(view)
    const snapshot=callbacks
    const key=new KeyboardEvent('keydown',{key:'ArrowRight',cancelable:true})
    canvas.dispatchEvent(key)
    check(!key.defaultPrevented,'listener after teardown')
    await frame()
    late+=callbacks-snapshot
  }
  await settle()
  check(late===0 && held.every(v=>throws(v.reset)&&throws(v.resize)&&throws(v.tileStats)),'stale handles')
  check(canvas.width===310&&canvas.height===180&&canvas.style.touchAction==='pan-y'&&
    canvas.style.getPropertyPriority('touch-action')==='important','restore host properties')

  let views=0
  const map=await mount({onView(){views++}})
  await settle()
  const prev=views
  for(let i=0;i<30;i++)map.resize()
  await frame()
  check(views===prev+1,'coalesce resize')
  for(const dimension of ['height','width'] as const){
    const old=canvas.style[dimension]
    canvas.style[dimension]='0px'
    const oldViews=views
    map.resize()
    await settle()
    check(canvas[dimension]===0 && map.pick(0,0)===null && views===oldViews,'suspend zero '+dimension)
    const event=new WheelEvent('wheel',{deltaY:-2,cancelable:true})
    canvas.dispatchEvent(event)
    check(!event.defaultPrevented,'zero viewport ignored wheel')
    canvas.style[dimension]=old
    await settle()
    check(map.pick(445,366)?.id===3 && views>oldViews,'resume '+dimension)
  }
  canvas.style.display='none'
  await settle()
  check(!canvas.width && !canvas.height,'hidden')
  canvas.style.display='block'
  await settle()
  check(map.pick(445,366)?.id===3,'reappear')
  canvas.style.width='8192px'
  map.resize()
  await settle()
  check(canvas.width===4096 && map.pick(4026,366)?.id===3,'capped width')
  map.zoom(2,-70,66)
  await frame()
  check(map.pick(4026,366)?.id===3,'scaled zoom anchor')
  canvas.style.width='960px'
  map.reset()
  canvas.style.touchAction='pan-x'
  map.destroy()
  check(canvas.style.touchAction==='pan-x','preserve host changes')
  canvas.style.touchAction='pan-y'
  const ctrl=new AbortController()
  let calls=0
  await mount({signal:ctrl.signal,onView(){calls++;ctrl.abort()}})
  await settle()
  check(calls===1,'teardown inside onView')
  const tiles=await verifyRequests(mount)
  return {cycles:held.length,late,tiles}
}

async function verifyRequests(mount:(o:Options)=>Promise<MapView>){
  const original=window.fetch
  const template='/pending/{z}/{x}/{y}.png'
  let pending=0,aborted=0,late=0,errors=0
  try{
    window.fetch=(_url,init)=>new Promise<Response>((_,reject)=>{
      pending++
      init!.signal!.addEventListener('abort',()=>{
        aborted++
        reject(new DOMException('Stopped','AbortError'))
      },{once:true})
    })
    const ctrl=new AbortController()
    const map=await mount({xyz:template,zoom:1,center:[0,0],signal:ctrl.signal,onError(){late++}})
    await until(()=>pending===4,'start pending tiles')
    canvas.style.height='0px'
    map.resize()
    await until(()=>aborted===4,'cancel hidden requests')
    canvas.style.height='600px'
    await until(()=>pending===8,'resume requests')
    ctrl.abort()
    await settle()
    check(aborted===8 && !late,'release fetch on abort')
    let requests=0
    window.fetch=async()=>{requests++;return new Response(null,{status:503})}
    const retry=await mount({xyz:template,zoom:1,center:[0,0],onError(){late++}})
    await until(()=>requests===4 && retry.tileStats().queued===4,'backoff')
    retry.destroy()
    await new Promise(done=>setTimeout(done,450))
    check(requests===4 && !late,'retry timer after destroy')
    window.fetch=async()=>new Response(null,{status:404})
    const host=new AbortController()
    await mount({xyz:template,zoom:1,center:[0,0],signal:host.signal,onError(){errors++;host.abort()}})
    await until(()=>errors>0,'error callback')
    await settle()
    check(errors===1,'destroy inside error delivery')
    const switched=await mount({xyz:template,zoom:1,center:[0,0],onError(){errors++;switched.setXYZ(null)}})
    await until(()=>errors>1,'source change')
    await settle()
    check(errors===2 && !switched.tileStats().active,'old-source callback batch')
    switched.destroy()
    return {pending,aborted,late}
  }finally{window.fetch=original}
}

let view:MapView, picks=0, draws=0, pointer=-1, lastZoom=0
export async function beginInput(){
  const bytes=await (await fetch('/map.wasm')).arrayBuffer()
  canvas.style.cssText='display:block;width:960px;height:600px;transform:scale(.75);transform-origin:0 0;padding:8px;border:2px solid'
  canvas.addEventListener('pointerdown',e=>{pointer=e.pointerId})
  view=await createMap(canvas,bytes,{
    onView(_x,_y,z){draws++;lastZoom=z},
    onPick(hit){check(hit?.id===3,'transformed pointer hit');picks++}
  })
  await settle()
}
export function cancel(mode:string){
  check(canvas.hasPointerCapture(pointer),'missing capture '+mode)
  if(mode==='blur')window.dispatchEvent(new Event('blur'))
  if(mode==='cancel')canvas.dispatchEvent(new PointerEvent('pointercancel',{pointerId:pointer}))
  if(mode==='lost')canvas.releasePointerCapture(pointer)
  if(mode==='destroy')view.destroy()
  check(!canvas.hasPointerCapture(pointer),'stuck capture '+mode)
}
export async function inspect(mode:string){
  await settle()
  if(mode==='wheel')check(lastZoom===12.25 && view.pick(445,366)?.id===3,'wheel anchor')
  if(mode==='destroy'){
    const previous=draws
    canvas.style.width='400px'
    canvas.dispatchEvent(new KeyboardEvent('keydown',{key:'Home'}))
    await settle()
    check(previous===draws && !canvas.hasPointerCapture(pointer),'events after destroy')
  }else check(view.pick(445,366)?.id===3,'drag continued after '+mode)
  check(picks===1,'unexpected clicks '+mode)
}
