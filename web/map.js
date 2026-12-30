/** One WebAssembly instance per canvas. No network access unless xyz is set. */
export async function createMap(canvas, bytes, options = {}) {
  const {instance:{exports:m}} = await WebAssembly.instantiate(bytes)
  const ctx = canvas.getContext('2d'), cache = new Map()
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
  if (!options.xyz && !blank) call('demo')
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
    if (!w || !h) return
    if (blank) {
      ctx.fillStyle='#f1f5f3'
      ctx.fillRect(0,0,w,h)
    } else if (!options.xyz) {
      const p = m.frame(w,h,false)
      ctx.putImageData(new ImageData(new Uint8ClampedArray(m.memory.buffer,p,w*h*4),w,h),0,0)
    } else {
      ctx.clearRect(0,0,w,h)
      const p = m.xyz(w,h)
      const list = new Float64Array(m.memory.buffer,p,m.value(3))
      for (let i=0; i<list.length; i+=6) {
        const [z,x,y,l,t,s] = list.subarray(i,i+6)
        const url = options.xyz.replace('{z}',z).replace('{x}',x).replace('{y}',y)
        let img = cache.get(url)
        if (!img) {
          img = new Image()
          cache.set(url,img)
          if (cache.size>768) {
            const oldest=cache.keys().next().value
            const old=cache.get(oldest)
            old.onload=old.onerror=null
            cache.delete(oldest)
          }
          img.onload = schedule
          img.onerror = () => { if (!dead) options.onError?.(url) }
          img.src = url
        }
        if (img.naturalWidth) ctx.drawImage(img,l,t,s+.5,s+.5)
      }
    }
    if (blank || options.xyz) {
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
  return {reset,zoom,pick,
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
      for(const img of cache.values()) img.onload=img.onerror=null
      cache.clear()
      overlay.width=overlay.height=0
    }
  }
}
