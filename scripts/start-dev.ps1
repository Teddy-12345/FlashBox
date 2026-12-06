# 开发入口：检查已有依赖后交由 Tauri CLI 管理前端服务与原生进程。
$ErrorActionPreference = 'Stop'
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
Push-Location $projectRoot
try {
    Get-Command node.exe, npm.cmd, cargo.exe -ErrorAction Stop | Out-Null
    if (!(Test-Path -LiteralPath 'node_modules/.bin/tauri.cmd')) {
        throw '缺少前端依赖，请在项目根目录执行 npm ci。'
    }
    & npm.cmd run tauri -- dev
    if ($LASTEXITCODE -ne 0) { throw "开发启动失败，退出码 $LASTEXITCODE" }
} catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
    exit 1
} finally { Pop-Location }
