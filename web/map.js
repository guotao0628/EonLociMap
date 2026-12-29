/** One WebAssembly instance per canvas. No network access unless xyz is set. */
export async function createMap(canvas, bytes, options = {}) {
  const {instance:{exports:m}} = await WebAssembly.instantiate(bytes)
  const ctx = canvas.getContext('2d'), cache = new Map()
  const events = new AbortController(), signal = events.signal
  let drag, start, raf, dead = false, blank = options.blank ?? false
  const encoder = new TextEncoder(), decoder = new TextDecoder()
  const overlay = document.createElement('canvas')
  function call(...args) {
    const data = encoder.encode(JSON.stringify(args))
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
    return call('pick', x*canvas.width/canvas.clientWidth-canvas.width/2, y*canvas.height/canvas.clientHeight-canvas.height/2)
  }
  function schedule() { if (!dead && !raf) raf = requestAnimationFrame(render) }
  function render() {
    raf = 0
    const w = canvas.width = Math.min(4096,canvas.clientWidth)
    const h = canvas.height = Math.min(4096,canvas.clientHeight)
    if (!w || !h) return
    if (blank) {
      ctx.fillStyle='#f1f5f3'
      ctx.fillRect(0,0,w,h)
    } else if (!options.xyz) {
      const p = m.frame(w,h,false)
      ctx.putImageData(new ImageData(new Uint8ClampedArray(m.memory.buffer,p,w*h*4),w,h),0,0)
    } else {
      const p = m.xyz(w,h)
      const list = new Float64Array(m.memory.buffer,p,m.value(3))
      for (let i=0; i<list.length; i+=6) {
        const [z,x,y,l,t,s] = list.subarray(i,i+6)
        const url = options.xyz.replace('{z}',z).replace('{x}',x).replace('{y}',y)
        let img = cache.get(url)
        if (!img) {
          img = new Image()
          cache.set(url,img)
          if (cache.size>768) cache.delete(cache.keys().next().value)
          img.onload = schedule
          img.onerror = () => options.onError?.(url)
          img.src = url
        }
        if (img.naturalWidth) ctx.drawImage(img,l,t,s+.5,s+.5)
      }
    }
    if (blank || options.xyz) {
      overlay.width=w
      overlay.height=h
      const p=m.overlay(w,h)
      overlay.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(m.memory.buffer,p,w*h*4),w,h),0,0)
      ctx.drawImage(overlay,0,0)
    }
    options.onView?.(m.value(0),m.value(1),m.value(2))
  }
  function reset() {m.reset(...(options.center ?? [120,30]), options.zoom ?? 12);schedule()}
  function zoom(d,x=0,y=0) {
    const z=m.value(2)
    m.zoom(Math.max(1,Math.min(19,z+d))-z,x,y)
    schedule()
  }
  canvas.style.touchAction='none'
  canvas.addEventListener('pointerdown',e=>{
    if(!e.isPrimary)return
    canvas.setPointerCapture(e.pointerId)
    drag=start=e
  },{signal})
  canvas.addEventListener('pointermove',e=>{
    if(drag?.pointerId!==e.pointerId)return
    if (start && Math.hypot(e.clientX-start.clientX,e.clientY-start.clientY)<4) return
    start=null
    m.pan((e.clientX-drag.clientX)*canvas.width/canvas.clientWidth,(e.clientY-drag.clientY)*canvas.height/canvas.clientHeight)
    drag=e
    schedule()
  },{signal})
  canvas.addEventListener('pointerup',e=>{
    if (start?.pointerId===e.pointerId) options.onPick?.(pick(e.offsetX,e.offsetY))
    if (drag?.pointerId===e.pointerId) drag=start=null
  },{signal})
  canvas.addEventListener('lostpointercapture',()=>drag=start=null,{signal})
  canvas.addEventListener('wheel',e=>{
    e.preventDefault()
    zoom(-Math.sign(e.deltaY)*.25,e.offsetX-canvas.width/2,e.offsetY-canvas.height/2)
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
    addGeoJSON(name,data,style) { change('add',name,typeof data==='string'?JSON.parse(data):data,style) },
    listLayers:()=>call('list'),
    setVisible:(name,b)=>change('visible',name,b),
    setStyle:(name,s)=>change('style',name,s),
    moveLayer:(name,i)=>change('move',name,i),
    removeLayer:name=>change('remove',name),
    fitLayer:name=>change('fit',name,Math.min(canvas.clientWidth,4096),Math.min(canvas.clientHeight,4096)),
    setBlank(value){blank=value;schedule()},
    setRoute(v){for (const l of call('list')) if(['route','stops'].includes(l.name))change('visible',l.name,v)},
    destroy(){
    dead=true;events.abort();observer.disconnect();cancelAnimationFrame(raf);cache.clear()
  }}
}
