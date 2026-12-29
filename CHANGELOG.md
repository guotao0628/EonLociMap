# Changelog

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
