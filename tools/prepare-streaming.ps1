param([switch]$CheckOnly)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$assetRoot = Join-Path $repoRoot '.tools/streaming-assets'
$runtimeRoot = Join-Path $assetRoot 'runtime'
$modelRoot = Join-Path $assetRoot 'model'
$metadataPath = Join-Path $assetRoot 'preparation.json'
$utf8 = New-Object System.Text.UTF8Encoding($false)
# Official PyPI metadata: https://pypi.org/pypi/sherpa-onnx-core/2.0.1/json
$wheelName = 'sherpa_onnx_core-2.0.1-py3-none-win_amd64.whl'
$wheelSha = '08890e9ea23ed2f59f81d5840c63b6b5cc8674d0f6e48d9069126a848aa0e022'
$wheelUrl = 'https://files.pythonhosted.org/packages/68/ea/8f02cc34c19d956697dda2f2c470c14cd6b7af77f3ae855c514a86039b68/sherpa_onnx_core-2.0.1-py3-none-win_amd64.whl'
$wheelPath = Join-Path $assetRoot $wheelName
$modelFolder = 'sherpa-onnx-streaming-zipformer-en-2023-06-21'
$hfRoot = "https://huggingface.co/csukuangfj/$modelFolder/resolve/main"
$modelFiles = [ordered]@{ encoder = 'encoder-epoch-99-avg-1.int8.onnx'; decoder = 'decoder-epoch-99-avg-1.onnx'; joiner = 'joiner-epoch-99-avg-1.int8.onnx'; tokens = 'tokens.txt' }

function Invoke-Native {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with exit $LASTEXITCODE" }
}
function File-Hash {
    param([string]$Path)
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}
function Assert-Hash {
    param([string]$Path, [string]$Expected)
    if ($Expected -notmatch '^[a-fA-F0-9]{64}$' -or (File-Hash $Path) -ne $Expected) { throw "SHA256 mismatch: $Path" }
}
function Download-File {
    param([string]$Url, [string]$Path, [string]$Expected = '')
    # Without a published pin or saved preparation manifest, existing model
    # bytes have no acquisition provenance. Preserve them and reacquire.
    if (-not $Expected -and (Test-Path -LiteralPath $Path -PathType Leaf)) {
        $preserved = "$Path.unverified-$([Guid]::NewGuid().ToString('N'))"
        Move-Item -LiteralPath $Path -Destination $preserved
        Write-Warning "Preserved unverified cached asset at $preserved; downloading fresh bytes."
    }
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        $partial = "$Path.partial"
        Invoke-Native 'curl.exe' @('--fail', '--location', '--silent', '--show-error', '--connect-timeout', '15', '--max-time', '1800', '--output', $partial, $Url)
        if ((Get-Item -LiteralPath $partial).Length -eq 0) { throw "Empty download: $Url" }
        if ($Expected) { Assert-Hash $partial $Expected }
        Move-Item -LiteralPath $partial -Destination $Path
    }
    if ($Expected) { Assert-Hash $Path $Expected }
}
function Check-Prepared {
    $saved = Get-Content -LiteralPath $metadataPath -Raw | ConvertFrom-Json
    if ($saved.runtime_version -ne '2.0.1' -or $saved.wheel_sha256 -ne $wheelSha) { throw 'Unexpected prepared runtime identity' }
    Assert-Hash $wheelPath $wheelSha
    Assert-Hash (Join-Path $runtimeRoot 'sherpa-onnx-c-api.dll') $saved.runtime_sha256
    Assert-Hash (Join-Path $runtimeRoot 'onnxruntime.dll') $saved.onnxruntime_sha256
    $modelManifest = Join-Path $modelRoot 'model.json'
    Assert-Hash $modelManifest $saved.model_manifest_sha256
    $model = Get-Content -LiteralPath $modelManifest -Raw | ConvertFrom-Json
    foreach ($role in $modelFiles.Keys) {
        $entry = $model.$role
        if ($entry.file -ne $modelFiles[$role]) { throw "Unexpected $role model filename" }
        Assert-Hash (Join-Path $modelRoot $entry.file) $entry.sha256
    }
}

Push-Location $repoRoot
try {
    if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'This backend targets Windows x64.' }
    if ($CheckOnly) {
        if (-not (Test-Path -LiteralPath $metadataPath -PathType Leaf)) { throw 'Missing preparation.json; complete asset preparation first.' }
        Check-Prepared
        Write-Output 'PASS: prepared asset hashes only; no runtime or recognition executed.'
        return
    }
    Get-Command curl.exe -ErrorAction Stop | Out-Null
    if (-not (Test-Path -LiteralPath $metadataPath -PathType Leaf)) {
        New-Item -ItemType Directory -Path $assetRoot, $runtimeRoot, $modelRoot -Force | Out-Null
        Download-File $wheelUrl $wheelPath $wheelSha
        # A core wheel is a ZIP of DLLs; this does not install/invoke Python.
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [IO.Compression.ZipFile]::OpenRead($wheelPath)
        try {
            $dlls = @($zip.Entries | Where-Object { $_.FullName -match '^sherpa_onnx/lib/[a-zA-Z0-9._-]+\.dll$' })
            $names = @($dlls | ForEach-Object { $_.Name })
            if ($names -notcontains 'sherpa-onnx-c-api.dll' -or $names -notcontains 'onnxruntime.dll' -or @($names | Sort-Object -Unique).Count -ne $names.Count) { throw 'Incomplete/duplicate core DLL entries' }
            foreach ($entry in $dlls) {
                $inputStream = $entry.Open()
                try {
                    $outputStream = [IO.File]::Create((Join-Path $runtimeRoot $entry.Name))
                    try { $inputStream.CopyTo($outputStream) } finally { $outputStream.Dispose() }
                } finally { $inputStream.Dispose() }
            }
        } finally { $zip.Dispose() }
        $modelSource = 'maintainer Hugging Face repository'
        try {
            foreach ($file in $modelFiles.Values) { Download-File "$hfRoot/$file" (Join-Path $modelRoot $file) }
        } catch {
            Write-Warning 'Direct model source failed; trying the original official model archive.'
            Get-Command tar.exe -ErrorAction Stop | Out-Null
            $archive = Join-Path $assetRoot "$modelFolder.tar.bz2"
            Download-File "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/$modelFolder.tar.bz2" $archive
            $stage = Join-Path $assetRoot ('model-stage-' + [Guid]::NewGuid().ToString('N'))
            New-Item -ItemType Directory -Path $stage | Out-Null
            $members = @($modelFiles.Values | ForEach-Object { "$modelFolder/$_" })
            Invoke-Native 'tar.exe' (@('-xf', $archive, '-C', $stage, '--') + $members)
            foreach ($file in $modelFiles.Values) {
                $source = Join-Path (Join-Path $stage $modelFolder) $file
                $destination = Join-Path $modelRoot $file
                if (Test-Path -LiteralPath $destination -PathType Leaf) {
                    if ((File-Hash $source) -ne (File-Hash $destination)) { throw "Model mirrors disagree: $file" }
                } else { Copy-Item -LiteralPath $source -Destination $destination }
            }
            $modelSource = 'official GitHub model archive'
        }
        $manifest = [ordered]@{}
        foreach ($role in $modelFiles.Keys) {
            $file = $modelFiles[$role]
            $manifest[$role] = [ordered]@{ file = $file; sha256 = File-Hash (Join-Path $modelRoot $file); urls = @("$hfRoot/$file") }
        }
        [IO.File]::WriteAllText((Join-Path $modelRoot 'model.json'), (ConvertTo-Json -InputObject $manifest -Depth 5) + "`n", $utf8)
        $metadata = [ordered]@{
            runtime_version = '2.0.1'; wheel_url = $wheelUrl; wheel_sha256 = $wheelSha
            runtime_sha256 = File-Hash (Join-Path $runtimeRoot 'sherpa-onnx-c-api.dll')
            onnxruntime_sha256 = File-Hash (Join-Path $runtimeRoot 'onnxruntime.dll')
            model_source = $modelSource; model_manifest_sha256 = File-Hash (Join-Path $modelRoot 'model.json')
            model_hash_source = 'observed on first trusted-source acquisition; pinned locally thereafter'
        }
        [IO.File]::WriteAllText($metadataPath, (ConvertTo-Json -InputObject $metadata -Depth 4) + "`n", $utf8)
    }
    Check-Prepared
    $sessionEnvironment = Join-Path $repoRoot '.tools/session-env.ps1'
    if (Test-Path -LiteralPath $sessionEnvironment -PathType Leaf) { . $sessionEnvironment }
    Invoke-Native 'cargo' @('check', '--offline', '--manifest-path', 'src-tauri/Cargo.toml', '--features', 'sherpa-streaming')
    Invoke-Native 'cargo' @('build', '--offline', '--manifest-path', 'src-tauri/Cargo.toml', '--features', 'sherpa-streaming', '--bin', 'omilia-streaming-fixture')
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot 'src-tauri/target' }
    $saved = Get-Content -LiteralPath $metadataPath -Raw | ConvertFrom-Json
    Invoke-Native 'node' @('tools/evaluate-streaming.mjs', '--binary', (Join-Path $target 'debug/omilia-streaming-fixture.exe'), '--runtime', (Join-Path $runtimeRoot 'sherpa-onnx-c-api.dll'), '--runtime-sha256', $saved.runtime_sha256, '--bundle', $modelRoot, '--output', (Join-Path $assetRoot 'fixture-results.json'))
    Write-Output 'PASS: actual native streaming fixture partial/WER gate.'
} finally { Pop-Location }
