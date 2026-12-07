$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repoRoot = Split-Path -Parent $PSScriptRoot
$fixture = Join-Path $repoRoot ('.tools/tmp/launcher-routing-' + [Guid]::NewGuid().ToString('N'))
$evidence = Join-Path $repoRoot 'docs/evidence/blue-launcher-tester.txt'
$realLaunch = Join-Path $repoRoot 'docs/evidence/manual-launch.json'
$originalLaunchHash = (Get-FileHash -LiteralPath $realLaunch -Algorithm SHA256).Hash
$saved = @{}
foreach ($name in @('OMILIA_SHERPA_ASSETS', 'HF_HOME', 'OMILIA_DISABLE_UPDATER', 'TEMP', 'TMP')) {
    $saved[$name] = [Environment]::GetEnvironmentVariable($name)
}
function Record([string]$message) {
    Write-Output $message
    Add-Content -LiteralPath $evidence -Value $message -Encoding UTF8
}
function Assert([bool]$condition, [string]$message) {
    if (-not $condition) { throw $message }
}
try {
    foreach ($relative in @('tools', 'target/debug/Data', 'src-tauri', 'docs/evidence', '.tools/tmp')) {
        New-Item -ItemType Directory -Path (Join-Path $fixture $relative) -Force | Out-Null
    }
    $launcher = Join-Path $fixture 'tools/start-manual-verification.ps1'
    Copy-Item -LiteralPath (Join-Path $repoRoot 'tools/start-manual-verification.ps1') -Destination $launcher
    Set-Content -LiteralPath (Join-Path $fixture 'target/debug/portable') -Value 'Omilia Portable Mode'
    $env:TEMP = Join-Path $fixture '.tools/tmp'
    $env:TMP = $env:TEMP
    $stub = Join-Path $fixture 'target/debug/omilia.exe'
    Add-Type -OutputAssembly $stub -OutputType ConsoleApplication -TypeDefinition @'
using System;
public static class LauncherCliStub {
 public static int Main(string[] args) {
  if(args.Length == 1 && args[0] == "--help") { Console.WriteLine("Usage: omilia"); return 0; }
  Console.Error.WriteLine("This CLI-only fixture must never launch persistently."); return 7;
 }
}
'@
    $global:RoutingLaunches = New-Object 'System.Collections.Generic.List[object]'
    $global:RoutingExisting = $false
    function Get-Process {
        param([string[]]$Name, [string]$ErrorAction)
        if ($global:RoutingExisting) { [pscustomobject]@{ Id = 777 } }
    }
    function Start-Process {
        param([string]$FilePath, [string]$WorkingDirectory, [string]$WindowStyle, [switch]$PassThru)
        $global:RoutingLaunches.Add([pscustomobject]@{
            FilePath = $FilePath
            WorkingDirectory = $WorkingDirectory
            WindowStyle = $WindowStyle
            PassThru = $PassThru.IsPresent
            SherpaAssets = [Environment]::GetEnvironmentVariable('OMILIA_SHERPA_ASSETS')
        })
        [pscustomobject]@{ Id = 424242 }
    }
    Record 'Scope: isolated copied launcher under app/.tools/tmp; tiny CLI-only compiled stub; mocked Start-Process/Get-Process; no real app, settings, clipboard, microphone or desktop.'
    Record ('LAUNCHER_SHA256=' + (Get-FileHash -LiteralPath $launcher -Algorithm SHA256).Hash)

    $assets = Join-Path $fixture '.tools/streaming-assets'
    Assert (-not (Test-Path -LiteralPath $assets)) 'Fixture must start without Sherpa assets.'
    $env:OMILIA_SHERPA_ASSETS = 'inherited-override-must-not-survive-default-launch'
    & $launcher | Out-Null
    Assert ($global:RoutingLaunches.Count -eq 1) 'Default must launch exactly once.'
    Assert ([string]::IsNullOrEmpty($global:RoutingLaunches[0].SherpaAssets)) 'Default launch inherited a Sherpa override.'
    Assert ($global:RoutingLaunches[0].WorkingDirectory -eq (Join-Path $fixture 'src-tauri')) 'Wrong launch working directory.'
    Assert ($global:RoutingLaunches[0].WindowStyle -eq 'Normal') 'Interactive app not explicitly visible.'
    $report = Get-Content -LiteralPath (Join-Path $fixture 'docs/evidence/manual-launch.json') -Raw | ConvertFrom-Json
    Assert ($report.recognition_mode -eq 'selected_model') 'Default mode is not selected_model.'
    Assert ($null -eq $report.runtime_version) 'Default unexpectedly requires a Sherpa runtime.'
    Assert ($report.ui_launch_requested -and -not $report.release_gate_passed) 'Mock launch report flags invalid.'
    Assert (-not (Test-Path -LiteralPath $assets)) 'Default unexpectedly created/required Sherpa assets.'
    Record 'PASS default_with_inherited_override_and_no_sherpa_assets: one mocked launch, override cleared, selected_model report, runtime null, normal window and contained working directory.'

    $before = $global:RoutingLaunches.Count
    $env:OMILIA_SHERPA_ASSETS = 'checkonly-does-not-launch'
    & $launcher -CheckOnly | Out-Null
    Assert ($global:RoutingLaunches.Count -eq $before) 'CheckOnly launched an app.'
    $report = Get-Content -LiteralPath (Join-Path $fixture 'docs/evidence/manual-readiness.json') -Raw | ConvertFrom-Json
    Assert ($report.recognition_mode -eq 'selected_model' -and -not $report.ui_launch_requested) 'Default CheckOnly report invalid.'
    Record 'PASS default_checkonly_without_sherpa_assets: zero mocked launches, selected_model, ui_launch_requested false.'

    foreach ($relative in @('model', 'runtime')) {
        New-Item -ItemType Directory -Path (Join-Path $assets $relative) -Force | Out-Null
    }
    Set-Content -LiteralPath (Join-Path $assets 'preparation.json') -Value '{"runtime_version":"2.0.1"}'
    Set-Content -LiteralPath (Join-Path $assets 'model/model.json') -Value '{"encoder":{"file":"encoder-epoch-99-avg-1.int8.onnx"},"decoder":{"file":"decoder-epoch-99-avg-1.onnx"},"joiner":{"file":"joiner-epoch-99-avg-1.int8.onnx"},"tokens":{"file":"tokens.txt"}}'
    Set-Content -LiteralPath (Join-Path $fixture 'tools/prepare-streaming.ps1') -Value @'
param([switch]$CheckOnly)
if (-not $CheckOnly) { throw 'Only integrity mode is allowed in this fixture.' }
Add-Content -LiteralPath (Join-Path $PSScriptRoot '../.tools/preparer-called.txt') -Value 'CheckOnly'
exit 0
'@
    $before = $global:RoutingLaunches.Count
    & $launcher -CheckOnly -SherpaStreaming | Out-Null
    Assert ($global:RoutingLaunches.Count -eq $before) 'Sherpa CheckOnly launched an app.'
    $report = Get-Content -LiteralPath (Join-Path $fixture 'docs/evidence/manual-readiness.json') -Raw | ConvertFrom-Json
    Assert ($report.recognition_mode -eq 'sherpa_streaming_override') 'Explicit Sherpa mode not reported.'
    Assert ($report.asset_integrity -eq 'PASS' -and $report.runtime_version -eq '2.0.1') 'Explicit Sherpa preflight/report not run.'
    Assert (-not $report.ui_launch_requested) 'Sherpa CheckOnly requested UI.'
    Assert (@(Get-Content -LiteralPath (Join-Path $fixture '.tools/preparer-called.txt')).Count -eq 1) 'Sherpa integrity helper not called exactly once.'
    Record 'PASS explicit_sherpa_checkonly: integrity helper CheckOnly invoked once, explicit mode/runtime reported, zero mocked app launches.'

    $env:OMILIA_SHERPA_ASSETS = 'wrong-inherited-root'
    & $launcher -SherpaStreaming | Out-Null
    Assert ($global:RoutingLaunches.Count -eq ($before + 1)) 'Explicit Sherpa must launch once.'
    Assert ($global:RoutingLaunches[$before].SherpaAssets -eq $assets) 'Explicit Sherpa did not replace inherited env with checked fixture assets.'
    $report = Get-Content -LiteralPath (Join-Path $fixture 'docs/evidence/manual-launch.json') -Raw | ConvertFrom-Json
    Assert ($report.recognition_mode -eq 'sherpa_streaming_override' -and $report.ui_launch_requested) 'Explicit launch report invalid.'
    Assert (@(Get-Content -LiteralPath (Join-Path $fixture '.tools/preparer-called.txt')).Count -eq 2) 'Explicit Sherpa launch did not repeat integrity preflight.'
    Record 'PASS explicit_sherpa_launch: checked fixture asset root overrides inherited env, integrity helper called, explicit mode reported.'

    $global:RoutingExisting = $true
    $before = $global:RoutingLaunches.Count
    $rejected = $false
    try { & $launcher | Out-Null } catch { $rejected = $_.Exception.Message -like '*already running*' }
    Assert $rejected 'Running process was not rejected.'
    Assert ($global:RoutingLaunches.Count -eq $before) 'Running process path launched a duplicate.'
    Record 'PASS existing_instance_refusal: expected error, no duplicate mocked launch.'

    Assert ((Get-FileHash -LiteralPath $realLaunch -Algorithm SHA256).Hash -eq $originalLaunchHash) 'Real launch evidence changed during isolated tests.'
    Record 'REAL_MANUAL_LAUNCH_EVIDENCE_UNCHANGED=true'
    Record 'ISOLATED_ROUTING_CASES_PASS=5; integrity and UI start mocked only, not speech or paste proof.'
} finally {
    foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable($name, $saved[$name]) }
}
