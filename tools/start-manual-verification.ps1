param([switch]$CheckOnly)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..')).TrimEnd('\')
function Assert-LocalPath {
    param([string]$Path)
    $absolute = [IO.Path]::GetFullPath($Path)
    if ($absolute -ne $repoRoot -and -not $absolute.StartsWith($repoRoot + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Verification paths must remain inside the repository.'
    }
    $current = $absolute
    while ($true) {
        if (Test-Path -LiteralPath $current) {
            $item = Get-Item -LiteralPath $current -Force
            if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                throw "Verification path is a link: $current"
            }
        }
        if ($current -eq $repoRoot) { break }
        $current = [IO.Path]::GetDirectoryName($current)
    }
    return $absolute
}

$binary = Assert-LocalPath (Join-Path $repoRoot 'target/debug/omilia.exe')
$marker = Assert-LocalPath (Join-Path $repoRoot 'target/debug/portable')
$data = Assert-LocalPath (Join-Path $repoRoot 'target/debug/Data')
$workingDirectory = Assert-LocalPath (Join-Path $repoRoot 'src-tauri')
$reportFile = if ($CheckOnly) { 'manual-readiness.json' } else { 'manual-launch.json' }
$reportPath = Assert-LocalPath (Join-Path $repoRoot ('docs/evidence/' + $reportFile))
$tempPath = Assert-LocalPath (Join-Path $repoRoot '.tools/tmp')
if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw 'Build the embedded-UI Omilia app first; see BUILD.md.' }
if (-not (Test-Path -LiteralPath $data -PathType Container)) {
    throw 'The portable Data directory must already exist; no app was started.'
}
if (-not (Test-Path -LiteralPath $marker -PathType Leaf) -or
    (Get-Content -LiteralPath $marker -Raw).Trim() -notin @('Omilia Portable Mode')) {
    throw 'A valid portable marker is required; no app was started.'
}
if (-not (Test-Path -LiteralPath $workingDirectory -PathType Container)) { throw 'Missing src-tauri working directory.' }

# The application verifies and manages the selected TinyASR language pack.
# This integrity-only launcher does not request models or download anything.
$recognitionMode = 'tinyasr'
$assetIntegrity = 'UNVERIFIED: language packs are checked by the application'

# Help exits in Clap before Tauri/app initialization. No UI, clipboard or mic.
$help = & $binary --help
if ($LASTEXITCODE -ne 0 -or -not ($help -match 'Usage:')) { throw 'App CLI smoke check failed; no app was started.' }
$running = @(Get-Process -Name omilia -ErrorAction SilentlyContinue).Count -gt 0
$report = [ordered]@{
    checked_at_utc = [DateTime]::UtcNow.ToString('o')
    readiness_passed = $true
    ready_to_start = -not $running
    existing_dictation_process = $running
    binary = 'target/debug/omilia.exe'
    binary_sha256 = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash.ToLowerInvariant()
    binary_bytes = (Get-Item -LiteralPath $binary).Length
    recognition_mode = $recognitionMode
    asset_integrity = $assetIntegrity
    portable_marker = 'PASS'
    app_data = 'target/debug/Data'
    working_directory = 'src-tauri'
    ui_launch_requested = $false
    live_tests_performed = $false
    release_gate_passed = $false
    next_action = 'Open language settings, select an installed language and wait for readiness, then test in a disposable editor.'
}
function Save-Readiness {
    [IO.File]::WriteAllText($reportPath, ($report | ConvertTo-Json -Depth 4) + "`n", (New-Object Text.UTF8Encoding($false)))
}
Save-Readiness
if ($CheckOnly) {
    Write-Output "PASS: app/portable/assets readiness; no UI, microphone or clipboard test performed. Report: $reportPath"
    return
}
if ($running) { throw 'Omilia or the previous Omilia build is already running. Exit it before starting the verified portable instance.' }

$env:OMILIA_DISABLE_UPDATER = '1'
New-Item -ItemType Directory -Path $tempPath -Force | Out-Null
$env:TEMP = $tempPath
$env:TMP = $tempPath
# This is the interactive app the person performing the matrix needs to see.
$app = Start-Process -FilePath $binary -WorkingDirectory $workingDirectory -WindowStyle Normal -PassThru
$report.ui_launch_requested = $true
$report.ready_to_start = $false
$report.existing_dictation_process = $true
$report['started_process_id'] = $app.Id
$report.next_action = 'App start requested with TinyASR. Confirm readiness, then perform the manual tests in a disposable editor.'
Save-Readiness
Write-Output "Started Omilia. Recognition mode: $recognitionMode."
Write-Output 'Use harmless test text and complete docs/MANUAL_TESTS.md. Live tests remain pending until recorded.'
