// Optional acceptance test. Run from the workspace root with Playwright and Edge.
const {chromium}=require('playwright')
const assert=require('node:assert/strict')
const {readFileSync}=require('node:fs')
const wasm=readFileSync(process.env.MAP_WASM || 'target/wasm32-unknown-unknown/release/eonloci_wasm.wasm')
const js=readFileSync(process.env.MAP_JS || 'web/map.js')
const fixture=readFileSync(process.env.MAP_SCENE || 'fixtures/dateline.geojson','utf8')
const invalid=JSON.parse(readFileSync('fixtures/invalid-geometries.json'))
async function main(){
  const browser=await chromium.launch({channel:'msedge',headless:true})
  try {
    for(const dpr of [1,2]){
      const page=await browser.newPage({deviceScaleFactor:dpr,viewport:{width:1100,height:800}})
      const errors=[]
      page.on('pageerror',e=>errors.push(e.message))
      await page.route('**/*',r=>{
        const path=new URL(r.request().url()).pathname
        if(path==='/maps.geojson')return r.fulfill({body:readFileSync(process.env.MAP_PAGE||'fixtures/maps.geojson'),contentType:'application/geo+json'})
        if(path==='/regression.js')return r.fulfill({body:readFileSync('target/host/regression.js'),contentType:'text/javascript'})
        if(path==='/maps-test.js')return r.fulfill({body:readFileSync('target/host/maps-test.js'),contentType:'text/javascript'})
        if(path==='/lifecycle.js')return r.fulfill({body:readFileSync('target/host/lifecycle.js'),contentType:'text/javascript'})
        if(path==='/map.js')return r.fulfill({body:js,contentType:'text/javascript'})
        if(path==='/map.wasm')return r.fulfill({body:wasm,contentType:'application/wasm'})
        return r.fulfill({body:'<body style="margin:0"><canvas tabindex="0" style="width:960px;height:600px;touch-action:pan-y"></canvas></body>',contentType:'text/html'})
      })
      await page.goto('http://localhost/')
      if(process.env.MAP_EVIDENCE && dpr===1){
        const dir=process.env.MAP_EVIDENCE
        const {join}=require('node:path')
        const {writeFileSync}=require('node:fs')
        for(const name of ['native','wasm']){
          const frame=readFileSync(join(dir,name+'.rgba'))
          const png=await page.evaluate(data=>{
            const canvas=document.createElement('canvas')
            canvas.width=960;canvas.height=600
            canvas.getContext('2d').putImageData(new ImageData(Uint8ClampedArray.from(atob(data),c=>c.charCodeAt(0)),960,600),0,0)
            return canvas.toDataURL().split(',')[1]
          },frame.toString('base64'))
          writeFileSync(join(dir,name+'.png'),Buffer.from(png,'base64'))
        }
      }
      const report=await page.evaluate(async({fixture,invalid})=>{
        const {createMap}=await import('/map.js')
        const bytes=await (await fetch('/map.wasm')).arrayBuffer()
        const c=document.querySelector('canvas')
        const tick=()=>new Promise(r=>requestAnimationFrame(r))
        const check=(b,why)=>{if(!b)throw Error(why)}
        const fails=fn=>{try{fn();return false}catch{return true}}
        const hits=[]
        const map=await createMap(c,bytes,{onPick:h=>hits.push(h?.id)})
        await tick()
        check(map.pick(445,366)?.id===3,'station 3')
        window.initialFrame=c.toDataURL().split(',')[1]
        map.zoom(1,-35,66)
        await tick()
        check(map.pick(445,366)?.id===3,'station anchor')
        map.reset()
        await tick()
        map.setVisible('stops',false)
        check(map.pick(445,366)?.layer==='route','visibility')
        map.setStyle('route',{stroke:'#ff0000',width:10})
        await tick()
        check(c.getContext('2d').getImageData(445,366,1,1).data.join()==='255,0,0,255','style pixel')
        map.moveLayer('park',2)
        check(map.pick(445,366)?.layer==='park','order')
        map.removeLayer('park')
        check(fails(()=>map.zoom(NaN)),'invalid zoom')
        map.destroy();map.destroy()
        check(c.style.touchAction==='pan-y' && fails(()=>map.listLayers()),'destroy')
        for(let i=0;i<100;i++) (await createMap(c,bytes,{blank:true})).destroy()
        const viewer=await createMap(c,bytes,{blank:true,onPick:h=>hits.push(h?.id)})
        viewer.addGeoJSON('data','\uFEFF'+fixture)
        viewer.fitLayer('data')
        await tick()
        // This symmetric fixture fits its six degrees of latitude into 536 px.
        const scale=268/(Math.asinh(Math.tan(3*Math.PI/180))*180/Math.PI)
        const at=(lon,lat)=>[480+lon*scale,300-Math.asinh(Math.tan(lat*Math.PI/180))*180/Math.PI*scale]
        const pick=(lon,lat)=>viewer.pick(...at(lon,lat))
        check(pick(-3,2)?.id==='90071992547409931234','preserve string ID')
        check(pick(0,2)?.id===0 && pick(0,-2)===null && pick(.75,-2)?.type==='Polygon','crossing ring and hole')
        check(pick(2,2)?.type==='MultiPoint' && pick(-3,-3)?.type==='MultiLineString' && pick(3,-1.4)?.type==='MultiPolygon','multipart')
        const pin={type:'Feature',id:'pin',properties:null,geometry:{type:'Point',coordinates:[177,2]}}
        viewer.addGeoJSON('pin',pin,{fill:'#ff0000'})
        await tick()
        const layerList=JSON.stringify(viewer.listLayers())
        const pixels=c.toDataURL()
        for(const [name,geometry] of Object.entries(invalid)){
          const features=[pin,{type:'Feature',geometry}]
          check(fails(()=>viewer.addGeoJSON('bad',{type:'FeatureCollection',features})),name)
        }
        check(fails(()=>viewer.addGeoJSON('bad',{...pin,id:Infinity})),'nonfinite ID')
        check(fails(()=>viewer.addGeoJSON('bad',{...pin,id:2**53})),'unsafe ID')
        check(fails(()=>viewer.addGeoJSON('bad','{')),'syntax')
        check(fails(()=>viewer.moveLayer('pin',2)) && fails(()=>viewer.setStyle('pin',{fill:'#ffffff',width:-1})),'failed changes')
        await tick()
        check(c.toDataURL()===pixels && JSON.stringify(viewer.listLayers())===layerList && pick(-3,2)?.id==='pin','atomic failure')
        viewer.setVisible('pin',false)
        check(pick(-3,2)?.layer==='data','show lower layer')
        viewer.setVisible('pin',true)
        viewer.moveLayer('pin',0)
        check(pick(-3,2)?.layer==='data','reorder')
        viewer.removeLayer('pin')
        viewer.removeLayer('data')
        viewer.reset()
        const points=Array.from({length:10000},(_,id)=>({
          type:'Feature',id,geometry:{type:'Point',coordinates:[120+(id%100-50)/20,30+(Math.floor(id/100)-50)/20]}
        }))
        viewer.addGeoJSON('grid',{type:'FeatureCollection',features:points})
        await tick()
        check(viewer.pick(480,300)?.id===5050 && viewer.pick(544,364)===null,'10k indexed picks')
        const sample=()=>c.getContext('2d').getImageData(480,300,1,1).data.join()
        const painted=sample()
        viewer.setVisible('grid',false)
        await tick()
        check(sample()!==painted && viewer.pick(480,300)===null,'hidden layer leaves no residual pixels')
        viewer.setVisible('grid',true)
        await tick()
        check(sample()===painted,'restored point style')
        viewer.removeLayer('grid')
        viewer.addGeoJSON('cross',{type:'Feature',id:'A',geometry:{type:'MultiLineString',coordinates:[[[179,0],[-179,0]]]}})
        viewer.fitLayer('cross')
        await tick()
        check(viewer.pick(480,300)?.id==='A','dateline')
        c.style.width='0px'
        check(viewer.pick(0,0)===null && fails(()=>viewer.fitLayer('cross')),'zero width')
        c.style.width='5000px'
        await tick();await tick()
        check(viewer.pick(2500,300)?.id==='A','capped canvas')
        c.style.width='960px'
        await tick();await tick()
        window.hits=hits
        window.viewer=viewer
        return [c.width,c.height]
      },{fixture,invalid})
      assert.deepEqual(report,[960,600])
      if(process.env.MAP_EVIDENCE) require('node:fs').writeFileSync(
        require('node:path').join(process.env.MAP_EVIDENCE,'edge-dpr'+dpr+'.png'),
        Buffer.from(await page.evaluate(()=>window.initialFrame),'base64'))
      await page.mouse.click(480,300)
      await page.mouse.move(480,300)
      await page.mouse.down()
      await page.mouse.move(550,310)
      await page.mouse.move(480,300)
      await page.mouse.up()
      assert.deepEqual(await page.evaluate(()=>window.hits),['A'])
      await page.evaluate(()=>window.viewer.destroy())
      await page.evaluate(async()=> (await import('/maps-test.js')).verifyMaps())
      console.log('Maps page, invalid inputs, empty page and metadata OK',dpr,'DPR')
      const regression=await page.evaluate(async()=> (await import('/regression.js')).verifyRegression())
      console.log('Cross-layer regression OK',dpr,'DPR',regression)
      const lifecycle=await page.evaluate(async()=> (await import('/lifecycle.js')).verifyHost())
      await page.evaluate(async()=> (await import('/lifecycle.js')).beginInput())
      const x=(445+10)*.75, y=(366+10)*.75
      await page.mouse.click(x,y)
      await page.mouse.wheel(0,-100)
      await page.waitForTimeout(200)
      const inspect=mode=>page.evaluate(async m=>(await import('/lifecycle.js')).inspect(m),mode)
      await inspect('wheel')
      for(const mode of ['cancel','lost','blur','destroy']){
        await page.mouse.move(x,y)
        await page.mouse.down()
        await page.mouse.move(x+1,y)
        await page.evaluate(async m=>(await import('/lifecycle.js')).cancel(m),mode)
        await page.mouse.move(x+78,y)
        await page.mouse.up()
        await inspect(mode)
      }
      console.log('Host lifecycle OK',dpr,'DPR',JSON.stringify(lifecycle))
      assert.deepEqual(errors,[])
      console.log('Edge OK',browser.version(),'DPR',dpr)
      await page.close()
      await require('./xyz-browser.cjs')(browser,dpr,js,wasm)
    }
  } finally {await browser.close()}
}
main().catch(e=>{console.error(e);process.exitCode=1})
