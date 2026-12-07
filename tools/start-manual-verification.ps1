param([switch]$CheckOnly, [switch]$SherpaStreaming)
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
$assets = Assert-LocalPath (Join-Path $repoRoot '.tools/streaming-assets')
$data = Assert-LocalPath (Join-Path $repoRoot 'target/debug/Data')
$hfHome = Assert-LocalPath (Join-Path $data 'huggingface')
$workingDirectory = Assert-LocalPath (Join-Path $repoRoot 'src-tauri')
$reportFile = if ($CheckOnly) { 'manual-readiness.json' } else { 'manual-launch.json' }
$reportPath = Assert-LocalPath (Join-Path $repoRoot ('docs/evidence/' + $reportFile))
$tempPath = Assert-LocalPath (Join-Path $repoRoot '.tools/tmp')
if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw 'Build the embedded-UI Omilia app first; see STREAMING_SETUP.md.' }
if (-not (Test-Path -LiteralPath $data -PathType Container)) {
    throw 'The portable Data directory must already exist; no app was started.'
}
if (-not (Test-Path -LiteralPath $marker -PathType Leaf) -or
    (Get-Content -LiteralPath $marker -Raw).Trim() -notin @('Omilia Portable Mode', 'Handy Portable Mode')) {
    throw 'A valid portable marker is required; no app was started.'
}
if (-not (Test-Path -LiteralPath $workingDirectory -PathType Container)) { throw 'Missing src-tauri working directory.' }

# The normal launcher honors the model selected in the application. The separate
# Sherpa worker is an explicit developer/manual-test option, never an override
# silently forced on someone who selected Parakeet or another installed model.
$recognitionMode = 'selected_model'
$assetIntegrity = 'NOT_REQUESTED: selected model is managed by the application'
$pins = $null
$fallbackAvailability = 'Selected app model and its readiness are checked by the application'
if ($SherpaStreaming) {
    $recognitionMode = 'sherpa_streaming_override'
    # CheckOnly returns before the preparation helper can download, build or run ASR.
    $preparer = Assert-LocalPath (Join-Path $PSScriptRoot 'prepare-streaming.ps1')
    foreach ($relative in @('preparation.json', 'model', 'runtime')) {
        $null = Assert-LocalPath (Join-Path $assets $relative)
    }
    $pins = Get-Content -LiteralPath (Join-Path $assets 'preparation.json') -Raw | ConvertFrom-Json
    $null = Assert-LocalPath (Join-Path $assets 'model/model.json')
    $manifest = Get-Content -LiteralPath (Join-Path $assets 'model/model.json') -Raw | ConvertFrom-Json
    $null = Assert-LocalPath (Join-Path $assets 'sherpa_onnx_core-2.0.1-py3-none-win_amd64.whl')
    foreach ($dll in @('sherpa-onnx-c-api.dll', 'onnxruntime.dll')) {
        $null = Assert-LocalPath (Join-Path $assets "runtime/$dll")
    }
    $expectedFiles = @{
        encoder = 'encoder-epoch-99-avg-1.int8.onnx'
        decoder = 'decoder-epoch-99-avg-1.onnx'
        joiner = 'joiner-epoch-99-avg-1.int8.onnx'
        tokens = 'tokens.txt'
    }
    foreach ($role in $expectedFiles.Keys) {
        if ($manifest.$role.file -ne $expectedFiles[$role]) { throw "Unexpected $role asset filename." }
        $null = Assert-LocalPath (Join-Path $assets ('model/' + $manifest.$role.file))
    }
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $preparer -CheckOnly
    if ($LASTEXITCODE -ne 0) { throw 'Prepared runtime/model integrity check failed; no app was started.' }

    $fallback = Assert-LocalPath (Join-Path $data 'models/whisper-tiny-Q8_0.gguf')
    $fallbackAvailability = 'UNVERIFIED: select a locally installed batch model in the app'
    if (Test-Path -LiteralPath $fallback -PathType Leaf) {
        $baselinePath = Assert-LocalPath (Join-Path $repoRoot 'docs/evidence/baseline-model.json')
        $baseline = Get-Content -LiteralPath $baselinePath -Raw | ConvertFrom-Json
        if ((Get-FileHash -LiteralPath $fallback -Algorithm SHA256).Hash -ne $baseline.expected_sha256) {
            throw 'Local Whisper Tiny recovery model differs from its recorded SHA256; no app was started.'
        }
        $fallbackAvailability = 'Whisper Tiny bytes verified; selected app model remains unverified'
    }
    $assetIntegrity = 'PASS'
}

# Help exits in Clap before Tauri/app initialization. No UI, clipboard or mic.
$help = & $binary --help
if ($LASTEXITCODE -ne 0 -or -not ($help -match 'Usage:')) { throw 'App CLI smoke check failed; no app was started.' }
$running = @(Get-Process -Name omilia, handy -ErrorAction SilentlyContinue).Count -gt 0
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
    runtime_version = if ($SherpaStreaming) { $pins.runtime_version } else { $null }
    portable_marker = 'PASS'
    app_data = 'target/debug/Data'
    working_directory = 'src-tauri'
    ui_launch_requested = $false
    live_tests_performed = $false
    release_gate_passed = $false
    fallback_model_availability = $fallbackAvailability
    next_action = if ($SherpaStreaming) {
        'Explicit Sherpa override: choose Live overlay, wait for warm readiness, then perform docs/MANUAL_TESTS.md.'
    } else {
        'Open Models, select the installed model you want, wait for loading, then test dictation into a disposable editor. No live app result is inferred from readiness.'
    }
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

$env:OMILIA_SHERPA_ASSETS = if ($SherpaStreaming) { $assets } else { $null }
$env:HF_HOME = $hfHome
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
$report.next_action = if ($SherpaStreaming) {
    'App start requested with explicit Sherpa override. Choose Live overlay and a local recovery model, then perform docs/MANUAL_TESTS.md.'
} else {
    'App start requested using the model selected in the application. Confirm its loading status, then perform docs/MANUAL_TESTS.md with a disposable target editor.'
}
Save-Readiness
Write-Output "Started Omilia. Recognition mode: $recognitionMode."
Write-Output 'Use harmless test text and complete docs/MANUAL_TESTS.md. Live tests remain pending until recorded.'
