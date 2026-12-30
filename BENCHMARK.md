# 10,000-point benchmark · 万点性能测试

Run the commands in [README](README.md) on Windows x64 with a release build. The harness writes raw milliseconds, peak bytes, input and binary hashes, runtime details and summary statistics to the output file.

## 样例和环境

- 合成 WGS84 网格，100 行 × 100 列，步距 0.05°，ID 从 0 到 9999。中心 (0°, 0°)，zoom 12，960 × 600。整层有一万点，当前视口只显示局部，不能将此数据解释成一万点同时可见。
- 每版 5 个新 Windows 进程和 5 个新 WASM 实例。每轮每项预热 20 次。每次平移 3 像素，每 10 帧反向，每轮测 120 帧。中心 (0,0) 应命中 ID 5050，偏移 (64,64) 应为空，两者每轮各测 300 次。
- 合并每端同类样本，按升序取第 ceil(N × p) 个值。P50、P95 反映这次测量中的典型耗时和较慢一端，不代表所有设备。峰值取五轮最大值。加载耗时单列，未计入拖动时间。
- 原生端用与应用相同的 Layers::paint 和 Layers::pick。为保证新旧版比较一致，原生计时每帧都新建透明 Pixmap，不含窗口展示。WASM 由 Node.js 驱动，调用 overlay，包含透明通道转换；拾取包含 JSON 命令往返。两端均不含网络、DOM 和显示器合成。
- Windows 统计进程峰值工作集，WASM 统计实例线性内存高水位，不含 JS 堆。两种指标分别做版本内对比，不应横向等同。

## v0.1.3 与 v0.1.2

- 两版在同一设备上交替先后顺序。使用同一份万点数据，每版各运行 20 个 Windows 进程和 20 个 WASM 实例。每轮按上述方法计时，合并每端 2,400 帧计算 P50 和 P95。另看每轮 P95 和后段变化，保留慢帧。
- 加载分开计时。在每版 120 个新 Node.js 进程中，先在内存中准备模块字节和编码后的万点命令，再测模块编译、实例化和首次导入。另测包含 JS 序列化、编码、复制和命令返回的常规导入。不含下载和进程启动。
- 固定尺寸测试会重访相同视图。另测连续新视图和尺寸切换，核对画面、命中、内存高水位和长时间循环结果。原生绘制计时不含窗口合成，Web 计时不含浏览器布局。

Measure module startup separately from data import. Alternate both versions on the same machine. Compare repeated and new views separately, including slow frames. These measurements do not predict network latency or display refresh rates.

## v0.1.2 与 v0.1.1

- 万点变化落点测试交替运行两版。每轮预热 200 次后测 10,000 次命中，依次选择中心附近 5 列 × 3 行，在横向 ±4 和纵向 ±3 像素内改变落点。以原始要素 ID 校验。重复中心、变化落点和空白查询分别统计。
- 使用下方三种画布尺寸复测重复路线。另在每帧切换尺寸的同时平移 (3, 0.125) 像素，连续进入新视图。每组预热 60 帧，再逐帧对比 1,200 帧的 RGBA 并检查线性内存。独立长时运行中交替执行绘制和拾取，核对结果及资源变化。
- Separate stationary clicks from moving clicks. Compare resizes with recurring cameras and continuous movement independently. Measure only overlay generation and check pixels outside the timed section. See the [published results](https://guotao0628.github.io/EonLociMap-website/bench-en.html) for hardware and sample limits.

## v0.1.1 与 v0.1.0

沿用下方 20 组交替测试。固定尺寸平移脚本每 20 帧往返一次，适用于复测重复视图。另以 960 × 600 每帧移动 (3, 0.125) 像素，预热 60 帧后比较 1,200 个连续新视图。对照不同尺寸时，按 960 × 600、961 × 601、640 × 360 循环，每种尺寸连续绘制 20 帧。对照每一帧 RGBA，分别记录耗时与 WASM 线性内存。Windows 同输入另测 60 组独立进程，合并 80 组报告峰值工作集的中位数、P95 和最大值。

The fixed-size benchmark revisits camera positions every 20 frames. Report it separately from 1,200 previously unseen views and 1,200 frames alternating sizes. Compare each frame with the previous release and keep the same sample order, including slow runs. Use 80 fresh processes per Windows build for working-set peaks. These measurements cover the supplied scene and hardware only.

## v0.1.0 与 beta.2

分别使用两个标签的源码和对应 Web SDK，保持工具链、画布与输入相同。每版运行 20 个独立进程，轮流交换两版的先后顺序。保留全部轮次，逐轮对照输入和输出图像摘要，合并帧耗时后计算 P50、P95 和 P99。比较 Windows 进程的峰值工作集时同时记录中位数和最大值。另在同一个实例中持续绘制，检查预热后的内存走势。

Use the same release settings for both tags. Alternate their order for 20 pairs. Compare the median and maximum of process peaks separately from memory growth within one instance. WASM linear memory excludes the browser, Canvas and JS heap. Timings for overlay generation exclude presentation.

## beta.1 与 beta.2 复测 / Comparing beta.1 and beta.2

分别在两个标签下构建相同的 points 示例。将两份发行包的 WASM 与对应的原生示例配对。使用同一份 web/points.mjs，每次传入 1 轮，交替执行 20 对，奇偶对交换先后顺序。每个版本每端合并 6,000 个命中、6,000 个未命中、2,400 个绘制样本和 20 个加载样本。保留各轮原始结果，峰值取 20 轮最大值。校验输入和 WASM 最终帧散列。

中心命中测试测量填充点内部，不能代表边缘、空心符号、重叠点或路径的耗时。Windows 与浏览器另做连续拾取、切换图层和错误恢复检查。Rust 将拾取结果与独立的逐要素栅格检查对照。

Run 20 pairs with alternating order, one run per invocation. Use the same script and matching executable and WASM for each version. Pool the samples within each platform and version before computing quantiles. The center probes measure filled point interiors only. Border and path performance may differ.

## Reproducing the baseline

Use a separate checkout of v0.1.0-alpha.1. Copy only the new native example and its Windows dev-dependency section into the baseline checkout, then compile that example and use the original release WASM. Run the same alpha.2 script for each build.

```sh
node web/points.mjs baseline.json ../baseline/target/release/examples/points.exe ../baseline/eonloci_wasm.wasm 5
node web/points.mjs candidate.json target/release/examples/points.exe target/wasm32-unknown-unknown/release/eonloci_wasm.wasm 5
```

Check that the fixture hash and returned frame hashes agree between versions. The Rust grid regression additionally compares the indexed rendering and hit results with a full traversal. Browser tests exercise the SDK in Edge at device pixel ratios 1 and 2.
