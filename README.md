# tinyasr 测试台（tinyasr-gui）

基于 [tinyasr](https://github.com/dkaraush/tinyasr) 的中文/粤语语音转文字测试应用，
NSH mixed 模式：TypeScript 界面（TSX）+ Rust 原生模块（麦克风采集、模型推理）。
支持实时流式转写与整段录音两种模式，普通话（简/繁）与粤语各有独立模型。

## 界面截图

![宽窗双列布局](docs/screenshots/wide.png)

![窄窗单列布局](docs/screenshots/narrow.png)

窗口最小尺寸 600×520（逻辑点，拖动下限），默认 1040×680；宽度 ≥900（逻辑点）切换双列工作区，窄于此为单列。

## 目录

| 路径 | 内容 |
|---|---|
| `App.tsx`、`src/ui/`、`ext/` | 本应用：TSX 界面、`ext/` Rust 模块（cpal 采集 + tinyasr 推理）、组件层 |
| `vendor/tinyasr/` | 上游 tinyasr 源码快照（逐文件引入，无模型），见该目录 `VENDOR.md`，Apache-2.0 |
| `models/` | 模型文件（git 忽略，需下载）：`zh.tzf` 普通话、`yue.tzf` 粤语、`silero_vad.onnx` VAD |
| `scripts/` | `download-models.ps1/.sh` 下载模型；`package.ps1/.sh` 打分发包 |

## 快速开始

1. 下载模型（约 113 MB，单文件下载不克隆上游全仓）：

   ```pwsh
   scripts/download-models.ps1    # Windows
   ```
   ```bash
   bash scripts/download-models.sh   # macOS / Linux
   ```

2. 运行（需要 Rust 工具链；NSH 0.11.1 要求 rustc >= 1.97）：

   ```bash
   nsh run --target windows        # 或 macos / linux / android（需各自工具链）
   ```

   若 cargo 是 huacnlee 分支不认 `rust-toolchain.toml`，先设环境变量强制工具链：
   PowerShell：`$env:RUSTUP_TOOLCHAIN = '1.99.0'`。

3. 界面操作：选语言（普通话简/繁、粤语）→ 选模式（实时转写 / 整段录音）→
   「开始录音」对麦克风说话 → 「停止」定稿。首次使用某个模型需加载数秒。

模型查找顺序：环境变量 `TINYASR_MODELS_DIR` → exe 同级 `models/`（分发包布局）
→ macOS `.app/Contents/Resources/models/` → 开发布局的 `../models/`。

## 打分发包（自带模型）

```pwsh
scripts/package.ps1              # Windows 全量：dist/tinyasr-gui-windows.zip
scripts/package.ps1 -Lang zh     # 只含普通话：dist/tinyasr-gui-windows-zh.zip
```
```bash
bash scripts/package.sh linux    # Linux 全量：dist/tinyasr-gui-linux.tar.gz
bash scripts/package.sh linux zh # Linux 只含普通话
bash scripts/package.sh macos    # macOS：.app 内含模型（第二参数选语言范围 all|zh|yue）
```

包内布局：可执行文件与 `models/` 同级（macOS 为 `.app/Contents/Resources/models/`），
解压即用，不依赖仓库目录结构。范围 `all` 递归拷整个 `models/`，`zh`/`yue` 只拷该语言
权重（含 .gz）+ 共用 VAD。Android 需另行把模型打进 APK 并适配运行时加载路径，脚本暂不支持。

## 检查与测试

```bash
nsh check   # 类型检查（cargo check + TS，仓库根目录执行）
nsh check   # 类型检查（cargo check + TS）
nsh build   # 打包/类名检查
nsh test    # headless 交互测试 + Rust 单元测试
```

## 许可证

应用代码采用 MITNC-1.0（MIT + No Claude License，SPDX：`LicenseRef-MITNC-1.0`，见根目录 `LICENSE`，
上游原文：https://github.com/the-shop/mitnc/releases/tag/v1.0）；
vendored 的 tinyasr 为 Apache-2.0，见 `vendor/tinyasr/LICENSE`。
