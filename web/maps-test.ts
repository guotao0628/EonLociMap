import {createMap} from './map.js'

function check(ok:unknown,label:string){
  if(!ok)throw new Error('Maps: '+label)
}
function rejects(run:()=>unknown){
  try{run()}catch{return}
  throw new Error('Expected Maps rejection')
}

export async function verifyMaps(){
  const canvas=document.querySelector('canvas')!
  const bytes=await (await fetch('/map.wasm')).arrayBuffer()
  const sample=await (await fetch('/maps.geojson')).text()
  const map=await createMap(canvas,bytes,{blank:true,center:[110.02,30.04],zoom:14})
  const info=map.addMaps('rain','\uFEFF'+sample,4326,{radius:8})
  check(info.count===2 && info.truncated && info.version_id==='sample-01' && info.srid===4326,'page')
  const first=()=>map.pick(480,300)
  const hit=first()
  check(hit?.id==='90071992547409931234' && hit.properties?.rain_mm===12.5 &&
    hit.properties.region_revision===null && JSON.stringify(hit.properties.quality)==='{"checked":true,"flags":["演示","demo"]}','typed properties')
  info.count=0
  map.addGeoJSON('raw',sample)
  map.moveLayer('rain',1)
  map.setVisible('rain',false)
  check(map.mapsInfo('raw')===null && first()?.layer==='raw','plain layer')
  map.setVisible('rain',true)
  map.setStyle('rain',{radius:9})
  const page=JSON.parse(sample)
  const rows=page.features
  const before=JSON.stringify(map.listLayers())
  for(const invalid of [
    '{', JSON.stringify({...page,version_id:undefined}),JSON.stringify({...page,truncated:0}),
    JSON.stringify({...page,srid:3857}),JSON.stringify({...page,features:[rows[0],rows[0]]}),
    JSON.stringify({...page,features:[rows[0],{...rows[1],id:'other'}]}),
    sample.replace('12.5','9007199254740993')
  ])rejects(()=>map.addMaps('bad',invalid,4326))
  rejects(()=>map.addMaps('bad',sample,3857 as 4326))
  rejects(()=>map.addMaps('bad',sample,4326,{radius:Infinity}))
  rejects(()=>map.addMaps('rain',sample,4326))
  check(JSON.stringify(map.listLayers())===before && first()?.layer==='rain' && map.mapsInfo('rain')?.count===2,'atomic import')
  map.removeLayer('rain')
  rejects(()=>map.mapsInfo('rain'))
  const empty=map.addMaps('rain',JSON.stringify({...page,features:[],version_id:'next',truncated:false}),4326)
  check(empty.count===0 && !empty.truncated && empty.version_id==='next','empty response')
  rejects(()=>map.fitLayer('rain'))
  map.removeLayer('rain')
  map.addGeoJSON('rain',sample)
  check(map.mapsInfo('rain')===null,'name reuse')
  map.destroy()
  rejects(()=>map.mapsInfo('rain'))
  rejects(()=>map.addMaps('other',sample,4326))
}
