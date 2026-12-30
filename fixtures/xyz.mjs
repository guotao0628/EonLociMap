// Four synthetic 256px PNGs. Run with an output directory to write z/x/y.png.
import {deflateSync} from 'node:zlib'
import {mkdirSync,writeFileSync} from 'node:fs'
import {resolve,join} from 'node:path'
import {pathToFileURL} from 'node:url'
const digits=['111101101101111','010110010010111','111001111100111','111001111001111']
const colors=[[40,115,166],[191,86,46],[15,121,94],[121,81,158]]
export function pixel(id,x,y,alt=false) {
  const col=Math.floor((x-98)/20),row=Math.floor((y-78)/20)
  if(col>=0&&col<3&&row>=0&&row<5&&digits[id][row*3+col]==='1')return [255,255,255,255]
  const [r,g,b]=colors[id]
  return alt?[g,b,r,255]:[r,g,b,255]
}
const word=n=>{const b=Buffer.alloc(4);b.writeUInt32BE(n>>>0);return b}
function chunk(type,bytes){
  const data=Buffer.concat([Buffer.from(type),bytes])
  let crc=0xffffffff
  for(const b of data){
    crc^=b
    for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0)
  }
  return Buffer.concat([word(bytes.length),data,word(~crc)])
}
export function png(id,alt=false){
  const image=Buffer.alloc(256*1025)
  for(let y=0;y<256;y++)for(let x=0;x<256;x++)image.set(pixel(id,x,y,alt),1025*y+1+4*x)
  return Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),
    chunk('IHDR',Buffer.concat([word(256),word(256),Buffer.from([8,6,0,0,0])])),
    chunk('IDAT',deflateSync(image)),chunk('IEND',Buffer.alloc(0))])
}
export function writeTiles(dir){
  for(let x=0;x<2;x++){
    const dest=join(dir,'1',String(x))
    mkdirSync(dest,{recursive:true})
    for(let y=0;y<2;y++)writeFileSync(join(dest,y+'.png'),png(y*2+x))
  }
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
  if(!process.argv[2])throw Error('Specify the tile output directory')
  writeTiles(process.argv[2])
}
