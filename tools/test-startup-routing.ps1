$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repoRoot = Split-Path -Parent $PSScriptRoot
$fixture = Join-Path $repoRoot ('.tools/tmp/launcher-routing-' + [Guid]::NewGuid().ToString('N'))
$evidence = Join-Path $repoRoot 'docs/evidence/blue-launcher-tester.txt'
$realLaunch = Join-Path $repoRoot 'docs/evidence/manual-launch.json'
$originalLaunchHash = (Get-FileHash -LiteralPath $realLaunch -Algorithm SHA256).Hash
$saved = @{}
foreach ($name in @('OMILIA_DISABLE_UPDATER', 'TEMP', 'TMP')) {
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
            UpdaterDisabled = [Environment]::GetEnvironmentVariable('OMILIA_DISABLE_UPDATER')
        })
        [pscustomobject]@{ Id = 424242 }
    }
    Record 'Scope: isolated copied launcher under app/.tools/tmp; tiny CLI-only compiled stub; mocked Start-Process/Get-Process; no real app, settings, clipboard, microphone or desktop.'
    Record ('LAUNCHER_SHA256=' + (Get-FileHash -LiteralPath $launcher -Algorithm SHA256).Hash)

    & $launcher | Out-Null
    Assert ($global:RoutingLaunches.Count -eq 1) 'Default must launch exactly once.'
    Assert ($global:RoutingLaunches[0].UpdaterDisabled -eq '1') 'Verification should disable updater.'
    Assert ($global:RoutingLaunches[0].WorkingDirectory -eq (Join-Path $fixture 'src-tauri')) 'Wrong launch working directory.'
    Assert ($global:RoutingLaunches[0].WindowStyle -eq 'Normal') 'Interactive app not explicitly visible.'
    $report = Get-Content -LiteralPath (Join-Path $fixture 'docs/evidence/manual-launch.json') -Raw | ConvertFrom-Json
    Assert ($report.recognition_mode -eq 'tinyasr') 'Default mode is not TinyASR.'
    Assert ($report.ui_launch_requested -and -not $report.release_gate_passed) 'Mock launch report flags invalid.'
    Record 'PASS tinyasr_default_launch: one mocked launch, updater disabled, normal window and contained working directory.'

    $before = $global:RoutingLaunches.Count
    & $launcher -CheckOnly | Out-Null
    Assert ($global:RoutingLaunches.Count -eq $before) 'CheckOnly launched an app.'
    $report = Get-Content -LiteralPath (Join-Path $fixture 'docs/evidence/manual-readiness.json') -Raw | ConvertFrom-Json
    Assert ($report.recognition_mode -eq 'tinyasr' -and -not $report.ui_launch_requested) 'Default CheckOnly report invalid.'
    Record 'PASS tinyasr_checkonly: zero mocked launches, ui_launch_requested false.'

    $global:RoutingExisting = $true
    $before = $global:RoutingLaunches.Count
    $rejected = $false
    try { & $launcher | Out-Null } catch { $rejected = $_.Exception.Message -like '*already running*' }
    Assert $rejected 'Running process was not rejected.'
    Assert ($global:RoutingLaunches.Count -eq $before) 'Running process path launched a duplicate.'
    Record 'PASS existing_instance_refusal: expected error, no duplicate mocked launch.'

    Assert ((Get-FileHash -LiteralPath $realLaunch -Algorithm SHA256).Hash -eq $originalLaunchHash) 'Real launch evidence changed during isolated tests.'
    Record 'REAL_MANUAL_LAUNCH_EVIDENCE_UNCHANGED=true'
    Record 'ISOLATED_ROUTING_CASES_PASS=3; integrity and UI start mocked only, not speech or paste proof.'
} finally {
    foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable($name, $saved[$name]) }
}
