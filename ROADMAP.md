# EonLociMap · 开发路线

## 当前预览 · v0.1.0-beta.2

首版范围为 Windows x64 与 Web 二维地图，详见[功能与平台说明](README.md)。Beta 阶段保持 beta.1 的公开参数和类型声明。本轮优化填充点拾取，验证连续操作、视图和图层状态切换。

- Windows x64 和 WebAssembly 共用 Rust 视图及 CPU 绘制代码。
- Windows 和 Web 导入单页 EonLociDB Maps 观测点，保留版本、截断标志、字符串 ID 与属性。查询和分页由宿主处理。
- Web SDK 提供 TypeScript 声明、宿主取消信号和画布尺寸监听。可在挂载前取消、反复卸载及重新挂载。
- 在离线合成街区拖动、缩放、切换图层并点选站点。用同一份 [GeoJSON](fixtures/river.geojson) 比较两个平台的结果。
- 载入本地点线面、多部件及带洞面，支持图层样式、排序、拾取和跨日期线定位。两端支持 XYZ 瓦片请求、失败恢复及有界内存缓存。

- 使用[日期线样例](fixtures/dateline.geojson)核对六种几何、带洞面和字符串 ID。非法批次不改变已加载图层。
- 纯点图层采用有序索引缩小绘制与拾取范围，分批解析 GeoJSON 要素。见 [万点测试](BENCHMARK.md)。

## 二三维一体化前端底层库 · 规划

面向桌面、Web 和移动端，应用负责业务和界面，地图库负责数据、样式、视图与交互。以下为验收目标，当前下载包只含二维能力。

| 阶段 | 计划 | 验收示例 |
| --- | --- | --- |
| M11 统一视图 | 同一实例切换平面、倾斜与三维地球，共用数据源和图层树 | 选择站点 3、隐藏步道，往返 20 次后锚点误差不超过 1 个逻辑像素，样式、顺序和选择不变 |
| M12 地形 | Terrain-RGB、quantized-mesh、影像叠加 | 核对已知高程，缺失数据时标明状态或回退父瓦片 |
| M13 模型 | 3D Tiles、glTF 与屏幕空间误差调度 | 近远切换无空洞，过期请求不覆盖新视图 |
| M14 样式 | GeoJSON 与 MVT 建筑拉伸、标注和属性过滤 | 在平面与立体视图中选中同一栋楼，保留业务 ID |
| M15 移动 | iOS 与 Android 独立绑定和真机验收 | 验证触控、前后台恢复和内存压力。中端设备 720p 连续运行 30 分钟，帧间隔 P95 目标 ≤ 33 ms |

桌面优先提供 Windows 可嵌入视图，Web 计划沿用 WASM 与 TypeScript，移动端计划提供 Swift 和 Kotlin 接口。三维按需加载，后端不可用时返回原因并保留二维地图。按平台、视图和格式分别验收，未通过的组合不标为已支持。

The planned library shares sources, styles and selection across flat, tilted and globe views. Terrain, streamed models and building extrusion will be tested on desktop and web before native mobile validation. Each platform must demonstrate recovery to 2D when 3D is unavailable.

## 探索方向

后续将重点评估大规模混合几何、瓦片持久化、长时间运行稳定性和外部数据互操作。GPU 渲染、多投影、编辑工具、矢量瓦片及时间轴仍在规划中。

The preview targets small local datasets. Large-layer performance, persistent tile caching and interoperability are areas for further testing. GPU rendering, additional projections, editing, vector tiles and time controls are planned.

[使用示例](README.md) · [Web SDK](web/README.md) · [更新记录](CHANGELOG.md)
