# Package PlayStation Visual Lab into a standalone single-file Windows x64 executable and ZIP archive.
$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
$NativeDir = Join-Path $RootDir "native"
$DistDir = Join-Path $RootDir "dist"
$Version = "1.1.0"

Write-Host "==> Building optimized Windows x64 release binary (psvl v$Version)..."
Push-Location $NativeDir
try {
    cargo build --release -p psvl-app
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }
} finally {
    Pop-Location
}

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
$SrcExe = Join-Path $NativeDir "target\release\psvl.exe"
$StandaloneExe = Join-Path $DistDir "PlayStation Visual Lab.exe"
$ZipPath = Join-Path $DistDir "PlayStation-Visual-Lab-v$Version-Windows-x64.zip"

Copy-Item -Force $SrcExe $StandaloneExe
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path $StandaloneExe -DestinationPath $ZipPath -CompressionLevel Optimal

Write-Host "==> Done!"
Write-Host "    Standalone EXE: $StandaloneExe"
Write-Host "    Windows ZIP   : $ZipPath"
