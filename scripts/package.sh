#!/usr/bin/env bash
# 分发打包：nsh package 出运行时 bundle，再把 models/*.tzf 放进模型位置并归档。
# 用法（在仓库根目录）：bash scripts/package.sh [windows|linux|macos] [all|zh|yue]
# 前置：已跑 scripts/download-models.sh；Rust 工具链需 rustc>=1.97（nsh 0.11.1 要求）。
set -euo pipefail

target="${1:-linux}"
scope="${2:-all}"
root="$(cd "$(dirname "$0")/.." && pwd)"
app="$root/tinyasr-gui"
models="$root/models"
dist="$root/dist"

case "$scope" in
    zh)  required="zh.tzf silero_vad.onnx" ;;
    yue) required="yue.tzf silero_vad.onnx" ;;
    all) required="zh.tzf yue.tzf silero_vad.onnx" ;;
    *) echo "不支持的语言范围: $scope（all|zh|yue）" >&2; exit 1 ;;
esac
for f in $required; do
    [ -f "$models/$f" ] || { echo "缺少模型 $f，先跑 scripts/download-models.sh" >&2; exit 1; }
done
mkdir -p "$dist"

copy_models() {
    local dest="$1"
    rm -rf "$dest"
    mkdir -p "$dest"
    if [ "$scope" = "all" ]; then
        cp -r "$models"/. "$dest"/
    else
        cp "$models/$scope.tzf" "$models/silero_vad.onnx" "$dest"/
        for gz in "$scope.tzf.gz" "silero_vad.onnx.gz"; do
            [ -f "$models/$gz" ] && cp "$models/$gz" "$dest/"
        done
    fi
}

copy_licenses() {
    local dest="$1"
    rm -rf "$dest"
    mkdir -p "$dest"
    cp "$root/LICENSE" "$dest/MITNC-1.0.txt"
    cp "$root/vendor/tinyasr/LICENSE" "$dest/tinyasr-Apache-2.0.txt"
    cp "$root/licenses/silero-vad-MIT.txt" "$dest/"
}
suffix=""
[ "$scope" != "all" ] && suffix="-$scope"

(cd "$root" && nsh package --target "$target")

case "$target" in
    windows)
        out="$root/.nsh/out/tinyasr-gui"
        copy_models "$out/models"
        copy_licenses "$out/licenses"
        (cd "$out/.." && zip -qr "$dist/tinyasr-gui-windows$suffix.zip" tinyasr-gui)
        echo "packaged: $dist/tinyasr-gui-windows.zip"
        ;;
    linux)
        out="$root/.nsh/out/tinyasr-gui"
        copy_models "$out/models"
        copy_licenses "$out/licenses"
        (cd "$out/.." && tar czf "$dist/tinyasr-gui-linux$suffix.tar.gz" tinyasr-gui)
        echo "packaged: $dist/tinyasr-gui-linux.tar.gz"
        ;;
    macos)
        appdir="$(echo "$root"/.nsh/out/*.app)"
        res="$appdir/Contents/Resources/models"
        copy_models "$res"
        copy_licenses "$appdir/Contents/Resources/licenses"
        (cd "$root/.nsh/out" && ditto -c -k --keepParent "$(basename "$appdir")" "$dist/tinyasr-gui-macos$suffix.zip")
        echo "packaged: $dist/tinyasr-gui-macos.zip"
        ;;
    *)
        echo "不支持的 target: $target（windows|linux|macos）" >&2
        exit 1
        ;;
esac
