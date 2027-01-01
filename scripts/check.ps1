param()
$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
function Invoke-Check {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Program $($Arguments -join ' ') exited with $LASTEXITCODE"
    }
}
Push-Location $repoRoot
try {
    Push-Location (Join-Path $repoRoot 'src-tauri')
    try {
        Invoke-Check 'cargo' @('fmt', '--check')
        Invoke-Check 'cargo' @('clippy', '--all-targets', '--locked', '--', '-D', 'warnings')
        Invoke-Check 'cargo' @('test', '--locked')
    } finally {
        Pop-Location
    }
    Invoke-Check 'bun' @('--no-env-file', 'run', 'lint')
    Invoke-Check 'bun' @('--no-env-file', 'x', 'tsc', '--noEmit')
    Invoke-Check 'node' @('--test', 'tools/check-package-contents.test.mjs', 'tools/evaluate-fixtures.test.mjs', 'tools/evaluate-incremental.test.mjs')
    Invoke-Check 'node' @('tools/verify-fixtures.mjs')
    Write-Output 'PASS: Omilia checks'
} catch {
    Write-Output "FAIL: Omilia checks: $_"
    exit 1
} finally {
    Pop-Location
}
