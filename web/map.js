/** One WebAssembly instance per canvas. No network access unless xyz is set. */
export async function createMap(canvas, bytes, options = {}) {
  const {instance:{exports:m}} = await WebAssembly.instantiate(bytes)
  const ctx = canvas.getContext('2d'), cache = new Map()
  const events = new AbortController(), signal = events.signal
  let route = true, drag, raf, dead = false
  function schedule() { if (!dead && !raf) raf = requestAnimationFrame(render) }
  function render() {
    raf = 0
    const w = canvas.width = Math.min(4096,canvas.clientWidth)
    const h = canvas.height = Math.min(4096,canvas.clientHeight)
    if (!w || !h) return
    if (!options.xyz) {
      const p = m.frame(w,h,route)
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
    options.onView?.(m.value(0),m.value(1),m.value(2))
  }
  function reset() {m.reset(...(options.center ?? [120,30]), options.zoom ?? 12);schedule()}
  function zoom(d,x=0,y=0) {
    const z=m.value(2)
    m.zoom(Math.max(options.xyz?1:11,Math.min(options.xyz?19:16,z+d))-z,x,y)
    schedule()
  }
  canvas.style.touchAction='none'
  canvas.addEventListener('pointerdown',e=>{
    if(!e.isPrimary)return
    canvas.setPointerCapture(e.pointerId)
    drag=e
  },{signal})
  canvas.addEventListener('pointermove',e=>{
    if(drag?.pointerId!==e.pointerId)return
    m.pan(e.clientX-drag.clientX,e.clientY-drag.clientY)
    drag=e
    schedule()
  },{signal})
  canvas.addEventListener('lostpointercapture',()=>drag=null,{signal})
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
  return {reset,zoom,setRoute(v){route=v;schedule()},destroy(){
    dead=true;events.abort();observer.disconnect();cancelAnimationFrame(raf);cache.clear()
  }}
}
