export type Style = {stroke?:string;fill?:string;width?:number;radius?:number}
export interface Hit { layer:string; index:number; id:string|number|null; type:'Point'|'LineString'|'Polygon'|'MultiPoint'|'MultiLineString'|'MultiPolygon'; properties:Record<string,unknown>|null }
/** Page metadata from EonLociDB Maps. Count covers only the imported page. */
export interface MapsInfo {
  srid:4326
  version_id:string
  truncated:boolean
  count:number
}
export interface TileOptions {
  maxEntries?: number
  maxBytes?: number
  concurrency?: number
  retries?: number
  timeoutMs?: number
}
export interface TileStats {
  started:number; retries:number; cancelled:number; evicted:number; stale:number
  ready:number; bytes:number; active:number; queued:number; failed:number
}
export interface Options {
  /** Abort while mounting, or dispose the active map on host teardown. */
  signal?: AbortSignal
  blank?: boolean
  onPick?: (feature:Hit|null)=>void
  center?: [longitude:number, latitude:number]
  zoom?: number
  xyz?: string
  tileOptions?: TileOptions
  onView?: (longitude:number, latitude:number, zoom:number)=>void
  onError?: (url:string)=>void
}
export interface MapView {
  /** Queue a layout check. ResizeObserver also tracks changes automatically. */
  resize():void
  reset():void
  setXYZ(template:string|null):void
  refreshXYZ():void
  tileStats():TileStats
  /** x and y are CSS pixel offsets from the viewport center. */
  zoom(delta:number,x?:number,y?:number):void
  setRoute(visible:boolean):void
  addGeoJSON(name:string, data:string|object, style?:Style):void
  /** Pass the original GeoJSON text and the SRID verified from the query. */
  addMaps(name:string, text:string, srid:4326, style?:Style):MapsInfo
  /** Null for plain GeoJSON. Throws for an unknown layer. */
  mapsInfo(name:string):MapsInfo|null
  listLayers():Array<{name:string;visible:boolean;count:number}>
  setVisible(name:string,visible:boolean):void
  setStyle(name:string,style:Style):void
  moveLayer(name:string,index:number):void
  removeLayer(name:string):void
  fitLayer(name:string):void
  setBlank(value:boolean):void
  /** x and y are CSS pixels from the content box’s top left. */
  pick(x:number,y:number):Hit|null
  destroy():void
}

type Kernel = {
  memory: WebAssembly.Memory
  input(n:number):number
  command():number
  output_len():number
  reset(lon:number,lat:number,z:number):void
  pan(dx:number,dy:number):void
  zoom(delta:number,x:number,y:number):void
  value(i:number):number
  frame(w:number,h:number,route:boolean):number
  overlay(w:number,h:number):number
}
type RequestTile = [id:number,z:number,x:number,y:number]
type Completion = [id:number,bytes:number,retry:number|null]
type TileImage = HTMLImageElement | ImageBitmap
type Job = {
  url:string
  image?:TileImage
  timer?:number
  result?:Completion
  settled?:boolean
  controller?:AbortController
}
type Batch = {
  cancel:number[]; drop:number[]; failed:number[]; delay:number|null
  start:RequestTile[]
  draw:[number,number,number,number,number,number,number][]
}

// A second module import must respect a pending mount on the same element.
const canvasOwner = Symbol.for('EonLociMap.canvas')
type HostCanvas = HTMLCanvasElement & { [canvasOwner]?:object }

/** Mount a single map per canvas. An AbortSignal can cancel setup or release a live map. */
export async function createMap(canvas:HTMLCanvasElement, bytes:ArrayBuffer | Uint8Array, options:Options = {}):Promise<MapView> {
  const signal = options.signal
  signal?.throwIfAborted()
  if (!canvas || typeof canvas.getContext!=='function') throw new TypeError('Expected a canvas')
  const host:HostCanvas=canvas
  if (host[canvasOwner]) throw new Error('Canvas already has a map')
  const token={}
  host[canvasOwner]=token
  const release=()=>{ if (host[canvasOwner]===token) delete host[canvasOwner] }
  let cancel:(()=>void)|undefined
  try {
    // Compilation itself can finish later. Never attach the abandoned result.
    const source=bytes instanceof Uint8Array && !(bytes.buffer instanceof ArrayBuffer) ? bytes.slice() : bytes as BufferSource
    const pending=WebAssembly.instantiate(source)
    const result=signal ? await Promise.race([pending,new Promise<never>((_,reject)=>{
      cancel=()=>{release();reject(signal.reason)}
      signal.addEventListener('abort',cancel,{once:true})
    })]) : await pending
    signal?.throwIfAborted()
    const ctx=canvas.getContext('2d')
    if (!ctx) throw new Error('Canvas 2D context unavailable')
    const kernel=result.instance.exports as unknown as Kernel
    const view=mount(canvas,ctx,kernel,options)
    return bindHost(view,signal,release)
  } catch(error) {
    release()
    throw error
  } finally {
    if(cancel)signal?.removeEventListener('abort',cancel)
  }
}

// Only this small handle survives if a framework retains a disposed map or an extracted method.
function bindHost(view:MapView|null, signal:AbortSignal|undefined, release:(()=>void)|null):MapView {
  function live(){
    if (!view) throw new Error('Map destroyed')
    return view
  }
  function destroy(){
    if(!view)return
    const previous=view
    view=null
    signal?.removeEventListener('abort',destroy)
    signal=undefined
    try {previous.destroy()} finally {release?.();release=null}
  }
  signal?.addEventListener('abort',destroy,{once:true})
  if(signal?.aborted){destroy();signal.throwIfAborted()}
  return {
    resize:()=>live().resize(),
    reset:()=>live().reset(),
    zoom:(...args)=>live().zoom(...args),
    pick:(...args)=>live().pick(...args),
    setRoute:v=>live().setRoute(v),
    setXYZ:v=>live().setXYZ(v),
    refreshXYZ:()=>live().refreshXYZ(),
    tileStats:()=>live().tileStats(),
    addMaps:(...args)=>live().addMaps(...args),
    mapsInfo:(...args)=>live().mapsInfo(...args),
    addGeoJSON:(...args)=>live().addGeoJSON(...args),
    listLayers:()=>live().listLayers(),
    setVisible:(...args)=>live().setVisible(...args),
    setStyle:(...args)=>live().setStyle(...args),
    moveLayer:(...args)=>live().moveLayer(...args),
    removeLayer:name=>live().removeLayer(name),
    fitLayer:name=>live().fitLayer(name),
    setBlank:value=>live().setBlank(value),
    destroy
  }
}

function mount(canvas:HTMLCanvasElement,ctx:CanvasRenderingContext2D,m:Kernel,options:Options):MapView {
  const events = new AbortController(), signal = events.signal
  let drag:PointerEvent|null=null, start:PointerEvent|null=null
  let raf:number|null=null, dead=false, blank=options.blank ?? false
  const encoder = new TextEncoder(), decoder = new TextDecoder()
  const overlay = document.createElement('canvas')
  const originalTouch = canvas.style.touchAction
  const priority=canvas.style.getPropertyPriority('touch-action')
  const dimensions=(['width','height'] as const).map(key=>[key,canvas.getAttribute(key)] as const)
  function finite(...values:number[]) {
    if (!values.every(Number.isFinite)) throw new TypeError('Expected finite numbers')
  }
  const [lon,lat] = options.center ?? [120,30]
  const initialZoom = options.zoom ?? 12
  finite(lon,lat,initialZoom)
  function geoValue(_key:string,value:unknown) {
    // JSON.stringify silently turns non-finite IDs and coordinates into null.
    if (typeof value==='number' && !Number.isFinite(value)) throw new TypeError('Expected finite GeoJSON numbers')
    return value
  }
  function call<T=void>(...args:unknown[]):T {
    const data = encoder.encode(JSON.stringify(args,args[0]==='add'||args[0]==='addMaps'?geoValue:undefined))
    if (data.length > 8*1024*1024) throw new Error('8 MiB limit')
    const addr = m.input(data.length)
    new Uint8Array(m.memory.buffer,addr,data.length).set(data)
    const ptr = m.command()
    const result = JSON.parse(decoder.decode(new Uint8Array(m.memory.buffer,ptr,m.output_len())))
    if (result.error) throw new Error(result.error)
    return result.value
  }
  const limits=options.tileOptions ?? {}
  const timeout=limits.timeoutMs ?? 10000
  if(!Number.isSafeInteger(timeout)||timeout<1||timeout>120000)throw new RangeError('Invalid tile timeout')
  const config=[limits.maxEntries??512,limits.maxBytes??134217728,limits.concurrency??8,limits.retries??2]
  if(!config.every(Number.isSafeInteger))throw new RangeError('Invalid tile limits')
  call('tileInit',...config)
  const validTemplate=(value?:string|null)=>{
    if(value==null||value==='')return null
    if(typeof value!=='string'||!['{z}','{x}','{y}'].every(key=>value.includes(key)))throw new TypeError('Expected {z}/{x}/{y} template')
    new URL(value,document.baseURI)
    return value
  }
  let xyz=validTemplate(options.xyz), wake:number|undefined, generation=0
  const entries=new Map<number,Job>()
  function release(id:number){
    const job=entries.get(id)
    if(!job)return
    entries.delete(id)
    clearTimeout(job.timer)
    job.controller?.abort()
    if(job.image instanceof Image){
      job.image.onload=job.image.onerror=null
      job.image.removeAttribute('src')
    }else job.image?.close()
  }
  function disposeTiles(){
    clearTimeout(wake)
    for(const id of entries.keys())release(id)
  }
  function resetTiles(){
    generation++
    disposeTiles()
    call('tileReset')
    schedule()
  }
  function setXYZ(template:string|null){
    // Validate before retiring the old source. A refresh keeps the pause state.
    const next=validTemplate(template)
    resetTiles()
    xyz=next
    if(xyz)blank=false
  }
  function requestTile([id,z,x,y]:RequestTile){
    const url=xyz!.replaceAll('{z}',String(z)).replaceAll('{x}',String(x)).replaceAll('{y}',String(y))
    const job:Job={url}
    entries.set(id,job)
    const current=()=>!dead && entries.get(id)===job && !job.result && !job.settled
    const finish=(bytes=0,retry:number|null=null)=>{
      if(!current())return
      clearTimeout(job.timer)
      job.result=[id,bytes,retry]
      schedule()
    }
    const loaded=(image:TileImage,w:number,h:number)=>{
      if(!current()){if('close' in image)image.close();return}
      job.image=image
      finish(w*h*4)
    }
    job.timer=setTimeout(()=>{
      finish(0,0)
      job.controller?.abort()
      if(job.image instanceof Image)job.image.removeAttribute('src')
    },timeout)
    const resolved=new URL(url,document.baseURI)
    // Preserve image-only access for existing cross-origin providers without CORS.
    if(resolved.origin!==location.origin||!['http:','https:'].includes(resolved.protocol)){
      const image=job.image=new Image()
      image.onload=()=>loaded(image,image.naturalWidth,image.naturalHeight)
      image.onerror=()=>finish(0,0)
      image.src=url
      return
    }
    const controller=job.controller=new AbortController()
    async function read(){
      const response=await fetch(resolved,{signal:controller.signal})
      if(!current())return
      if(!response.ok){
        const transient=[408,429,500,502,503,504].includes(response.status)
        const value=response.headers.get('Retry-After')||'0'
        const ms=/^\d+$/.test(value)?Number(value)*1000:Date.parse(value)-Date.now()
        finish(0,transient ? Math.max(0,Math.min(Number.MAX_SAFE_INTEGER,Math.ceil(ms)||0)) : null)
        controller.abort()
        return
      }
      const reader=response.body?.getReader()
      if(!reader){finish();return}
      const chunks:BlobPart[]=[]
      let total=0
      while(current()){
        const {value,done}=await reader.read()
        if(done)break
        total+=value.byteLength
        if(total>4194304){finish();controller.abort();return}
        chunks.push(value)
      }
      if(!current())return
      let image
      try {image=await createImageBitmap(new Blob(chunks))}catch{finish();return}
      loaded(image,image.width,image.height)
    }
    read().catch(()=>finish(0,0))
  }
  function drawTiles(w:number,h:number){
    clearTimeout(wake)
    const results=[]
    for(const job of entries.values()){
      if(job.result){results.push(job.result);delete job.result;job.settled=true}
    }
    const batch=call<Batch>('tilePlan',w,h,Math.floor(performance.now()),results)
    const failures=batch.failed.map(id=>entries.get(id)?.url)
    for(const id of [...batch.cancel,...batch.drop])release(id)
    for(const request of batch.start)requestTile(request)
    if(batch.delay!==null)wake=setTimeout(schedule,Math.min(batch.delay,2147483647))
    for(const [id,u,v,size,left,top,side] of batch.draw){
      const image=entries.get(id)?.image
      if(!image)continue
      const width='naturalWidth' in image ? image.naturalWidth : image.width
      const height='naturalHeight' in image ? image.naturalHeight : image.height
      const x=Math.round(left), y=Math.round(top)
      ctx.drawImage(image,u*width,v*height,size*width,size*height,
        x,y,Math.round(left+side)-x,Math.round(top+side)-y)
    }
    const epoch=generation
    for(const url of failures){
      if(dead || epoch!==generation)break
      if(url)options.onError?.(url)
    }
  }
  if (!xyz && !blank) call('demo')
  const change = (...args:unknown[]) => { call(...args); schedule() }

  // CSS coordinates are independent of device scale. Use the same capped
  // transform for drawing, fitting, picking, gestures and programmatic zoom.
  function viewport(){
    const css=getComputedStyle(canvas)
    const px=(value:string)=>parseFloat(value)||0
    const left=px(css.paddingLeft), top=px(css.paddingTop)
    const width=Math.max(0,Math.round(canvas.clientWidth-left-px(css.paddingRight)))
    const height=Math.max(0,Math.round(canvas.clientHeight-top-px(css.paddingBottom)))
    const w=Math.min(4096,width), h=Math.min(4096,height)
    return {left,top,width,height,w,h,sx:width?w/width:1,sy:height?h/height:1}
  }
  type Viewport=ReturnType<typeof viewport>
  function point(e:MouseEvent,v:Viewport){
    const box=canvas.getBoundingClientRect()
    if(!box.width||!box.height||!v.w||!v.h)return null
    return {
      x:(e.clientX-box.left)*canvas.offsetWidth/box.width-canvas.clientLeft-v.left,
      y:(e.clientY-box.top)*canvas.offsetHeight/box.height-canvas.clientTop-v.top
    }
  }
  function pick(x:number,y:number){
    finite(x,y)
    const {width,height,sx,sy}=viewport()
    if(x<0||y<0||x>=width||y>=height)return null
    return call<Hit|null>('pick',(x-width/2)*sx,(y-height/2)*sy)
  }
  function schedule(){
    if(!dead && raf===null)raf=requestAnimationFrame(render)
  }
  function render(){
    raf=null
    if(dead)return
    const {w,h}=viewport()
    if(canvas.width!==w)canvas.width=w
    if(canvas.height!==h)canvas.height=h
    if(!w||!h){
      cancelDrag()
      if(xyz)drawTiles(0,0)
      return
    }
    if(xyz && blank)drawTiles(0,0)
    if(dead)return
    if (blank) {
      ctx.fillStyle='#f1f5f3'
      ctx.fillRect(0,0,w,h)
    } else if (!xyz) {
      const p = m.frame(w,h,false)
      ctx.putImageData(new ImageData(new Uint8ClampedArray(m.memory.buffer,p,w*h*4),w,h),0,0)
    } else {
      ctx.clearRect(0,0,w,h)
      const epoch=generation
      drawTiles(w,h)
      if(dead || generation!==epoch)return
    }
    if (blank || xyz) {
      if (overlay.width!==w) overlay.width=w
      if (overlay.height!==h) overlay.height=h
      const p=m.overlay(w,h)
      overlay.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(m.memory.buffer,p,w*h*4),w,h),0,0)
      ctx.drawImage(overlay,0,0)
    }
    options.onView?.(m.value(0),m.value(1),m.value(2))
  }
  function reset(){m.reset(lon,lat,initialZoom);schedule()}
  function zoom(d:number,x=0,y=0){
    finite(d,x,y)
    const {sx,sy}=viewport()
    const z=m.value(2)
    m.zoom(Math.max(1,Math.min(19,z+d))-z,x*sx,y*sy)
    schedule()
  }
  function cancelDrag(){
    const id=drag?.pointerId
    drag=start=null
    if(id!==undefined && canvas.hasPointerCapture(id))canvas.releasePointerCapture(id)
  }
  function pointerDown(e:PointerEvent){
    if(e.defaultPrevented||!e.isPrimary||e.button!==0||drag||!point(e,viewport()))return
    try {canvas.setPointerCapture(e.pointerId)} catch {return}
    drag=start=e
  }
  function pointerMove(e:PointerEvent){
    if(!drag||drag.pointerId!==e.pointerId)return
    const v=viewport()
    const from=point(drag,v), to=point(e,v)
    if(!from||!to){cancelDrag();return}
    if(start && Math.hypot(e.clientX-start.clientX,e.clientY-start.clientY)<4)return
    start=null
    m.pan((to.x-from.x)*v.sx,(to.y-from.y)*v.sy)
    drag=e
    schedule()
  }
  function pointerUp(e:PointerEvent){
    if(drag?.pointerId!==e.pointerId)return
    const click=start && Math.hypot(e.clientX-start.clientX,e.clientY-start.clientY)<4
    cancelDrag()
    const p=click && point(e,viewport())
    if(p && !dead)options.onPick?.(pick(p.x,p.y))
  }
  function wheel(e:WheelEvent){
    if(e.defaultPrevented)return
    const v=viewport(), p=point(e,v)
    if(!p||!e.deltaY)return
    e.preventDefault()
    zoom(-Math.sign(e.deltaY)*.25,p.x-v.width/2,p.y-v.height/2)
  }
  function keyDown(e:KeyboardEvent){
    if(e.defaultPrevented||e.altKey||e.ctrlKey||e.metaKey||e.isComposing)return
    const {w,h,sx,sy}=viewport()
    if(!w||!h)return
    const deltas:Record<string,[number,number]>={
      ArrowUp:[0,40],ArrowDown:[0,-40],ArrowLeft:[40,0],ArrowRight:[-40,0]
    }
    if(Object.hasOwn(deltas,e.key)){
      const [dx,dy]=deltas[e.key]
      m.pan(dx*sx,dy*sy)
      schedule()
    }else if(e.key==='+'||e.key==='-')zoom(e.key==='+'?1:-1)
    else if(e.key==='Home')reset()
    else return
    e.preventDefault()
  }
  const observer=new ResizeObserver(schedule)
  function destroy(){
    if(dead)return
    dead=true
    events.abort()
    observer.disconnect()
    if(raf!==null)cancelAnimationFrame(raf)
    cancelDrag()
    disposeTiles()
    overlay.width=overlay.height=0
    if(canvas.style.touchAction==='none')canvas.style.setProperty('touch-action',originalTouch,priority)
    for(const [key,value] of dimensions){
      if(value===null)canvas.removeAttribute(key)
      else canvas.setAttribute(key,value)
    }
  }
  try {
    canvas.style.touchAction='none'
    canvas.addEventListener('pointerdown',pointerDown,{signal})
    canvas.addEventListener('pointermove',pointerMove,{signal})
    canvas.addEventListener('pointerup',pointerUp,{signal})
    for(const type of ['pointercancel','lostpointercapture'] as const){
      canvas.addEventListener(type,e=>{
        if(drag?.pointerId===e.pointerId)cancelDrag()
      },{signal})
    }
    canvas.addEventListener('blur',cancelDrag,{signal})
    window.addEventListener('blur',cancelDrag,{signal})
    canvas.addEventListener('wheel',wheel,{passive:false,signal})
    canvas.addEventListener('keydown',keyDown,{signal})
    observer.observe(canvas)
    reset()
  } catch(error) {
    destroy()
    throw error
  }
  return {
    reset,zoom,pick,setXYZ,resize:schedule,destroy,
    refreshXYZ:resetTiles,
    tileStats:()=>call<TileStats>('tileStats'),
    addGeoJSON(name,data,style){
      if(typeof data==='string')data=JSON.parse(data.replace(/^\uFEFF/,''))
      change('add',name,data,style)
    },
    addMaps(name,text,srid,style){
      const info=call<MapsInfo>('addMaps',name,text,srid,style)
      schedule()
      return info
    },
    mapsInfo:name=>call<MapsInfo|null>('mapsInfo',name),
    listLayers:()=>call<ReturnType<MapView['listLayers']>>('list'),
    setVisible:(name,b)=>change('visible',name,b),
    setStyle:(name,s)=>change('style',name,s),
    moveLayer:(name,i)=>change('move',name,i),
    removeLayer:name=>change('remove',name),
    fitLayer(name){
      const {w,h}=viewport()
      change('fit',name,w,h)
    },
    setBlank(value){blank=value;schedule()},
    setRoute(v){
      for(const layer of call<{name:string}[]>('list')){
        if(['route','stops'].includes(layer.name))change('visible',layer.name,v)
      }
    }
  }
}
