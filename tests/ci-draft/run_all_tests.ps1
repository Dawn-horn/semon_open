# Semon 本机测试运行脚本（T0-3 · qa-lead）
# PowerShell 兼容（Windows PowerShell 5.1+ / pwsh 7+）
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File tests\ci-draft\run_all_tests.ps1          # 全部
#   powershell -ExecutionPolicy Bypass -File tests\ci-draft\run_all_tests.ps1 -SkipClippy  # 跳过 clippy
#
# 说明：
# - 默认在仓库根目录运行；先 `cd` 到本脚本所在仓库根。
# - 与 GitHub Actions ci.yml 保持一致：server/client 两入口 + build + test + clippy + fmt。
# - 当前本机被 T0-1（windres/version.rc）阻断：任意 cargo 命令都会在 build.rs 失败，
#   脚本会把失败原因汇总输出，便于在 T0-1 修复后一键复跑出基线。
# - 退出码：0 = 全部 PASS；1 = 任一阶段失败。

[CmdletBinding()]
param(
    [switch]$SkipClippy,
    [switch]$SkipFmt,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSCommandPath)   # tests/ci-draft -> 仓库根
Set-Location $root
Write-Host "==> Semon 本机测试运行脚本 @ $root" -ForegroundColor Cyan

$failures = @()

function Invoke-Step {
    param([string]$Name, [scriptblock]$Block)
    Write-Host "`n==> [$Name]" -ForegroundColor Yellow
    try {
        & $Block
        if ($LASTEXITCODE -ne 0) { throw "exit code $LASTEXITCODE" }
        Write-Host "    PASS: $Name" -ForegroundColor Green
    } catch {
        Write-Host "    FAIL: $Name -> $($_.Exception.Message)" -ForegroundColor Red
        $script:failures += $Name
    }
}

# ---- 门禁 G1：服务端测试 ----
Invoke-Step "test server" {
    cargo test --no-default-features --features server
}

# ---- 门禁 G2：客户端测试 ----
Invoke-Step "test client" {
    cargo test --no-default-features --features client
}

# ---- 门禁 G3：clippy 零警告 ----
if (-not $SkipClippy) {
    Invoke-Step "clippy server" {
        cargo clippy --no-default-features --features server -- -D warnings
    }
    Invoke-Step "clippy client" {
        cargo clippy --no-default-features --features client -- -D warnings
    }
}

# ---- rustfmt 检查 ----
if (-not $SkipFmt) {
    Invoke-Step "fmt check" {
        cargo fmt --all -- --check
    }
}

Write-Host "`n========== 汇总 ==========" -ForegroundColor Cyan
if ($failures.Count -eq 0) {
    Write-Host "全部 PASS" -ForegroundColor Green
    exit 0
} else {
    Write-Host ("失败阶段: " + ($failures -join ', ')) -ForegroundColor Red
    Write-Host "提示：若全部失败于 build.rs（windres/version.rc），属 T0-1 环境问题，修复后复跑。"
    exit 1
}
