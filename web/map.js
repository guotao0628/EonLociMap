/** One WebAssembly instance per canvas. No network access unless xyz is set. */
export async function createMap(canvas, bytes, options = {}) {
  const {instance:{exports:m}} = await WebAssembly.instantiate(bytes)
  const ctx = canvas.getContext('2d')
  const events = new AbortController(), signal = events.signal
  let drag, start, raf, dead = false, blank = options.blank ?? false
  const encoder = new TextEncoder(), decoder = new TextDecoder()
  const overlay = document.createElement('canvas')
  const originalTouch = canvas.style.touchAction
  const alive = () => { if (dead) throw new Error('Map destroyed') }
  function finite(...values) {
    if (!values.every(Number.isFinite)) throw new TypeError('Expected finite numbers')
  }
  const [lon,lat] = options.center ?? [120,30]
  const initialZoom = options.zoom ?? 12
  finite(lon,lat,initialZoom)
  function geoValue(key,value) {
    // JSON.stringify silently turns non-finite IDs and coordinates into null.
    if (typeof value==='number' && !Number.isFinite(value)) throw new TypeError('Expected finite GeoJSON numbers')
    return value
  }
  function call(...args) {
    alive()
    const data = encoder.encode(JSON.stringify(args,args[0]==='add'?geoValue:undefined))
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
  const validTemplate=value=>{
    if(value==null||value==='')return null
    if(typeof value!=='string'||!['{z}','{x}','{y}'].every(key=>value.includes(key)))throw new TypeError('Expected {z}/{x}/{y} template')
    new URL(value,document.baseURI)
    return value
  }
  let xyz=validTemplate(options.xyz), wake
  const entries=new Map()
  function release(id){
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
  function setXYZ(template){
    alive()
    const next=validTemplate(template)
    disposeTiles()
    call('tileReset')
    xyz=next
    if(xyz)blank=false
    schedule()
  }
  function requestTile([id,z,x,y]){
    const url=xyz.replaceAll('{z}',z).replaceAll('{x}',x).replaceAll('{y}',y)
    const job={url}
    entries.set(id,job)
    const current=()=>!dead && entries.get(id)===job && !job.result && !job.settled
    const finish=(bytes=0,retry=null)=>{
      if(!current())return
      clearTimeout(job.timer)
      job.result=[id,bytes,retry]
      schedule()
    }
    const loaded=(image,w,h)=>{
      if(!current()){image.close?.();return}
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
      const chunks=[]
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
  function drawTiles(w,h){
    clearTimeout(wake)
    const results=[]
    for(const job of entries.values()){
      if(job.result){results.push(job.result);job.result=null;job.settled=true}
    }
    const batch=call('tilePlan',w,h,Math.floor(performance.now()),results)
    const failures=batch.failed.map(id=>entries.get(id)?.url)
    for(const id of [...batch.cancel,...batch.drop])release(id)
    for(const request of batch.start)requestTile(request)
    if(batch.delay!==null)wake=setTimeout(schedule,Math.min(batch.delay,2147483647))
    for(const [id,u,v,size,left,top,side] of batch.draw){
      const image=entries.get(id).image
      const width=image.naturalWidth??image.width, height=image.naturalHeight??image.height
      const x=Math.round(left), y=Math.round(top)
      ctx.drawImage(image,u*width,v*height,size*width,size*height,
        x,y,Math.round(left+side)-x,Math.round(top+side)-y)
    }
    for(const url of failures)if(!dead && url)options.onError?.(url)
  }
  if (!xyz && !blank) call('demo')
  const change = (...args) => { call(...args); schedule() }
  function pick(x,y) {
    alive()
    finite(x,y)
    const w=canvas.clientWidth, h=canvas.clientHeight
    if (!w || !h || x<0 || y<0 || x>=w || y>=h) return null
    return call('pick',(x-w/2)*Math.min(1,4096/w),(y-h/2)*Math.min(1,4096/h))
  }
  function schedule() { if (!dead && !raf) raf = requestAnimationFrame(render) }
  function render() {
    raf = 0
    const w = Math.min(4096,canvas.clientWidth)
    const h = Math.min(4096,canvas.clientHeight)
    if (canvas.width!==w) canvas.width=w
    if (canvas.height!==h) canvas.height=h
    if (xyz && (blank || !w || !h))drawTiles(0,0)
    if (!w || !h || dead) return
    if (blank) {
      ctx.fillStyle='#f1f5f3'
      ctx.fillRect(0,0,w,h)
    } else if (!xyz) {
      const p = m.frame(w,h,false)
      ctx.putImageData(new ImageData(new Uint8ClampedArray(m.memory.buffer,p,w*h*4),w,h),0,0)
    } else {
      ctx.clearRect(0,0,w,h)
      drawTiles(w,h)
      if(dead)return
    }
    if (blank || xyz) {
      if (overlay.width!==w) overlay.width=w
      if (overlay.height!==h) overlay.height=h
      const p=m.overlay(w,h)
      overlay.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(m.memory.buffer,p,w*h*4),w,h),0,0)
      ctx.drawImage(overlay,0,0)
    }
    options.onView?.(m.value(0),m.value(1),m.value(2))
  }
  function reset() {alive();m.reset(lon,lat,initialZoom);schedule()}
  function zoom(d,x=0,y=0) {
    alive()
    finite(d,x,y)
    const z=m.value(2)
    m.zoom(Math.max(1,Math.min(19,z+d))-z,x,y)
    schedule()
  }
  canvas.style.touchAction='none'
  canvas.addEventListener('pointerdown',e=>{
    if(!e.isPrimary || e.button!==0)return
    canvas.setPointerCapture(e.pointerId)
    drag=start=e
  },{signal})
  canvas.addEventListener('pointermove',e=>{
    if(drag?.pointerId!==e.pointerId || !canvas.clientWidth || !canvas.clientHeight)return
    if (start && Math.hypot(e.clientX-start.clientX,e.clientY-start.clientY)<4) return
    start=null
    m.pan((e.clientX-drag.clientX)*canvas.width/canvas.clientWidth,(e.clientY-drag.clientY)*canvas.height/canvas.clientHeight)
    drag=e
    schedule()
  },{signal})
  canvas.addEventListener('pointerup',e=>{
    const click = start?.pointerId===e.pointerId && Math.hypot(e.clientX-start.clientX,e.clientY-start.clientY)<4
    if (drag?.pointerId===e.pointerId) drag=start=null
    if (click) options.onPick?.(pick(e.offsetX,e.offsetY))
  },{signal})
  for(const type of ['pointercancel','lostpointercapture']) canvas.addEventListener(type,e=>{
    if (drag?.pointerId===e.pointerId) drag=start=null
  },{signal})
  canvas.addEventListener('wheel',e=>{
    e.preventDefault()
    const w=canvas.clientWidth,h=canvas.clientHeight
    if (w && h) zoom(-Math.sign(e.deltaY)*.25,(e.offsetX-w/2)*Math.min(1,4096/w),(e.offsetY-h/2)*Math.min(1,4096/h))
  },{passive:false,signal})
  canvas.addEventListener('keydown',e=>{
    const delta={ArrowUp:[0,40],ArrowDown:[0,-40],ArrowLeft:[40,0],ArrowRight:[-40,0]}[e.key]
    if(delta){e.preventDefault();m.pan(...delta);schedule()}
    if(e.key==='+'||e.key==='-')zoom(e.key==='+'?1:-1)
    if(e.key==='Home')reset()
  },{signal})
  const observer=new ResizeObserver(schedule)
  observer.observe(canvas)
  reset()
  return {reset,zoom,pick,setXYZ,
    refreshXYZ:()=>setXYZ(xyz),
    tileStats:()=>call('tileStats'),
    addGeoJSON(name,data,style) {
      alive()
      if(typeof data==='string')data=JSON.parse(data.replace(/^\uFEFF/,''))
      change('add',name,data,style)
    },
    listLayers:()=>call('list'),
    setVisible:(name,b)=>change('visible',name,b),
    setStyle:(name,s)=>change('style',name,s),
    moveLayer:(name,i)=>change('move',name,i),
    removeLayer:name=>change('remove',name),
    fitLayer:name=>change('fit',name,Math.min(canvas.clientWidth,4096),Math.min(canvas.clientHeight,4096)),
    setBlank(value){alive();blank=value;schedule()},
    setRoute(v){for (const l of call('list')) if(['route','stops'].includes(l.name))change('visible',l.name,v)},
    destroy(){
      if (dead) return
      dead=true
      events.abort()
      observer.disconnect()
      cancelAnimationFrame(raf)
      if (drag && canvas.hasPointerCapture(drag.pointerId)) canvas.releasePointerCapture(drag.pointerId)
      drag=start=null
      canvas.style.touchAction=originalTouch
      disposeTiles()
      overlay.width=overlay.height=0
    }
  }
}
