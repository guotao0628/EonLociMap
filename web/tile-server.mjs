// Loopback fixture shared by the Windows client and the browser test.
import {createServer} from 'node:http'
import {png} from '../fixtures/xyz.mjs'
export async function tileServer(resources={}) {
  const tiles=Array.from({length:8},(_,i)=>png(i%4,i>=4))
  const requests=[]
  let active=0,peak=0
  const server=createServer((req,res)=>{
    const path=req.url.split('?')[0]
    if(Object.hasOwn(resources,path)){
      const [type,body]=resources[path]
      res.writeHead(200,{'Content-Type':type,'Cache-Control':'no-store'})
      res.end(body)
      return
    }
    const match=/^\/([a-z]+)\/(\d+)\/(\d+)\/(\d+)\.png$/.exec(path)
    if(!match){res.writeHead(404);res.end();return}
    const [,source,z,x,y]=match
    const previous=requests.filter(r=>r.path===path).length
    requests.push({source,path,time:Date.now(),z:+z,x:+x,y:+y})
    active++
    peak=Math.max(peak,active)
    res.once('close',()=>active--)
    const send=()=>{
      if(res.destroyed)return
      const missing=source==='missing'||(source==='parent'&&z==='2')
      const temporary=source==='busy'||(source==='retry'&&previous===0)
      const status=missing?404:temporary?503:200
      const data=source==='broken'?Buffer.from('not a PNG'):source==='large'?Buffer.alloc(4194305):
        tiles[(source==='alt'?4:0)+(+y%2)*2+(+x%2)]
      res.writeHead(status,{'Content-Type':'image/png','Cache-Control':'no-store','Retry-After':'0'})
      res.end(status===200?data:Buffer.alloc(0))
    }
    const delay=source==='slow'?700:source==='hang'?5000:source==='pan'?400:20
    setTimeout(send,delay).unref()
  })
  await new Promise((ok,fail)=>{server.once('error',fail);server.listen(0,'127.0.0.1',ok)})
  const base='http://127.0.0.1:'+server.address().port
  return {base,requests,peak:()=>peak,close(){server.close();server.closeAllConnections()}}
}
