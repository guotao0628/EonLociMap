# Web SDK · 浏览器接入

For the packaged demo, serve the extracted directory over HTTP and open index.html. Check that the two station markers can be selected. For a custom host, copy map.js, map.d.ts and the built eonloci_wasm.wasm into the same public directory. Serve via HTTP. The canvas needs an explicit CSS size.

```html
<canvas tabindex="0" style="width:100%;height:460px"></canvas>
<script type="module">
import {createMap} from './map.js'
const bytes = await (await fetch('./eonloci_wasm.wasm')).arrayBuffer()
const map = await createMap(document.querySelector('canvas'), bytes, {
  onView: (_lon, _lat, zoom) => console.log('Zoom', zoom)
})
// map.setRoute(false); map.zoom(1); map.reset(); map.destroy()
</script>
```

默认显示模拟街区，按方向键平移，+ / - 缩放，Home 复位。可传入 `xyz: '/tiles/{z}/{x}/{y}.png', center: [120,30], zoom: 12` 改用自有 256 像素 Web 墨卡托瓦片。此模式替换离线场景，线路开关仅用于模拟数据。请遵守数据源的授权、访问限制和署名要求。

Use finite numeric inputs. Longitude precedes latitude. Use zoom 11–16 for the demo or 1–19 for XYZ. The canvas backing size is capped at 4096 pixels per axis. Call destroy on teardown. Each canvas owns its WASM instance. Frame and tile pointers are borrowed only until the next mutating call.

## v0.1.3 · 数据导入与叠加层 / Import and overlays

常规二维点要素直接解析坐标和属性，其他记录保留完整校验。固定尺寸下，从已恢复的缓存画面切换视图时，仅清理先前写入的像素。尺寸变化、图层编辑或完整帧写入后，下次绘制会清空叠加层。

Ordinary 2D point features use a shorter decoding path. After a cached overlay is restored, redraws at the same dimensions can clear its previous spans. Resizing, editing layers or writing a full frame resets this tracking.

画布切换尺寸时，只有宽、高、视图中心和缩放完全一致才可能复用近期的稀疏叠加层。所有尺寸合计最多保留 48 帧，单帧的非零像素和位置记录不超过 128 KiB，每实例合计不超过 2 MiB。上限不含画布、分配器、临时编码内存和容器开销。密集画面超限后正常重绘。图层编辑清空缓存，XYZ 请求、底图和拾取独立处理。

Cached overlays require an exact match of width, height, center and zoom. All sizes share a limit of 48 frames and 2 MiB per instance, with at most 128 KiB of pixel and span data per frame. These limits exclude surface memory, allocation overhead and temporary buffers. Dense views are redrawn. Layer edits invalidate cached overlays.

## v0.1.3 · 拾取与输入恢复 / Picking and input recovery

点选使用画布内容区的 CSS 像素坐标。点击落在填充点内部时可省去绘制拾取掩膜。空心点和边缘仍按像素判断。切换显隐、样式或移除图层后，下一次 pick 使用新状态。

Use CSS pixels relative to the canvas content box. Hits inside filled points can skip the mask. Borders and hollow symbols still use raster coverage. Visibility and style updates apply to the next pick.

沿用 v0.1.2 的 createMap 和 19 个 MapView 方法。为 canvas 设置 tabindex="0" 并提供明确的 CSS 宽高。聚焦后使用方向键平移、+ / - 缩放和 Home 复位。SDK 的 reset() 恢复创建地图时的初始视图，fitLayer() 不会改写该视图。包内观测页示例自行处理 Home，重新定位本页站点。

- 宿主先调用 preventDefault() 时，地图跳过对应的键盘、滚轮和按下事件。Tab 保留给页面焦点导航。
- setBlank(true) 后调用 refreshXYZ() 会释放旧瓦片，保持暂停。使用 setBlank(false) 恢复请求。显式设置非空新图源会退出暂停。
- 输入校验失败后，保留可用图层，修正数据再试。更新和回退均应成套更换 map.js、map.d.ts、eonloci_wasm.wasm 和示例。回退目标为 v0.1.2。

Focus the canvas before using arrows, +, - or Home. reset() returns to the original view. The included Maps example refits its own layer on Home. Host code can cancel keyboard, wheel and pointer-down events before the SDK sees them. Refreshing while blank clears the tile cache and leaves requests paused until resumed. Update or restore the entire Web SDK together.

## EonLociDB Maps · v0.1.0-alpha.6

```ts
import {createMap} from './map.js'

const bytes = await (await fetch('./eonloci_wasm.wasm')).arrayBuffer()
const response = await fetch('./maps.geojson')
if (!response.ok) throw new Error('Missing Maps sample')
const text = await response.text()
const viewer = await createMap(document.querySelector('canvas')!,bytes,{blank:true})
const info = viewer.addMaps('rain',text,4326,{radius:10})
if (info.count > 0) viewer.fitLayer('rain')
if (info.truncated) console.warn('Partial page')
const version = viewer.mapsInfo('rain')?.version_id
// On teardown call viewer.destroy()
```

- 包内 maps.geojson 是合成样例。实际联调可使用 [EonLociDB v0.1.2](https://github.com/guotao0628/EonLociDB/releases/tag/v0.1.2) 的 `geojson` 命令。先从查询和数据集确认 SRID 为 4326，按经度、纬度排列。导出文件本身不声明坐标系。SDK 不推断、不重投影，拒绝其他 SRID、冲突的 srid 和旧式 crs 字段。
- 传入完整 UTF-8 文本。FeatureCollection 需有非空字符串 version_id 和布尔 truncated。每条 Feature 为二维 Point，字符串 id 在页内唯一且等于 properties.observation_id。如有 properties.point，须与坐标一致。保留嵌套 JSON 属性和 null。绝对值大于 9007199254740991 的属性数值请改用字符串。Web 单条命令上限 8 MiB，含文本转义和命令开销。
- addMaps 成功时返回 MapsInfo。count 是本页条数。truncated 为 true 时应提示用户结果不完整。分页、版本选择与权限管理由宿主处理。空页可导入，跳过 fitLayer。失败时已有图层保持原状。普通 GeoJSON 请继续用 addGeoJSON，mapsInfo 对普通图层返回 null，对不存在的名称抛错。
- 更新时配套替换 map.js、map.d.ts 和 WASM。回退到 alpha.5 先移除新增接口及类型引用，再恢复旧文件。旧版通用加载不会保留 Maps 页信息。

Use the original GeoJSON text from a verified SRID 4326 query. The reader accepts one page of 2D points with unique string IDs matching properties.observation_id. Each pick preserves the ID and properties. The returned count covers the current page only. Check truncated before treating a result as complete. Skip fitLayer for an empty page. Loading never contacts a database or fetches more pages. The bundled example uses synthetic observations.

## GeoJSON

```ts
import {createMap} from './map.js'

// Run this example on a fresh canvas.
const bytes = await (await fetch('./eonloci_wasm.wasm')).arrayBuffer()
const canvas = document.querySelector('canvas')!
const viewer = await createMap(canvas, bytes, {
  blank: true,
  onPick: hit => console.log(hit?.type ?? 'No feature')
})
viewer.addGeoJSON('sites', {
  type: 'Feature', id: 'A', properties: {name: '监测点'},
  geometry: {type: 'Point', coordinates: [120,30]}
}, {fill:'#ff733a', stroke:'#ffffff', radius:8, width:2})
viewer.fitLayer('sites')
viewer.setStyle('sites', {fill:'#10846b'})
viewer.setVisible('sites', true)
viewer.moveLayer('sites', 0)
console.log('Layer count', viewer.listLayers().length)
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

## TypeScript 与宿主生命周期 · v0.1.0-alpha.5

解压 Web SDK 后，在目录内启动本地 HTTP 服务并打开 index.html。点击“卸载”，再点“挂载”恢复同一场景。示例附带 example.ts 和编译后的 example.js。运行时使用 map.js 和配套 WASM，类型由 map.d.ts 提供。

```ts
import {createMap, type MapView} from './map.js'

export function attach(canvas: HTMLCanvasElement, bytes: Uint8Array) {
  const owner = new AbortController()
  let map: MapView | undefined
  const ready = createMap(canvas, bytes, {signal: owner.signal}).then(view => {
    if (!owner.signal.aborted) map = view
  }).catch(error => {
    if (!owner.signal.aborted) throw error
  })
  return {
    ready,
    resize() { map?.resize() },
    dispose() { owner.abort() }
  }
}
```

- 为每次挂载创建独立控制器，向宿主注册 dispose 后再等待 ready。已取消的 signal 会使 createMap 拒绝并返回取消原因。初始化期间取消会立即释放画布，已开始的 WASM 编译可能在后台完成，结果会被忽略。不得同时在同一画布上挂载多个实例。
- 组件退出时调用控制器的 abort() 或实例的 destroy()。销毁可重复调用。其余方法对已销毁实例抛出错误。销毁会取消订阅、捕获、动画帧、瓦片请求与重试，断开实例引用，恢复挂载时的画布尺寸属性和未被宿主改动的 touch-action。画布位图会清空。移除 DOM 元素不会自动销毁实例。
- 布局由 ResizeObserver 监听。resize() 可通知 SDK 在下一帧重新读取尺寸，多次调用合并。零宽高时暂停绘制与瓦片请求，pick 返回 null，fitLayer 需要非零尺寸。显示后自动恢复。失去指针捕获、取消手势或失去焦点时终止拖动，不触发点选。
- pick(x,y) 从画布内容区左上角计量，zoom(delta,x,y) 从视口中心计量，向右和向下为正。DPR 1 和 2 都使用 CSS 像素，内部画布每轴最多 4096 像素。仅支持轴对齐的布局与正向缩放。
- 从源码构建时使用 TypeScript 7.0.2。运行 `tsc -p web` 生成 SDK 与声明，`tsc -p web/tsconfig.host.json` 在 target/host 生成示例与浏览器测试。回退到 alpha.4 时移除 signal、resize 及 MapView 类型引用，手动调用 destroy()，成对恢复 JS 和 WASM。

Use one AbortController per host mount. Register cleanup immediately, before awaiting initialization. Abort cancels a pending mount or disposes a live map. A canvas can have one pending or active owner. Detaching a DOM node alone does not dispose the map. Call resize() after layout changes if you need an explicit refresh. The SDK also observes the content size. Coordinates use CSS pixels at both device scales. Pick from the top left and specify zoom anchors relative to the center. On teardown, destroy() is safe to repeat. Other methods reject use after disposal.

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

Use the matching map.js and WASM build together. To roll back to v0.1.2, restore the complete previous SDK directory.
