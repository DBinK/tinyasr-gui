# tinyasr-gui

tinyasr 中文/粤语麦克风转写测试台（NSH mixed 模式：TSX 界面 + Rust 原生模块）。

- 界面：`App.tsx` + `src/ui/`（终末地风 token 见 `nsh.json`，标准见 `DESIGN.md`）
- Rust：`ext/tinyasr-gui-native` — cpal 采集麦克风并重采样 16 kHz，
  专用 worker 线程本地持有 tinyasr Models/Session（实时流式或整段第二遍）
- 模型：同级目录 `../tinyasr/` 下已解压的 `zh.tzf`（普通话简/繁）、
  `yue.tzf`（粤语）、`silero_vad.onnx`；也可用环境变量 `TINYASR_MODELS_DIR` 指向别处

## 运行

```bash
# nsh 0.11.1 需要 rustc >= 1.97；本机已装 1.99.0，rust-toolchain.toml 已锁定，
# 若 cargo 为 huacnlee 分支不认 toolchain 文件，用环境变量强制：
$env:RUSTUP_TOOLCHAIN = "1.99.0"    # PowerShell
nsh run --target windows            # 在 tinyasr-gui/ 目录内
```

## 检查与测试

```bash
nsh check   # cargo check + TS 类型（对 .nsh/types 生成声明）
nsh build   # 打包/类名检查
nsh test    # headless 交互测试（原生模块以替身注入）
```
