# Web SDK · 浏览器接入

Copy map.js, map.d.ts and the built eonloci_wasm.wasm into the same public directory. Serve via HTTP. The canvas needs an explicit CSS size.

```html
<canvas tabindex="0" style="width:100%;height:460px"></canvas>
<script type="module">
import {createMap} from './map.js'
const bytes = await (await fetch('./eonloci_wasm.wasm')).arrayBuffer()
const map = await createMap(document.querySelector('canvas'), bytes, {
  onView: (lon, lat, zoom) => console.log(lon, lat, zoom)
})
// map.setRoute(false); map.zoom(1); map.reset(); map.destroy()
</script>
```

默认显示模拟街区，按方向键平移，+ / - 缩放，Home 复位。可传入 `xyz: '/tiles/{z}/{x}/{y}.png', center: [120,30], zoom: 12` 改用自有 256 像素 Web 墨卡托瓦片。此模式替换离线场景，线路开关仅用于模拟数据。请遵守数据源的授权、访问限制和署名要求。

Use finite numeric inputs. Longitude precedes latitude. Use zoom 11–16 for the demo or 1–19 for XYZ. The canvas backing size is capped at 4096 pixels per axis. Call destroy on teardown. Each canvas owns its WASM instance. Frame and tile pointers are borrowed only until the next mutating call.

## GeoJSON · v0.1.0-alpha.2

```js
// In a module with canvas and bytes as in the example above:
const viewer = await createMap(canvas, bytes, {
  blank: true,
  onPick: hit => console.log(hit?.layer, hit?.properties)
})
viewer.addGeoJSON('sites', {
  type: 'Feature', id: 'A', properties: {name: '监测点'},
  geometry: {type: 'Point', coordinates: [120,30]}
}, {fill:'#ff733a', stroke:'#ffffff', radius:8, width:2})
viewer.fitLayer('sites')
viewer.setStyle('sites', {fill:'#10846b'})
viewer.setVisible('sites', true)
viewer.moveLayer('sites', 0)
console.log(viewer.listLayers())
```

Pass a parsed object or a JSON string. The default scene includes park, route and stops. Pass blank: true for a plain background. With an XYZ source, vectors are composited over tiles. Layer order is bottom to top. pick(x,y) uses canvas-relative CSS pixels and returns the topmost hit or null. removeLayer(name) removes a layer. See [types](map.d.ts).

输入为 WGS84 经度、纬度，支持 Point、LineString、Polygon（含内环）、Feature 和 FeatureCollection。支持 MultiPoint、MultiLineString、MultiPolygon 和跨 180° 经线的图层定位。大于 2^53−1 的整数 ID 请用字符串。暂不支持 GeometryCollection 和空几何。样式接受 #RRGGBB 或 #RRGGBBAA，线宽和半径范围 0.5–64 像素。每次 Web 命令序列化后限 8 MiB。纯 Point 图层从 128 个要素起启用索引。拾取按显示顺序逆向精判，混合及多部件图层保留逐项判断。

Run `node web/smoke.mjs` after the WASM build for a cross-runtime check.
