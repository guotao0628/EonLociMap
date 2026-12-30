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

## GeoJSON · v0.1.0-alpha.4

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

### 文件校验与迁移 · Input validation

使用包内 dateline.geojson 验证六种几何。跨日期线时，洞和外环保持在同一个世界副本。相差 180° 的边按输入方向绘制，更长的边取跨日期线的短路径。要画宽地块，请在边上增加中间点。

- 多边形环需要至少四个位置，首尾各维相等。渲染使用前两维，按投影后的线段检查退化、相交与包含。洞需严格位于外环内，环之间不得相交、接触或嵌套为多层洞。顺时针和逆时针均可。
- MultiPolygon 逐面校验，未检查不同面之间的拓扑关系。高度不参与绘制。线在投影后应至少有两个不同的位置。Web 命令中不要传入 NaN 或 Infinity。
- 一批中任一要素失败时，现有图层、样式、显隐和顺序保持原样。错误索引从 0 开始。超出安全整数范围的 ID 在生成 GeoJSON 时就需写成字符串。旧版可能接受的退化或相接几何需先修复。
- 更新时将 map.js 和 eonloci_wasm.wasm 一起替换。需要回退时恢复 alpha.2 的配套文件。

Load dateline.geojson to inspect all six supported geometry types. Use string IDs for large integers. Lines must retain at least two distinct projected positions. Rings must close in all dimensions. Simple rings and strictly interior, disjoint holes are required. Each MultiPolygon component is checked separately. An invalid batch leaves existing layers intact. Correct rejected input or restore the matching alpha.2 JS and WASM pair.

## XYZ · v0.1.0-alpha.4

```js
// The packaged four-tile sample covers zoom 1 only.
const viewer = await createMap(canvas, bytes, {
  xyz: './tiles/{z}/{x}/{y}.png', center: [0,0], zoom: 1,
  tileOptions: {maxEntries:512, maxBytes:134217728, concurrency:8, retries:2, timeoutMs:10000},
  onError: () => console.warn('Tile unavailable')
})
console.log(viewer.tileStats())
viewer.refreshXYZ() // drop this instance's tile cache and load the visible tiles again
// viewer.setXYZ('/other/{z}/{x}/{y}.png')
// viewer.setXYZ(null) // remove the XYZ source
// viewer.destroy() // on teardown
```

使用 Web 墨卡托 XYZ 模板，必须包含 {z}、{x} 和 {y}。缩放取整到 1–19，水平方向重复世界，共用标准瓦片编号，垂直方向裁剪。每个地图独享内存缓存。切源保留镜头和矢量，setXYZ(null) 返回离线背景，setBlank(true) 暂停请求并显示素色背景。加载非空新源会退出空白模式。更换数据版本时请更换 URL，刷新仅清空本实例缓存，浏览器 HTTP 缓存仍遵循服务器响应头。

每个编号只有一个活动请求。默认最多 8 个并发，可设 1–32。单次请求超时范围为 1–120000 毫秒。在同源 HTTP(S) 下，网络中断、超时及 408、429、500、502、503、504 可重试。默认最多两次，分别至少等待 200、400 ms。尊重 Retry-After，明确的 404 与解码失败不自动重试。单次同源图片响应上限 4 MiB。跨域源保留 Image 加载方式，浏览器不提供响应状态和传输大小，失败按临时错误处理。onError 在最终失败时收到瓦片 URL，避免记录含凭证的地址。

默认最多 512 张图片，解码后按宽 × 高 × 4 估算总计 128 MiB。两个限额同时生效，不包含在途响应、浏览器缓存、GPU 或画布。优先淘汰最久未使用的不可见瓦片。可见图片占满预算时不反复换入换出，可用空间恢复后再尝试。子瓦片未到达时可显示已缓存父图的对应区域。无持久化缓存或后台预取。

tileStats() 中 active、queued、ready、failed 分别为当前活动、排队或退避、已缓存、可见且最终失败的数量。bytes 为已缓存像素估算值，started、retries、cancelled、evicted、stale 是当前源的累计计数。切源和 refreshXYZ() 会重置统计。destroy() 取消定时器和未完成请求并释放图片。

Each map owns its cache. Visible requests share a canonical tile ID across world copies. The defaults above bound concurrent loads, decoded pixels and entry count. Only cold entries are evicted. A cached ancestor may fill in while a child loads. After a terminal failure, call refreshXYZ() to retry. Switching templates preserves vector layers. Supply authorized endpoints and required attribution. The embedded four-tile example uses only zoom 1.

Use the matching map.js and WASM build together. To roll back, restore both previous files and remove calls to the new XYZ methods.
