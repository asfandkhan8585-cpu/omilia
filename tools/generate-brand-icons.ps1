# Regenerate native icons from the vector mark using existing build tools.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repoRoot = Split-Path -Parent $PSScriptRoot
$source = Join-Path $repoRoot 'src/assets/omilia-logo.svg'
$icons = Join-Path $repoRoot 'src-tauri/icons'
$resources = Join-Path $repoRoot 'src-tauri/resources'
Push-Location $repoRoot
try {
    & bun --no-env-file run tauri icon $source --output $icons
    if ($LASTEXITCODE -ne 0) { throw 'Native icon generation failed.' }
    Copy-Item -LiteralPath (Join-Path $icons 'icon.png') -Destination (Join-Path $icons 'logo.png')

    Add-Type -AssemblyName System.Drawing
    [xml]$svg = Get-Content -LiteralPath $source -Raw
    $ellipse = $svg.DocumentElement.SelectSingleNode("*[local-name()='ellipse']")
    if ($null -eq $ellipse) { throw 'Expected the Omilia O ellipse in the source SVG.' }
    $blue = [Drawing.ColorTranslator]::FromHtml($ellipse.GetAttribute('stroke'))

    function Save-TrayIcon {
        param([string]$Name, [Drawing.Color]$Ink, [string]$State)
        # Work in the source SVG coordinates, then reduce with antialiasing.
        $canvas = New-Object Drawing.Bitmap 512, 512
        $graphics = [Drawing.Graphics]::FromImage($canvas)
        $pen = New-Object Drawing.Pen $Ink, ([float]$ellipse.GetAttribute('stroke-width'))
        $brush = New-Object Drawing.SolidBrush $Ink
        $badgeBrush = New-Object Drawing.SolidBrush ([Drawing.ColorTranslator]::FromHtml('#d97706'))
        $badgeInk = New-Object Drawing.Pen ([Drawing.Color]::White), 3
        try {
            $graphics.Clear([Drawing.Color]::Transparent)
            $graphics.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
            $graphics.ScaleTransform(4, 4)
            $cx = [float]$ellipse.GetAttribute('cx')
            $cy = [float]$ellipse.GetAttribute('cy')
            $rx = [float]$ellipse.GetAttribute('rx')
            $ry = [float]$ellipse.GetAttribute('ry')
            $graphics.DrawEllipse($pen, $cx - $rx, $cy - $ry, 2 * $rx, 2 * $ry)
            if ($State -eq 'recording') {
                $graphics.FillEllipse($brush, 88, 14, 26, 26)
            } elseif ($State -eq 'transcribing') {
                foreach ($x in @(37, 58, 79)) { $graphics.FillEllipse($brush, $x, 108, 12, 12) }
            } elseif ($State -eq 'warning') {
                $graphics.FillEllipse($badgeBrush, 88, 14, 30, 30)
                $graphics.DrawLine($badgeInk, 103, 20, 103, 31)
                $graphics.DrawLine($badgeInk, 103, 35, 103, 38)
            }
            $output = New-Object Drawing.Bitmap 32, 32
            $scaled = [Drawing.Graphics]::FromImage($output)
            try {
                $scaled.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $scaled.DrawImage($canvas, 0, 0, 32, 32)
                $output.Save((Join-Path $resources $Name), [Drawing.Imaging.ImageFormat]::Png)
            } finally {
                $scaled.Dispose()
                $output.Dispose()
            }
        } finally {
            $badgeInk.Dispose()
            $badgeBrush.Dispose()
            $brush.Dispose()
            $pen.Dispose()
            $graphics.Dispose()
            $canvas.Dispose()
        }
    }

    foreach ($state in @('idle', 'recording', 'transcribing')) {
        Save-TrayIcon "tray_$state.png" ([Drawing.Color]::White) $state
        Save-TrayIcon "tray_${state}_dark.png" ([Drawing.Color]::FromArgb(15, 23, 42)) $state
    }
    Save-TrayIcon 'tray_idle_warning.png' ([Drawing.Color]::White) 'warning'
    Save-TrayIcon 'tray_idle_warning_dark.png' ([Drawing.Color]::FromArgb(15, 23, 42)) 'warning'
    # Product-owned tray assets follow the Omilia resource names.
    Save-TrayIcon 'omilia.png' $blue 'idle'
    Save-TrayIcon 'omilia_warning.png' $blue 'warning'
    Save-TrayIcon 'recording.png' $blue 'recording'
    Save-TrayIcon 'transcribing.png' $blue 'transcribing'
    Write-Output 'PASS: Omilia app icons and all 12 tray assets regenerated.'
} finally {
    Pop-Location
}
