<img src="mark.svg" width="58" alt="EonLociMap">

# EonLociMap

**开源 Rust 二维地图引擎 · An open-source 2D map engine for WebAssembly and Windows**

[在线体验](https://guotao0628.github.io/EonLociMap-website/) · [English demo](https://guotao0628.github.io/EonLociMap-website/?lang=en) · [Web SDK](web/) · [路线图](ROADMAP.md) · [Apache-2.0](LICENSE)

v0.2.0 开发预览。支持本地 GeoJSON 点、线、面图层、样式与属性拾取。[更新日志](CHANGELOG.md) · 拖动滨河街区、以光标为中心缩放，查看五个模拟站点。示例为合成数据，不表示真实地点。默认不访问地图服务。

The preview shares Web Mercator camera math and a CPU renderer across a Windows window and a browser canvas. The web adapter also accepts XYZ tiles. The offline scene is finite. Reset the view if you pan outside it. Click a feature to inspect its attributes. No GPU backend or published npm package yet.

## Windows

安装稳定版 Rust（本版使用 1.100.0 测试）与 MSVC C++ 构建工具。拖动平移，滚轮缩放，空格复位。按 1–3 切换图层，点击查看标题栏属性。打开本地文件可运行下方第二条命令。

```sh
cargo run --locked --release -p eonloci-map
cargo run --locked --release -p eonloci-map -- fixtures/river.geojson
```

## Build & test

```sh
cargo test --workspace --locked
cargo run --locked -p eonloci-map -- --smoke
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p eonloci-wasm --target wasm32-unknown-unknown
```

将编译出的 `target/wasm32-unknown-unknown/release/eonloci_wasm.wasm` 和 [web/map.js](web/map.js) 放到同一静态站点。参见 [官网源码](https://github.com/guotao0628/EonLociMap-website)。

## Workspace

| Crate | Responsibility |
| --- | --- |
| core | WGS84 lon/lat ↔ normalized Web Mercator, camera and cursor anchor |
| source | XYZ tile coverage, clipping and wrap |
| render | CPU rasterization of the synthetic scene using tiny-skia |
| wasm | Browser exports and owned frame buffers |
| map | Windows UI and headless smoke test |

[Contributing](CONTRIBUTING.md) · [Notices](NOTICE) · [Dependency licenses](THIRD_PARTY.txt)
