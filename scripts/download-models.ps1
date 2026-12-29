# 单文件下载 tinyasr 模型到 models/ 并解压（不克隆上游仓库，模型总量约 113 MB）。
# 用法（在仓库根目录）：pwsh scripts/download-models.ps1
$ErrorActionPreference = 'Stop'

$root  = Split-Path -Parent $PSScriptRoot
$dir   = Join-Path $root 'models'
New-Item -ItemType Directory -Force $dir | Out-Null
$base  = 'https://raw.githubusercontent.com/dkaraush/tinyasr/main/models'

foreach ($f in 'zh.tzf.gz', 'yue.tzf.gz', 'silero_vad.onnx.gz') {
    $out = Join-Path $dir $f
    if (Test-Path $out) { Write-Host "skip $f (已存在)"; continue }
    Write-Host "downloading $f"
    curl.exe -L --fail -o $out "$base/$f"
    if ($LASTEXITCODE -ne 0) { throw "下载失败: $f" }
}

# 解压 .gz：优先 PATH 里的 gzip.exe，找不到时试 Git for Windows 自带的位置
$gzip = Get-Command gzip.exe -ErrorAction SilentlyContinue
if (-not $gzip) {
    foreach ($p in 'C:\Program Files\Git\usr\bin\gzip.exe',
                   'C:\Program Files (x86)\Git\usr\bin\gzip.exe') {
        if (Test-Path $p) { $gzip = Get-Item $p; break }
    }
}
if ($gzip) {
    Push-Location $dir
    & $gzip.Source -dk zh.tzf.gz yue.tzf.gz silero_vad.onnx.gz
    Pop-Location
    Write-Host "解压完成: $dir"
} else {
    Write-Warning "未找到 gzip.exe。文件已下载到 $dir，请用 Git Bash 解压后: cd models; gzip -dk *.gz"
}
