# Changelog

## v0.1.3 · 点要素导入与重复绘制

- 常规二维点要素直接解析坐标和属性。含扩展字段、额外坐标或其他几何的记录仍使用完整解析流程。
- Windows 对未裁剪的小圆点检查位置、样式、尺寸及背景后复用像素。Web 模块移除调试符号。Web 在同尺寸缓存画面之间切换时，仅清理上一张画面写过的区域。尺寸变化、图层编辑和完整帧写入后会重新清理画布。
- Windows 参数、Web 接口和二维功能范围不变。Windows 便携程序未签名，回退请恢复完整的 v0.1.2 目录。

This patch optimizes point imports, caches small point sprites on Windows and clears sparse overlays by their previous spans. The CLI and TypeScript interfaces are unchanged. Restore the complete v0.1.2 directory to roll back.

## v0.1.2 · 点图层拾取与变尺寸绘制

- 纯点图层按纵坐标和横坐标排序。查询落在同一纬度且未跨越世界边界时，进一步缩小搜索范围。重叠点保持原来绘制和拾取顺序。
- Web 在切换尺寸时复用合适的像素缓冲区。视图和尺寸精确匹配时可复用稀疏叠加层，所有尺寸共享同一缓存上限。图层变化立即清除相关画面。
- Windows 参数、Web 类型声明和功能范围保持不变。Windows x64 程序未签名。回退时恢复完整的 v0.1.1 目录。

Narrower point searches and bounded reuse of sparse overlays across resizes. Windows CLI and SDK interfaces are unchanged. Restore the complete v0.1.1 folder to roll back.

## v0.1.1 · 属性存储和重复绘制

- 图层使用连续存储保存 GeoJSON 属性，保留空对象、空值、嵌套数据、字符串 ID 和拾取返回格式。
- Web SDK 在相同尺寸下复用近期重复视图的稀疏叠加层。更新图层或尺寸后重新绘制。密集图层超出缓存上限时完整绘制。
- 沿用 v0.1.0 的 Windows 参数、Web 类型声明与功能范围。Windows x64 便携程序未签名。回退时恢复完整的 v0.1.0 目录。

Compact attribute storage and bounded reuse of sparse Web overlays for recurring views. CLI and SDK interfaces are unchanged. Keep the previous release folder for rollback.

## v0.1.0 · Windows x64 与 Web SDK

- 首个正式版支持二维 CPU 绘制、GeoJSON 图层和拾取、XYZ 瓦片、Web 宿主生命周期及单页 EonLociDB Maps 导入。
- 读取 GeoJSON 集合时复用属性和字符串 ID，减少临时复制。Web 透明图层按块跳过空白像素，补充透明度、非整块尺寸、隐藏和重绘测试。
- 沿用 beta.2 的命令行参数与 Web 类型声明。Windows x64 便携程序未签名。升级请解压到独立目录，回退时恢复整套旧文件。

First formal 2D release for Windows x64 and Web. GeoJSON loading moves owned properties and string IDs into the layer. The WASM overlay skips transparent blocks. Keep the matched SDK files together when upgrading or rolling back. The Windows portable app is unsigned.

## v0.1.0-beta.2 · 点拾取和连续操作

- Windows 与 WASM 共用点拾取优化。确定命中填充区域时跳过掩膜绘制，完全透明的图层不参与拾取。其他候选按需使用原来的像素检查。
- 保留三像素容差、图层和要素顺序、长 ID 与属性。新增边缘、跨日期线、空心符号、反复点击、图层替换与失败恢复回归测试。
- 首版范围保持冻结。沿用 beta.1 的 Windows 参数和 Web 类型声明。Windows 便携程序未签名。回退时恢复 beta.1 完整目录。

Windows and WASM avoid rendering a mask for unambiguous point interiors. Ambiguous hits use the original pixel check. Regression coverage includes repeated picks, borders, wrapped copies, hollow symbols and layer replacement. Public interfaces are unchanged. Restore the complete beta.1 package to roll back.

## v0.1.0-beta.1 · 二维综合回归

- 保留 alpha.6 的命令行参数和 Web 类型声明，覆盖离线街区、万点拾取、GeoJSON、XYZ、宿主生命周期和 Maps 观测页。
- Windows 的数字键、空格、R 与 Tab 每次按下只处理一次。焦点丢失或系统取消操作时结束拖动并释放鼠标捕获。
- Web 尊重宿主已取消的键盘、滚轮和按下事件。暂停瓦片时调用 refreshXYZ() 仍保持暂停。配套观测页示例的 Home 和复位按钮定位到观测点。
- 建议整体更新 SDK。回退时恢复 alpha.6 目录。仅供二维开发测试，Windows 便携包未签名。

The Windows viewer ignores repeated shortcut messages and ends dragging on focus loss. The Web SDK respects input already handled by the host and keeps paused tiles paused during a refresh. The Maps sample restores its fitted view on Home. Existing SDK declarations and CLI options are unchanged.

## v0.1.0-alpha.6 · EonLociDB Maps 观测页

- Windows 增加 `--maps 4326 FILE` 和可选的 `--maps-pick LON LAT`。Web 增加 addMaps、mapsInfo 及 MapsInfo 类型。支持明确坐标参考的二维点，保留版本、截断标志、ID 和属性。普通 GeoJSON 入口保持可用。
- 两端提供合成的截断页样例。可另用 EonLociDB CLI 导出的完整页、截断页和空页。只导入单页文件，无需数据库连接。
- 更新时替换完整 SDK。回退至 alpha.5 时移除 Maps 命令或 API 及类型引用，恢复旧目录。旧版通用加载不提供页信息。

- 在首页区分当前二维预览与[后续规划](ROADMAP.md)。Web 街区示例标明合成数据，点选时只显示示例名称和几何类型。SDK 的拾取接口保持不变。

## v0.1.0-alpha.5 · Web SDK 与宿主生命周期

- SDK 改用 TypeScript 严格检查，继续提供可直接使用的 JS 和声明。新增 MapView 类型、可选 signal 与 resize()。随包附带可挂载和卸载的 TypeScript 示例。
- 初始化中止和初始化失败及时释放画布。重复挂载同一画布或 2D 上下文不可用时，createMap 会拒绝。请先销毁旧实例或使用另一张画布。
- 销毁会恢复画布尺寸属性、释放指针捕获并停止回调和瓦片任务。零尺寸暂停，恢复布局后自动刷新。修复缩放容器、超宽画布中的拾取、拖动和缩放锚点。
- 回退至 alpha.4 请撤掉新增选项、类型和 resize() 调用，显式销毁实例并恢复原配套文件。Windows 端功能保持不变。

## v0.1.0-alpha.4 · XYZ 瓦片请求与缓存

- Windows 和 Web 共用请求调度与缓存预算。相同编号合并，优先加载中心瓦片。离开视口或切源后丢弃过期响应。
- 对短暂失败限次退避，支持手动刷新和已缓存父图回退。按图片数量与估算解码字节淘汰不可见项。
- Windows 新增本地和 HTTP(S) PNG 模板。Web SDK 新增 tileOptions、setXYZ、refreshXYZ、tileStats。原有方法保留，请配套替换 JS 与 WASM。回退时恢复 alpha.3 配对文件并移除新增调用。
- 两个包都附带四张离线编号瓦片，仅含 zoom 1。缓存驻留内存，不提供离线下载或磁盘缓存。

## v0.1.0-alpha.3 · GeoJSON 图层

- 对各个 Polygon 独立检查环的闭合、退化、自交和洞的位置。拒绝投影后退化的线、环之间的接触或相交、外部洞和嵌套洞。错误包含要素、部件或环的索引，整批失败时已加载的图层保持原样。
- 跨日期线时按外环范围对齐洞，恰好相差 180° 的边保留输入方向。Windows 根据窗口客户区定位本地文件，标题栏显示要素 ID。浏览器拒绝非有限数值，两端支持带 UTF-8 BOM 的文本。
- [合成样例](fixtures/dateline.geojson)包含六种几何、20 位字符串 ID 和日期线上的带洞面。公开 Web SDK 方法不变，仍需成对更新 JS 与 WASM。
- 旧版能打开的部分退化几何或相接的环会被拒绝。请先修正源数据，或切回 alpha.2 目录。MultiPolygon 各面间的拓扑关系不在检查范围内。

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
