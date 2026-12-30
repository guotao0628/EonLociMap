export type Style = {stroke?:string;fill?:string;width?:number;radius?:number}
export interface Hit { layer:string; index:number; id:string|number|null; type:'Point'|'LineString'|'Polygon'|'MultiPoint'|'MultiLineString'|'MultiPolygon'; properties:Record<string,unknown>|null }
export interface TileOptions {
  maxEntries?: number
  maxBytes?: number
  concurrency?: number
  retries?: number
  timeoutMs?: number
}
export interface TileStats {
  started:number; retries:number; cancelled:number; evicted:number; stale:number
  ready:number; bytes:number; active:number; queued:number; failed:number
}
export interface Options {
  blank?: boolean
  onPick?: (feature:Hit|null)=>void
  center?: [longitude:number, latitude:number]
  zoom?: number
  xyz?: string
  tileOptions?: TileOptions
  onView?: (longitude:number, latitude:number, zoom:number)=>void
  onError?: (url:string)=>void
}
export declare function createMap(canvas:HTMLCanvasElement, bytes:ArrayBuffer | Uint8Array, options?:Options):Promise<{
  reset():void
  setXYZ(template:string|null):void
  refreshXYZ():void
  tileStats():TileStats
  zoom(delta:number,x?:number,y?:number):void
  setRoute(visible:boolean):void
  addGeoJSON(name:string, data:string|object, style?:Style):void
  listLayers():Array<{name:string;visible:boolean;count:number}>
  setVisible(name:string,visible:boolean):void
  setStyle(name:string,style:Style):void
  moveLayer(name:string,index:number):void
  removeLayer(name:string):void
  fitLayer(name:string):void
  setBlank(value:boolean):void
  pick(x:number,y:number):Hit|null
  destroy():void
}>
