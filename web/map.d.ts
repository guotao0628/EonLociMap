export interface Options {
  center?: [longitude:number, latitude:number]
  zoom?: number
  xyz?: string
  onView?: (longitude:number, latitude:number, zoom:number)=>void
  onError?: (url:string)=>void
}
export declare function createMap(canvas:HTMLCanvasElement, bytes:ArrayBuffer | Uint8Array, options?:Options):Promise<{
  reset():void
  zoom(delta:number,x?:number,y?:number):void
  setRoute(visible:boolean):void
  destroy():void
}>
