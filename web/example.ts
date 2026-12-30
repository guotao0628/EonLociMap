// Serve the extracted Web SDK folder over HTTP.
import {createMap, type MapView} from './map.js'

const canvas=document.querySelector('canvas')!
const info=document.querySelector('output')!
const button=(id:string)=>document.querySelector<HTMLButtonElement>('#'+id)!
const toggle=button('mount')
const bytes=await (await fetch('./eonloci_wasm.wasm')).arrayBuffer()
let owner:AbortController|undefined
let map:MapView|undefined
let tiles=false
let observations=false
function controls(){
  toggle.disabled=false
  toggle.textContent=owner?'卸载 / Unmount':'挂载 / Mount'
  for(const id of ['reset','district','tiles','maps'])button(id).disabled=!map
  button('tiles').textContent=tiles?'刷新瓦片 / Refresh tiles':'编号瓦片 / XYZ tiles'
}
function unmount(){
  owner?.abort()
  owner=undefined
  map=undefined
  controls()
  info.textContent='已卸载，点击挂载恢复当前示例。 / Unmounted. Mount to restart.'
}
async function mount(){
  unmount()
  const current=owner=new AbortController()
  controls()
  info.textContent='加载中 / Loading'
  try{
    let pageLabel=''
    const instance=await createMap(canvas,bytes,{
      signal:current.signal,
      blank:observations,
      ...(tiles?{xyz:'./tiles/{z}/{x}/{y}.png',center:[0,0] as [number,number],zoom:1}:{}),
      onPick(hit){
        if(tiles)return
        if(observations){
          const {station_id,rain_mm}=hit?.properties??{}
          const selection=hit?' · '+station_id+' · '+rain_mm+' mm':''
          info.textContent=pageLabel+selection
          return
        }
        if(!hit){
          info.textContent='未选中要素 / No feature'
          return
        }
        const {name,en}=hit.properties??{}
        const labels=[name,en].filter(v=>typeof v==='string'&&v.trim().length>0)
        info.textContent=[labels.join(' / '),hit.type].filter(Boolean).join(' · ')
      }
    })
    if(current.signal.aborted)return
    if(observations){
      const response=await fetch('./maps.geojson',{signal:current.signal})
      if(!response.ok)throw new Error('Missing sample')
      const text=await response.text()
      if(current.signal.aborted)return
      const page=instance.addMaps('rain',text,4326,{radius:10})
      if(page.count)instance.fitLayer('rain')
      pageLabel=[page.version_id,'EPSG:'+page.srid,page.count+' 站 / stations',
        page.truncated?'部分结果 / Partial page':'完整页 / Complete page'].join(' · ')
    }
    map=instance
    info.textContent=observations?pageLabel:tiles?'离线编号瓦片只有第 1 级。 / Zoom 1 only.':'拖动、滚轮缩放或点击站点 / Drag, scroll or inspect a stop'
    controls()
  }catch{
    if(current.signal.aborted)return
    unmount()
    info.textContent='地图加载失败，请检查示例文件。 / Unable to load the map. Check the example files.'
  }
}
toggle.onclick=()=>owner?unmount():void mount()
button('tiles').onclick=()=>{
  if(tiles)return map?.refreshXYZ()
  observations=false
  tiles=true
  void mount()
}
button('maps').onclick=()=>{tiles=false;observations=true;void mount()}
button('district').onclick=()=>{tiles=false;observations=false;void mount()}
function resetView(){
  if(!map)return
  if(observations && map.mapsInfo('rain')?.count){
    if(canvas.clientWidth && canvas.clientHeight)map.fitLayer('rain')
  }else map.reset()
}
button('reset').onclick=resetView
canvas.addEventListener('keydown',event=>{
  if(!map||!observations||event.key!=='Home'||event.defaultPrevented||
      event.altKey||event.ctrlKey||event.metaKey||event.isComposing)return
  event.preventDefault()
  resetView()
})
addEventListener('pagehide',e=>{if(!e.persisted)unmount()})
addEventListener('pageshow',e=>{if(e.persisted)map?.resize()})
void mount()
