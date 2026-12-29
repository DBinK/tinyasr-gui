#!/usr/bin/env bash
# 单文件下载 tinyasr 模型到 models/ 并解压（不克隆上游仓库，模型总量约 113 MB）。
# 用法（在仓库根目录）：bash scripts/download-models.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
dir="$root/models"
mkdir -p "$dir"
base="https://raw.githubusercontent.com/dkaraush/tinyasr/main/models"

for f in zh.tzf.gz yue.tzf.gz silero_vad.onnx.gz; do
    if [ -f "$dir/$f" ]; then
        echo "skip $f (已存在)"
    else
        echo "downloading $f"
        curl -fL -o "$dir/$f" "$base/$f"
    fi
done

gzip -dk "$dir"/zh.tzf.gz "$dir"/yue.tzf.gz "$dir"/silero_vad.onnx.gz
echo "解压完成: $dir"
