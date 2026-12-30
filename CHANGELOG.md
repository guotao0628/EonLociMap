# Changelog

## 未发布

- 明确二三维一体化前端底层库定位与三端[验收路线](ROADMAP.md)。此次仅更新文档，预览包与接口不变。

## v0.1.0-alpha.2 · CPU 绘制与万点拾取

- 纯点图层按投影纵坐标索引，保留世界环绕、图层顺序、样式和像素拾取语义。混合图层保留顺序遍历。
- 读取 GeoJSON 时借用输入切片，逐项校验后整体提交。Windows 和 WASM 复用同尺寸帧缓冲，浏览器避免逐帧重设画布。
- 新增可复现的 [Windows 与 WASM 万点测试](BENCHMARK.md)。Web SDK 方法签名保持不变，部署时请同时替换 JS 和 WASM。回退时恢复上一版配对文件。

## v0.1.0-alpha.1 · Windows / WebAssembly

- 使用同一份 7 要素合成样例核对原生端与浏览器的绘制和拾取。站点 3 为观景桥。
- 修复非有限视图输入、零尺寸瓦片、拖动误触和超宽画布拾取。限制 WASM 缓冲区，并清理浏览器事件及异步图片回调。
- 支持点线面、多部件、带洞面、跨日期线视图适配和图层排序。保留 CPU 后端。当前不支持 GeometryCollection、空几何或 GPU 绘制。
- 早期预览已撤回。请按完整标签选择本版，旧文件请另存。没有持久化工程格式迁移，回退时切换至原目录。

## v0.2.0 · 已撤回 / Withdrawn

该预览已撤回。以下内容仅作历史记录。

- Load WGS84 Point, LineString and Polygon geometries, including polygon holes, Features and FeatureCollections.
- Add layer styles, visibility, ordering, removal, fit and topmost picking in Rust and the Web SDK.
- Open local files on Windows and in the browser. The shared [river dataset](fixtures/river.geojson) contains seven synthetic features.
- CPU preview for small local layers. Supports MultiPoint, MultiLineString, MultiPolygon and fitting across the antimeridian. Use strings for IDs outside the safe integer range. GeometryCollection, null geometries and GPU acceleration remain unsupported.

## 早期源码快照（原标记 v0.1.0，未正式发行）

Initial Web Mercator camera, synthetic scene, Windows host and WebAssembly adapter.
