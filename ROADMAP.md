# EonLociMap · 开发路线

## 当前预览 · v0.1.0-alpha.1

- Windows x64 和 WebAssembly 共用 Rust 视图及 CPU 绘制代码。
- 在离线合成街区拖动、缩放、切换图层并点选站点。用同一份 [GeoJSON](fixtures/river.geojson) 比较两个平台的结果。
- 载入本地点线面、多部件及带洞面，支持图层样式、排序、拾取和跨日期线定位。浏览器端可接入 XYZ。

## 探索方向

后续将重点评估大图层拾取、瓦片缓存、浏览器生命周期和外部数据互操作。GPU 渲染、多投影、编辑工具、矢量瓦片及时间轴仍在规划中。

The preview targets small local datasets. Large-layer performance, tile caching and interoperability are areas for further testing. GPU rendering, additional projections, editing, vector tiles and time controls are planned.

[使用示例](README.md) · [Web SDK](web/README.md) · [更新记录](CHANGELOG.md)
