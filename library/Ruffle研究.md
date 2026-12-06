# Ruffle 初步源码研究

日期：2026-11-17。当前研究依据为 reference/FlashGameDownloader/RuffleSource 中已有源码；该目录属于下载器 Git 仓库，不是独立的 Ruffle Git checkout，不能据此确认上游提交。其 Cargo.toml 标注 0.7.1，不能单凭版本字段认定最新。

## 结构与接入

- core：播放器及 AVM1/AVM2 执行核心。
- swf、flv：格式处理。
- render 及其 wgpu/webgl/canvas 子目录：渲染抽象与实现。
- web：WASM 绑定和 TypeScript 播放器 API；packages/selfhosted 为自托管发布相关入口。
- desktop：原生桌面宿主，不能直接当作 Tauri 内嵌控件。
- frontend-utils：可复用的平台后端，例如磁盘存储。
- tests：兼容性回归相关测试材料。

建议先接入离线自托管 Web 构建，避免把 desktop 的窗口和 GUI 整体移植进 Tauri。保持上游独立仓库，不直接改下载器里的副本。

## 已确认的接口

core/src/backend/storage.rs 定义 StorageBackend：get、put、get_size、remove_key；核心存档后端可替换。

web/src/storage.rs 使用 Web Storage 保存 Base64 编码的数据；web/src/builder.rs 从 window.localStorage 创建后端。因此 Web 路线第一版可先验证持久 WebView 数据目录与稳定 origin。迁移、备份、容量限制及原始 URL 参与命名的规则仍需实验，不能把浏览器存储当成已经实现的宿主文件存档。

desktop/src/preferences/storage.rs 可选择磁盘或内存后端，磁盘实现来自 frontend-utils，并支持 save_directory。若未来走原生集成，可复用这一方向，但仍需明确每游戏隔离规则。

web/packages/core/src/public/player/v1.ts 提供 suspend/resume、全屏、traceObserver、callExternalInterface 等接口。suspend 的文档明确会停止帧、脚本和声音，适合后续验证后台暂停。

callExternalInterface 仅调用游戏已经注册的 ActionScript 回调；没有对应回调时返回 undefined。它不是通用读写变量接口。AS3 调试编译 feature avm2_debug 的存在也不代表有稳定的产品级修改器 API。

## 构建与发行

README 列出的源码构建前提包括 Rust 和 Java，Java 用于构建 AS3 内置类。desktop 的示例为 cargo run --release --package=ruffle_desktop。Web 构建还需要 Node/npm 与 WASM 构建流程，详见 web/packages/core/package.json 及其 tools/build_wasm.ts。当前未安装依赖、未编译，不能声称本机工具链已满足要求。

工作区标注 MIT OR Apache-2.0；发行前仍需保留上游许可并核对捆绑依赖的许可。

## 对 FlashBox 的结论

1. 首先验证 WASM 集成，功能入口清楚，初期维护成本较低。
2. 存档有现成机制，但需要证明稳定 origin、重启、资源移动和备份恢复的行为。
3. 修改器是最大技术不确定项：先拿一款游戏研究，可能需要受控存档修改、专用 SWF 适配或内核桥接补丁。
4. 先用铁头小子样本跑通，再补 AS2、AS3、多资源和原生存档样本；单游戏通过不能代表整体兼容。
5. 性能、内存、实际游戏可玩性均尚未测量。此轮是静态源码研究。

## 2026-11-18 · 核对用户下载的上游源码包

直接读取 A:/AppData/Edge/ruffle-master.zip，无需解压、编译或测试。包内工作区版本字段为 0.7.1、Rust edition 2024；ZIP 不带 Git 提交信息，因此不据此断言具体上游提交或最新发布版本。

确认这是一套现代 Rust Flash 重实现，不是旧 Adobe Flash DLL 外包壳。core 提供执行核心，swf 处理格式，desktop/web 分别为原生与 WASM 宿主，render 提供多种渲染后端，video/flv 处理视频，scanner/exporter/tests 为工具及回归材料；不是所有目录都需要随 FlashBox 分发。

源码中的现代优化证据：
- core/src/avm2/optimizer.rs 实际调用类型感知优化、窥孔优化、无效写入消除、死代码消除和 NOP 移除。
- render/wgpu/src/buffer_pool.rs 实现纹理池及缓存，复用 GPU 资源。
- render/wgpu 为现代 GPU 渲染后端；web/Cargo.toml 同时包含 WebGPU、WebGL、wgpu-webgl 和 Canvas 路线。具备这些路线不等于每台机器都会启用最快后端。

决策：FlashBox 当前无需自行优化或重写内核，直接采用 Ruffle 上游方案，工作重心放在宿主、游戏管理、存档及修改器承载。仅在未来出现具体需求且公开接口不足时，再考虑范围明确的桥接补丁。现代实现及上述优化不构成所有游戏性能、兼容或无崩溃的保证。本轮仅静态查看源码，未编译、未测试、未改内核。
