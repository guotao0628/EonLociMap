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

async function repeatedPicks(bytes:ArrayBuffer){
  const view=await createMap(canvas,bytes,{blank:true,center:[0,0],zoom:12})
  try{
    const features=Array.from({length:10000},(_,id)=>({
      type:'Feature',id,properties:{station:id},
      geometry:{type:'Point',coordinates:[(id%100-50)/20,(Math.floor(id/100)-50)/20]}
    }))
    view.addGeoJSON('grid',{type:'FeatureCollection',features})
    view.addGeoJSON('ring',{type:'Point',coordinates:[0,0]},{radius:12,fill:'#00000000'})
    await settle()
    expect(view.pick(492,300)?.layer==='ring','stroke hit')
    const step=256*2**12/360/20
    for(let batch=0;batch<100;batch++){
      view.setVisible('ring',batch%2===0)
      rejects(()=>view.setStyle('grid',{radius:0}))
      for(let i=0;i<100;i++){
        const col=i%5-2
        const x=480+col*step
        const hit=view.pick(x,300)
        expect(hit?.id===5050+col && hit.properties?.station===hit.id,'grid identity')
        expect(view.pick(x+64,364)===null,'grid miss')
      }
      if(batch%10===9){
        key('ArrowRight')
        expect(view.pick(440,300)?.id===5050,'grid after pan')
        view.reset()
        await frame()
      }
    }
    view.setStyle('grid',{fill:'#00000000',stroke:'#00000000'})
    expect(view.pick(480,300)===null,'invisible grid')
    view.removeLayer('grid')
    view.addGeoJSON('grid',{type:'Feature',id:0,geometry:{type:'Point',coordinates:[0,0]}})
    expect(view.pick(480,300)?.id===0,'replacement grid')
  }finally{view.destroy()}
}

async function redrawAfterResize(bytes:ArrayBuffer){
  const saved=canvas.style.cssText
  const view=await createMap(canvas,bytes,{blank:true,center:[0,0],zoom:12})
  try{
    const ctx=canvas.getContext('2d')!
    const pixels=()=>ctx.getImageData(0,0,canvas.width,canvas.height).data
    canvas.style.width='321px'
    canvas.style.height='201px'
    view.resize()
    await settle()
    const empty=pixels()
    view.addGeoJSON('point',{type:'Point',coordinates:[0,0]},{fill:'#1267bc7f'})
    await settle()
    const painted=pixels()
    expect(painted.length===321*201*4 && painted.some((v,i)=>v!==empty[i]),'paint on odd size')
    for(let round=0;round<5;round++){
      for(const [w,h] of [[201,321],[322,200],[321,201]]){
        canvas.style.width=w+'px'
        canvas.style.height=h+'px'
        view.resize()
        await settle()
        expect(canvas.width===w && canvas.height===h,'resize shape')
        expect(view.pick(w/2,h/2)?.layer==='point','resize hit')
        if(w===321)expect(pixels().every((value,k)=>value===painted[k]),'revisited dimensions')
      }
    }
    for(let i=0;i<6;i++){
      canvas.style.width=i%2?'0px':'512px'
      view.resize()
      await settle()
      expect(canvas.width===(i%2?0:512),'resize backing width')
      canvas.style.width='321px'
      view.setVisible('point',i%2===0)
      view.resize()
      await settle()
      const expected=i%2?empty:painted
      const actual=pixels()
      expect(actual.length===expected.length && actual.every((v,k)=>v===expected[k]),'stale overlay after resize')
    }
  }finally{
    view.destroy()
    canvas.style.cssText=saved
  }
}

async function repeatedOverlay(bytes:ArrayBuffer){
  const view=await createMap(canvas,bytes,{blank:true,center:[0,0],zoom:12})
  try{
    const ctx=canvas.getContext('2d')!
    async function check(layer:string|null,rgb?:number[]){
      for(let i=0;i<3;i++){
        view.resize()
        await settle()
        const hit=view.pick(480,300)
        expect((hit?.layer??null)===layer,'changed layer pick')
        const px=ctx.getImageData(480,300,1,1).data
        if(rgb)expect(rgb.every((v,j)=>px[j]===v),'changed layer pixels')
        else expect(px[0]===241 && px[1]===245 && px[2]===243,'cleared layer')
      }
    }
    const point={type:'Point',coordinates:[0,0]}
    view.addGeoJSON('red',point,{fill:'#ff0000'})
    await check('red',[255,0,0])
    const original=ctx.getImageData(410,280,100,40).data
    for(let i=0;i<5;i++){
      expect(key('ArrowRight'),'pan away')
      await settle()
      const old=ctx.getImageData(480,300,1,1).data
      expect(old[0]===241 && old[1]===245 && old[2]===243 && view.pick(440,300)?.layer==='red','pan left a trail')
      expect(key('ArrowLeft'),'pan back')
      await settle()
      const returned=ctx.getImageData(410,280,100,40).data
      expect(returned.every((v,k)=>v===original[k]),'restored overlay differs')
    }
    view.addGeoJSON('blue',point,{fill:'#0000ff'})
    await check('blue',[0,0,255])
    view.moveLayer('red',1)
    await check('red',[255,0,0])
    view.setStyle('red',{fill:'#00ff00'})
    await check('red',[0,255,0])
    view.setVisible('red',false)
    await check('blue',[0,0,255])
    view.removeLayer('blue')
    await check(null)
    view.addGeoJSON('blue',{type:'Feature',geometry:point,id:0,properties:{station:'水'}},{fill:'#0000ff'})
    await check('blue',[0,0,255])
    expect(view.pick(480,300)?.properties?.station==='水','replacement attributes')
  }finally{view.destroy()}
}

export async function verifyRegression(){
  const bytes=await (await fetch('/map.wasm')).arrayBuffer()
  const checks=[keyboard,hostEvents,pausedTiles,recovery,repeatedPicks,redrawAfterResize,repeatedOverlay]
  const failures=[]
  for(const run of checks){
    try{await run(bytes)}catch(error){failures.push(run.name+' '+String(error))}
  }
  if(failures.length)throw new Error(failures.join(' / '))
  return checks.map(test=>test.name)
}
