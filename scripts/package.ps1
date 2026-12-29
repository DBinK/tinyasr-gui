# Windows 分发打包：nsh package 出 exe+bundle，把 models/*.tzf 同级放进去并压成 zip。
# 用法（在仓库根目录）：pwsh scripts/package.ps1
# 前置：已跑 scripts/download-models.ps1；Rust 工具链需 rustc>=1.97（nsh 0.11.1 要求），
#       huacnlee cargo 用户建议先 $env:RUSTUP_TOOLCHAIN='1.99.0'。
param([ValidateSet('all', 'zh', 'yue')][string]$Lang = 'all')
$ErrorActionPreference = 'Stop'

$root   = Split-Path -Parent $PSScriptRoot
$app    = Join-Path $root 'tinyasr-gui'
$models = Join-Path $root 'models'

$required = switch ($Lang) {
    'zh'    { @('zh.tzf', 'silero_vad.onnx') }
    'yue'   { @('yue.tzf', 'silero_vad.onnx') }
    default { @('zh.tzf', 'yue.tzf', 'silero_vad.onnx') }
}
foreach ($f in $required) {
    if (-not (Test-Path (Join-Path $models $f))) {
        throw "缺少模型 $f，先跑 scripts/download-models.ps1"
    }
}
if (-not $env:RUSTUP_TOOLCHAIN) {
    Write-Warning '未设 RUSTUP_TOOLCHAIN：nsh 0.11.1 需要 rustc>=1.97，请按需设置（如 1.99.0）'
}

Push-Location $root
nsh package --target windows
if ($LASTEXITCODE -ne 0) { Pop-Location; throw 'nsh package 失败' }
Pop-Location

$outDir = Join-Path $root '.nsh/out/tinyasr-gui'
$dest   = Join-Path $outDir 'models'
if (Test-Path $dest) { Remove-Item $dest -Recurse -Force }
New-Item -ItemType Directory -Force $dest | Out-Null
if ($Lang -eq 'all') {
    Copy-Item (Join-Path $models '*') $dest -Recurse -Force
} else {
    Copy-Item (Join-Path $models "$Lang.tzf"), (Join-Path $models 'silero_vad.onnx') $dest -Force
    foreach ($gz in "$Lang.tzf.gz", 'silero_vad.onnx.gz') {
        $src = Join-Path $models $gz
        if (Test-Path $src) { Copy-Item $src $dest -Force }
    }
}
$licDir = Join-Path $outDir 'licenses'
if (Test-Path $licDir) { Remove-Item $licDir -Recurse -Force }
New-Item -ItemType Directory -Force $licDir | Out-Null
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $licDir 'MITNC-1.0.txt') -Force
Copy-Item (Join-Path $root 'vendor/tinyasr/LICENSE') (Join-Path $licDir 'tinyasr-Apache-2.0.txt') -Force
Copy-Item (Join-Path $root 'licenses/silero-vad-MIT.txt') $licDir -Force

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
$zipName = if ($Lang -eq 'all') { 'tinyasr-gui-windows.zip' } else { "tinyasr-gui-windows-$Lang.zip" }
$zip = Join-Path $dist $zipName
Compress-Archive -Path $outDir -DestinationPath $zip -Force
Write-Host "packaged: $zip （含 exe 与 models/，解压即用）"
