// Cross-layer regressions run against both the built and packaged SDK.
import {createMap} from './map.js'
const canvas=document.querySelector('canvas')!
const frame=()=>new Promise<void>(done=>requestAnimationFrame(()=>done()))
async function settle(){await frame();await frame();await frame()}
function expect(ok:unknown,reason:string){
  if(!ok)throw new Error(reason)
}
function rejects(fn:()=>unknown){
  try{fn()}catch{return}
  throw new Error('Expected command rejection')
}
function key(key:string,options:KeyboardEventInit={}){
  const event=new KeyboardEvent('keydown',{key,cancelable:true,...options})
  canvas.dispatchEvent(event)
  return event.defaultPrevented
}

async function keyboard(bytes:ArrayBuffer){
  let zoom=0
  const view=await createMap(canvas,bytes,{onView(_x,_y,z){zoom=z}})
  try{
    await settle()
    expect(view.pick(445,366)?.id===3,'initial station')
    expect(key('ArrowRight') && view.pick(405,366)?.id===3,'pan right')
    expect(key('ArrowUp') && view.pick(405,406)?.id===3,'pan up')
    expect(key('ArrowLeft') && key('ArrowDown') && view.pick(445,366)?.id===3,'inverse pan')
    expect(key('+'),'zoom in')
    await settle()
    expect(zoom===13 && view.pick(410,432)?.id===3,'keyboard zoom')
    expect(key('-') && view.pick(445,366)?.id===3,'zoom out')
    key('ArrowLeft')
    expect(key('Home') && view.pick(445,366)?.id===3,'Home')
    for(const options of [{ctrlKey:true},{metaKey:true},{altKey:true},{isComposing:true}]){
      expect(!key('ArrowRight',options),'modified key')
    }
    expect(!key('Tab') && view.pick(445,366)?.id===3,'host shortcuts')
    view.setRoute(false)
    expect(view.pick(445,366)?.layer==='park','route toggle')
    view.setRoute(true)
    expect(view.pick(445,366)?.id===3,'restore route')
  }finally{view.destroy()}
}

async function hostEvents(bytes:ArrayBuffer){
  const view=await createMap(canvas,bytes)
  try{
    const ignored:string[]=[]
    for(const event of [
      new KeyboardEvent('keydown',{key:'ArrowRight',cancelable:true}),
      new WheelEvent('wheel',{deltaY:-100,clientX:480,clientY:300,cancelable:true})
    ]){
      event.preventDefault()
      canvas.dispatchEvent(event)
      if(view.pick(445,366)?.id!==3)ignored.push(event.type)
      view.reset()
    }
    expect(!ignored.length,'already handled '+ignored.join(', '))
  }finally{view.destroy()}
}

async function pausedTiles(bytes:ArrayBuffer){
  const original=window.fetch
  let requests=0
  window.fetch=async()=>{requests++;return new Response(null,{status:404})}
  try{
    const view=await createMap(canvas,bytes,{center:[0,0],zoom:1,xyz:'/tile/{z}/{x}/{y}'})
    try{
      view.setBlank(true)
      view.addGeoJSON('marker',{type:'Point',coordinates:[0,0]})
      await settle()
      view.refreshXYZ()
      await settle()
      expect(requests===0 && view.tileStats().started===0,'paused refresh started '+requests+' requests')
      expect(view.pick(480,300)?.layer==='marker','paused vectors')
      view.setBlank(false)
      await settle()
      expect(requests===4 && view.tileStats().failed===4,'resume after refresh')
      view.setBlank(true)
      view.setXYZ('/next/{z}/{x}/{y}')
      await settle()
      expect(requests===8 && view.tileStats().failed===4,'explicit source switch')
    }finally{view.destroy()}
  }finally{window.fetch=original}
}

async function recovery(bytes:ArrayBuffer){
  const text=await (await fetch('/maps.geojson')).text()
  const view=await createMap(canvas,bytes,{blank:true,center:[110.02,30.04],zoom:14})
  try{
    const at=()=>view.pick(480,300)
    view.addMaps('obs',text,4326)
    view.addGeoJSON('point',{type:'Feature',id:0,geometry:{type:'Point',coordinates:[110.02,30.04]}})
    view.setStyle('point',{radius:16,fill:'#00ff00'})
    await settle()
    const before=canvas.toDataURL()
    rejects(()=>view.setStyle('point',{fill:'#ff0000',width:0}))
    rejects(()=>view.moveLayer('point',9))
    rejects(()=>view.addGeoJSON('broken','{'))
    rejects(()=>view.addMaps('bad',text.replace('obs-B','other'),4326))
    rejects(()=>view.setXYZ('/bad/{x}'))
    rejects(()=>view.fitLayer('missing'))
    rejects(()=>view.zoom(Infinity))
    view.resize()
    await settle()
    expect(at()?.id===0 && canvas.toDataURL()===before,'atomic failures')
    view.moveLayer('obs',1)
    expect(at()?.properties?.rain_mm===12.5 && view.mapsInfo('obs')?.truncated,'reorder and metadata')
    view.setVisible('obs',false)
    expect(at()?.id===0,'lower layer')
    view.removeLayer('obs')
    const page=view.addMaps('obs',text.replace('sample-01','next'),4326)
    expect(page.version_id==='next' && at()?.id==='90071992547409931234','valid import after failures')
  }finally{view.destroy()}
}

export async function verifyRegression(){
  const bytes=await (await fetch('/map.wasm')).arrayBuffer()
  const checks=[keyboard,hostEvents,pausedTiles,recovery]
  const failures=[]
  for(const run of checks){
    try{await run(bytes)}catch(error){failures.push(run.name+' '+String(error))}
  }
  if(failures.length)throw new Error(failures.join(' / '))
  return checks.map(test=>test.name)
}
