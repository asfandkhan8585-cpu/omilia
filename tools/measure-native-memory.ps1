$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..')).TrimEnd('\')
$utf8 = New-Object Text.UTF8Encoding($false)
function Local-Path([string]$Relative) {
    $absolute = [IO.Path]::GetFullPath((Join-Path $repoRoot $Relative))
    if (-not $absolute.StartsWith($repoRoot + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Memory measurement paths must stay inside app/.'
    }
    $current = $absolute
    while ($true) {
        if (Test-Path -LiteralPath $current) {
            if (((Get-Item -LiteralPath $current -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                throw "Memory measurement path is a link: $current"
            }
        }
        if ($current -eq $repoRoot) { break }
        $current = [IO.Path]::GetDirectoryName($current)
    }
    return $absolute
}

# Fixed inputs only. Reject links before the existing hash checker reads assets.
$inputs = @(
    'target/debug/omilia-streaming-fixture.exe', 'tools/prepare-streaming.ps1',
    '.tools/streaming-assets/preparation.json', '.tools/streaming-assets/model/model.json',
    '.tools/streaming-assets/sherpa_onnx_core-2.0.1-py3-none-win_amd64.whl',
    '.tools/streaming-assets/runtime/sherpa-onnx-c-api.dll',
    '.tools/streaming-assets/runtime/onnxruntime.dll',
    '.tools/streaming-assets/model/encoder-epoch-99-avg-1.int8.onnx',
    '.tools/streaming-assets/model/decoder-epoch-99-avg-1.onnx',
    '.tools/streaming-assets/model/joiner-epoch-99-avg-1.int8.onnx',
    '.tools/streaming-assets/model/tokens.txt',
    'tests/fixtures/synthetic-05s.wav', 'tests/fixtures/synthetic-30s.wav',
    'tests/fixtures/synthetic-60s.wav'
)
foreach ($relative in $inputs) {
    $path = Local-Path $relative
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing input: $relative" }
}
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Local-Path 'tools/prepare-streaming.ps1') -CheckOnly
if ($LASTEXITCODE -ne 0) { throw 'Prepared asset integrity check failed.' }
$pins = Get-Content -LiteralPath (Local-Path '.tools/streaming-assets/preparation.json') -Raw | ConvertFrom-Json
$run = 'native-memory-' + [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ')
$stdout = Local-Path "docs/evidence/$run-proof.json"
$stderr = Local-Path "docs/evidence/$run-stderr.txt"
$samplesPath = Local-Path "docs/evidence/$run-samples.csv"
$summaryPath = Local-Path 'docs/evidence/native-memory-soak.json'
$binary = Local-Path 'target/debug/omilia-streaming-fixture.exe'
$runtime = Local-Path '.tools/streaming-assets/runtime/sherpa-onnx-c-api.dll'
$bundle = Local-Path '.tools/streaming-assets/model'
$wav = Local-Path 'tests/fixtures/synthetic-05s.wav'
$tempPath = Local-Path '.tools/tmp'
New-Item -ItemType Directory -Path $tempPath -Force | Out-Null
$env:TEMP = $tempPath
$env:TMP = $tempPath
$clock = [Diagnostics.Stopwatch]::StartNew()
$arguments = @('--runtime', ('"{0}"' -f $runtime), '--runtime-sha256', $pins.runtime_sha256,
    '--bundle', ('"{0}"' -f $bundle), '--wav', ('"{0}"' -f $wav), '--soak', '200')
$process = Start-Process -FilePath $binary -ArgumentList $arguments -WorkingDirectory $repoRoot -WindowStyle Hidden -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
$rows = New-Object 'System.Collections.Generic.List[object]'
$timedOut = $false
while (-not $process.HasExited) {
    $process.Refresh()
    if ($process.HasExited) { break }
    $markers = @(Select-String -LiteralPath $stderr -Pattern 'Native soak completed session (\d+)/200')
    $marker = if ($markers.Count) { [int]$markers[-1].Matches[0].Groups[1].Value } else { $null }
    $rows.Add([pscustomobject]@{
        elapsed_ms = [Math]::Round($clock.Elapsed.TotalMilliseconds, 1)
        private_bytes = $process.PrivateMemorySize64
        working_set_bytes = $process.WorkingSet64
        last_logged_session_index = $marker
    })
    if ($clock.Elapsed.TotalMinutes -ge 20) {
        # Only the process created above; no filesystem cleanup or other app control.
        Stop-Process -InputObject $process
        $timedOut = $true
        break
    }
    Start-Sleep -Milliseconds 1000
}
$process.WaitForExit()
$clock.Stop()
[IO.File]::WriteAllLines($samplesPath, [string[]]@($rows | ConvertTo-Csv -NoTypeInformation), $utf8)
function Window-Summary($WindowRows) {
    $window = @($WindowRows | ForEach-Object { $_ })
    if (-not $window.Count) { return $null }
    return [ordered]@{
        samples = $window.Count
        private_min_bytes = ($window | Measure-Object private_bytes -Minimum).Minimum
        private_max_bytes = ($window | Measure-Object private_bytes -Maximum).Maximum
        private_mean_bytes = [Math]::Round(($window | Measure-Object private_bytes -Average).Average)
        working_set_mean_bytes = [Math]::Round(($window | Measure-Object working_set_bytes -Average).Average)
    }
}
$proof = if ((Get-Item -LiteralPath $stdout).Length) { Get-Content -LiteralPath $stdout -Raw | ConvertFrom-Json } else { $null }
$report = [ordered]@{
    checked_at_utc = [DateTime]::UtcNow.ToString('o')
    scope = 'Synthetic accelerated native worker/helper soak; no Tauri UI, microphone, hotkeys, paste or clipboard'
    binary_sha256 = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash.ToLowerInvariant()
    runtime_version = $pins.runtime_version
    process_id = $process.Id
    exit_code = $process.ExitCode
    timed_out = $timedOut
    wall_ms = [Math]::Round($clock.Elapsed.TotalMilliseconds, 1)
    sampling_interval_ms = 1000
    sample_count = $rows.Count
    session_marker_note = 'Zero-based log index; logged every 20 sessions. 200 is the extra forced-failure trial. Memory is queried after reading logs; association is approximate. Late window uses marker 160 through before 180 to exclude the forced trial.'
    before_first_soak_marker = Window-Summary @($rows | Where-Object { $null -eq $_.last_logged_session_index } | Select-Object -First 1)
    after_first_soak_marker = Window-Summary @($rows | Where-Object { $null -ne $_.last_logged_session_index -and $_.last_logged_session_index -eq 0 })
    early_warmed_window = Window-Summary @($rows | Where-Object { $null -ne $_.last_logged_session_index -and $_.last_logged_session_index -ge 20 -and $_.last_logged_session_index -lt 40 })
    late_warmed_window = Window-Summary @($rows | Where-Object { $null -ne $_.last_logged_session_index -and $_.last_logged_session_index -ge 160 -and $_.last_logged_session_index -lt 180 })
    entire_run = Window-Summary $rows
    native_proof_passed = ($null -ne $proof -and $proof.passed -eq $true -and $process.ExitCode -eq 0 -and -not $timedOut)
    proof_record = "docs/evidence/$run-proof.json"
    sample_record = "docs/evidence/$run-samples.csv"
    stderr_record = "docs/evidence/$run-stderr.txt"
    stability_pass_claimed = $false
    release_gate_passed = $false
}
[IO.File]::WriteAllText($summaryPath, ($report | ConvertTo-Json -Depth 6) + "`n", $utf8)
if (-not $report.native_proof_passed) { throw "Native proof failed; see $summaryPath" }
Write-Output "PASS: native proof; $($rows.Count) process memory samples. Measurement only, no leak-free or manual release claim. $summaryPath"
