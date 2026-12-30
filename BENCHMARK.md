# 10,000-point benchmark · 万点性能测试

Run the commands in [README](README.md) on Windows x64 with a release build. The harness writes raw milliseconds, peak bytes, input and binary hashes, runtime details and summary statistics to the output file.

## 样例和环境

- 合成 WGS84 网格，100 行 × 100 列，步距 0.05°，ID 从 0 到 9999。中心 (0°, 0°)，zoom 12，960 × 600。整层有一万点，当前视口只显示局部，不能将此数据解释成一万点同时可见。
- 每版 5 个新 Windows 进程和 5 个新 WASM 实例。每轮每项预热 20 次。每次平移 3 像素，每 10 帧反向，每轮测 120 帧。中心 (0,0) 应命中 ID 5050，偏移 (64,64) 应为空，两者每轮各测 300 次。
- 合并每端同类样本，按升序取第 ceil(N × p) 个值。P50、P95 反映这次测量中的典型耗时和较慢一端，不代表所有设备。峰值取五轮最大值。加载耗时单列，未计入拖动时间。
- 原生端用与应用相同的 Layers::paint 和 Layers::pick。为保证新旧版比较一致，原生计时每帧都新建透明 Pixmap，不含窗口展示。WASM 由 Node.js 驱动，调用 overlay，包含透明通道转换；拾取包含 JSON 命令往返。两端均不含网络、DOM 和显示器合成。
- Windows 统计进程峰值工作集，WASM 统计实例线性内存高水位，不含 JS 堆。两种指标分别做版本内对比，不应横向等同。

## Reproducing the baseline

Use a separate checkout of v0.1.0-alpha.1. Copy only the new native example and its Windows dev-dependency section into the baseline checkout, then compile that example and use the original release WASM. Run the same alpha.2 script for each build.

```sh
node web/points.mjs baseline.json ../baseline/target/release/examples/points.exe ../baseline/eonloci_wasm.wasm 5
node web/points.mjs candidate.json target/release/examples/points.exe target/wasm32-unknown-unknown/release/eonloci_wasm.wasm 5
```

Check that the fixture hash and returned frame hashes agree between versions. The Rust grid regression additionally compares the indexed rendering and hit results with a full traversal. Browser tests exercise the SDK in Edge at device pixel ratios 1 and 2.
