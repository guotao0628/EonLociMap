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
