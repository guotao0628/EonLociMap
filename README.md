<img src="mark.svg" width="58" alt="EonLociMap">

# EonLociMap

**开源地图开发库 · Windows x64 与 Web 二维地图**

v0.1.3 提供二维地图绘制、GeoJSON 图层、要素拾取和 XYZ 瓦片。项目的长期目标是统一二维与三维地图开发接口。三维视图和原生移动 SDK 仍在[规划中](ROADMAP.md)。

EonLociMap is an open-source mapping library. The Windows x64 and Web SDK support 2D rendering, GeoJSON layers, feature picking and XYZ tiles. A shared 2D and 3D interface and native mobile SDKs are planned.

[在线体验](https://guotao0628.github.io/EonLociMap-website/) · [English demo](https://guotao0628.github.io/EonLociMap-website/?lang=en) · [Web SDK](web/) · [路线图](ROADMAP.md) · [Apache-2.0](LICENSE)

**[v0.1.3 正式版 · Windows x64 / Web SDK](https://github.com/guotao0628/EonLociMap/releases/tag/v0.1.3)**

Windows 便携程序未签名。解压后运行 `eonloci-map.exe`。旧预览用户请显式选择新标签，保留原目录以便回退。

当前源码支持本地 GeoJSON 点、线、面图层、样式与属性拾取。[更新日志](CHANGELOG.md) · 拖动滨河街区、以光标为中心缩放，查看五个模拟站点。示例为合成数据，不表示真实地点。默认不访问地图服务。

The library shares Web Mercator camera math and a CPU renderer across a Windows window and a browser canvas. The web adapter also accepts XYZ tiles. The offline scene is finite. Reset the view if you pan outside it. Click a feature to inspect its attributes. No GPU backend or published npm package yet.

## v0.1.3 · 二维功能范围 / 2D feature scope

Windows x64 便携程序和 Web SDK 沿用 v0.1.2 的命令行参数和 [TypeScript 声明](web/map.d.ts)。Web 接口包括 createMap 和 19 个实例方法。Windows 通过本地程序使用，浏览器通过 JavaScript 和 WASM 接入。内部 WASM 指针仅供配套 SDK 使用。

| 功能 | Windows x64 | Web SDK |
| --- | --- | --- |
| 二维视图、CPU 绘制、万点拾取 | 本地窗口、离屏自检 | Canvas、CSS 像素坐标 |
| GeoJSON | 本地文件，数字键切换图层 | 六类几何、样式、顺序、显隐和拾取 |
| XYZ | 本地或 HTTP(S) PNG，R 刷新，Tab 切源 | URL 模板、缓存统计、暂停与恢复 |
| 宿主交互 | 拖动、滚轮、空格复位，失焦取消拖动 | 方向键、+ / -、Home，支持取消挂载与销毁 |
| EonLociDB Maps | --maps 4326 FILE | addMaps、mapsInfo |

This release retains the v0.1.2 Windows CLI and TypeScript declarations. Use the portable app on Windows or the matched JS, declarations and WASM in a browser. Test data is synthetic. The viewer accepts one verified EPSG:4326 observation page at a time. Database connections, automatic paging, GPU rendering, 3D and native mobile SDKs are outside this release.

万点图层中，确定落在填充点内部的点击可省去拾取掩膜。边缘、低透明度填充、空心点和复杂几何保留像素检查。拾取仍返回最上层可见要素，点击容差不变。见[万点复测方法](BENCHMARK.md)。

A click safely inside a filled point can skip rasterizing the pick mask. Borders, faint fills, hollow symbols and paths still use the original pixel test. Stacking and the pick tolerance are unchanged.

下载后使用 `Get-FileHash .\EonLociMap-v0.1.3-*.zip -Algorithm SHA256` 对照同一版本的 SHA256SUMS.txt。将压缩包解压到空目录。Windows 端运行 `.\eonloci-map.exe --version` 和 `.\eonloci-map.exe --smoke`，Web 端通过 HTTP 提供整个示例目录并打开 index.html。升级时切换到新目录，确保 JS、声明和 WASM 同步更新。回退可恢复 [v0.1.2](https://github.com/guotao0628/EonLociMap/releases/tag/v0.1.2) 原目录。Windows 程序未签名。当前验证限 Windows x64 和 Edge 浏览器，不保证其他平台或任意规模数据的表现。

v0.1.3 优化二维点要素的解析和描边。Windows 可在纯白或全透明背景上复用小圆点像素。每个绘制线程最多保留 512 个，像素合计不超过 1 MiB，另有索引和分配开销。Web 复用同尺寸的稀疏叠加层时，只清理上一张缓存画面写入的像素。模块初始化、数据导入、重复绘制和新视图分别测量。详见[对照方法](BENCHMARK.md)。

Point lookup narrows searches within a row. After resizing, the Web SDK can reuse sparse overlays for an exact match of both camera and dimensions. New views still require rendering.

## Web SDK · TypeScript

组件支持挂载、取消与销毁。可在初始化前传入 `AbortSignal`，在组件卸载时调用 `abort()`。布局变化由 SDK 自动监听，宿主也可调用 `resize()`。详见[示例源码](web/example.ts)和[接入指南](web/README.md)。

The Web SDK ships as compiled JavaScript with TypeScript declarations. The host may cancel a pending mount or dispose a live map with one AbortSignal. Use one owner per canvas.

## Windows

安装稳定版 Rust（本版使用 1.100.0 测试）与 MSVC C++ 构建工具。拖动平移，滚轮缩放，空格复位。按 1–3 切换图层，点击查看标题栏属性。打开本地文件可运行下方第二条命令。

```sh
cargo run --locked --release -p eonloci-map
cargo run --locked --release -p eonloci-map -- fixtures/river.geojson
```

## EonLociDB Maps · GeoJSON

从已核实为 EPSG:4326 的查询导出一页观测点，按经度、纬度传入。下载包附带独立的[合成样例](fixtures/maps.geojson)，用下面的命令在解压目录打开。

```powershell
.\eonloci-map.exe --maps 4326 maps.geojson
.\eonloci-map.exe --smoke --maps 4326 maps.geojson
.\eonloci-map.exe --maps 4326 maps.geojson --maps-pick 110.02 30.04
```

标题栏和自检输出保留版本、页内数量和截断标志。显式使用 `--maps-pick` 会在缩放级别 18 以所给经纬度为视图中心，输出该像素拾取到的要素和属性。请留意输出中的数据。Web 使用 [addMaps 与 mapsInfo](web/README.md)。导入操作只读本地数据，不连接数据库，也不自动补齐截断页。

The Windows viewer and Web SDK read a single EonLociDB Maps observation page. Verify the query SRID before import. Use the CLI's `geojson` export with longitude first. A truncated page contains only part of a result. The included file is synthetic and works without a database.

## XYZ 瓦片

Windows 便携包和 Web SDK 均附带四张合成编号瓦片。解压后在 Windows 目录运行以下命令。源码用户可先执行 `node fixtures/xyz.mjs tiles` 生成同一份数据。

```powershell
.\eonloci-map.exe --xyz "tiles/{z}/{x}/{y}.png"
.\eonloci-map.exe --smoke --xyz "tiles/{z}/{x}/{y}.png"
```

首次显示 zoom 1 的四张瓦片。示例仅含这一级。支持本地路径与显式指定的 HTTP(S) PNG 模板。重复传入 `--xyz` 可按 Tab 切源，按 R 刷新，空格复位。可用 `--tile-concurrency 8` 及 `--tile-cache-bytes 134217728` 限制工作线程与缓存。单张 PNG 最大 4 MiB，边长不超过 1024 像素，要求正方形。请使用有权访问的服务并提供必要署名。Windows 使用 WinHTTP，不自动跟随重定向。默认示例不发起网络请求。

The Rust source crate schedules visible tile requests, merges world copies, tracks retry delays and bounds the decoded image cache. Windows accepts a local directory template or HTTP(S) PNG URL. [Web SDK options](web/README.md) cover source switching, refresh and statistics. The tests use generated tiles and a temporary loopback server.

## GeoJSON 图层校验

在 Windows 上用 `eonloci-map.exe dateline.geojson` 打开包内的[跨日期线样例](fixtures/dateline.geojson)，或在官网选择该文件。六个要素分别演示点、线、带洞面及三类多部件。点击西站查看长字符串 ID，点击地块中间的洞应为空。详见 [输入限制与升级说明](web/README.md)。

Run `node web/parity.mjs` after both builds. It compares the demo, exercises 13 positions across the dateline and verifies that both targets reject the same 14 invalid batches.

## Build & test

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo run --locked -p eonloci-map -- --smoke
cargo run --locked -p eonloci-map -- --smoke fixtures/river.geojson
cargo build --locked --release -p eonloci-map
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p eonloci-wasm --target wasm32-unknown-unknown
node web/smoke.mjs
node web/parity.mjs
```

Web SDK 使用 TypeScript 7.0.2。运行 `tsc -p web` 编译 SDK 与声明，再运行 `tsc -p web/tsconfig.host.json` 编译示例和生命周期测试。安装 Playwright 并准备 Edge 后，运行 `node web/browser.cjs` 复测两种像素比。

将编译出的 `target/wasm32-unknown-unknown/release/eonloci_wasm.wasm` 和 [web/map.js](web/map.js) 放到同一静态站点。参见 [官网源码](https://github.com/guotao0628/EonLociMap-website)。

## 10,000-point benchmark

```sh
cargo build --locked --release -p eonloci-map --example points
node web/points.mjs points.json
```

请先按上文构建 WASM。每次生成 100 × 100 个点，视图为 960 × 600、zoom 12。测试连续平移、中心点命中和空白处未命中。完整方法见 [性能测试](BENCHMARK.md)。[双端实测](https://guotao0628.github.io/EonLociMap-website/bench.html)

## Workspace

| Crate | Responsibility |
| --- | --- |
| core | WGS84 lon/lat ↔ normalized Web Mercator, camera and cursor anchor |
| source | XYZ coverage, request scheduling and cache accounting |
| render | CPU rasterization of the synthetic scene using tiny-skia |
| wasm | Browser exports and owned frame buffers |
| map | Windows UI and headless smoke test |

[Contributing](CONTRIBUTING.md) · [Notices](NOTICE) · [Dependency licenses](THIRD_PARTY.txt)
