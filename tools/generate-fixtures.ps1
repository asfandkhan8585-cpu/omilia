param(
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '../tests/fixtures'),
    [string]$Voice = 'Microsoft David Desktop'
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.Speech
$sampleRate = 16000
$bytesPerSample = 2
$utf8 = New-Object System.Text.UTF8Encoding($false)

function Write-PcmWave {
    param([string]$Path, [byte[]]$Pcm)
    $stream = [System.IO.File]::Create($Path)
    $writer = New-Object System.IO.BinaryWriter($stream)
    try {
        $writer.Write([System.Text.Encoding]::ASCII.GetBytes('RIFF'))
        $writer.Write([uint32](36 + $Pcm.Length))
        $writer.Write([System.Text.Encoding]::ASCII.GetBytes('WAVEfmt '))
        $writer.Write([uint32]16)
        $writer.Write([uint16]1)
        $writer.Write([uint16]1)
        $writer.Write([uint32]16000)
        $writer.Write([uint32]32000)
        $writer.Write([uint16]2)
        $writer.Write([uint16]16)
        $writer.Write([System.Text.Encoding]::ASCII.GetBytes('data'))
        $writer.Write([uint32]$Pcm.Length)
        $writer.Write($Pcm)
    } finally {
        $writer.Dispose()
        $stream.Dispose()
    }
}

$fixtures = @(
    @{ Seconds = 5; Text = 'Please save the document before closing the window.' },
    @{ Seconds = 30; Text = 'Today we tested the local dictation application on a quiet desktop computer. The microphone sent small pieces of audio to the recognizer while the speaker continued talking. The overlay displayed the latest words without changing the focused document. After the key was released, the final sentence was pasted once. We recorded the delay and checked that every spoken word was preserved.' },
    @{ Seconds = 60; Text = 'This is a longer test of the local streaming dictation application. We want to understand how the recognizer behaves when a paragraph contains several sentences. The audio should reach one persistent recognition stream in small chunks from the beginning of the recording. Partial text should appear in the overlay while the speaker is still talking. Releasing the key should finish the remaining audio and commit the text already produced. If recognition fails, the application should use its saved audio for a local fallback. These synthetic recordings provide repeatable inputs for development. They do not replace tests with a real microphone, different accents, background noise, or the applications where people actually write. We will compare accuracy and timing using the same fixtures.' }
)

New-Item -ItemType Directory -Force $OutputDirectory | Out-Null
$OutputDirectory = (Resolve-Path -LiteralPath $OutputDirectory).Path
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$manifest = @()
try {
    $synth.SelectVoice($Voice)
    $format = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(
        $sampleRate,
        [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,
        [System.Speech.AudioFormat.AudioChannel]::Mono
    )
    foreach ($fixture in $fixtures) {
        $targetBytes = [int]($fixture.Seconds * $sampleRate * $bytesPerSample)
        $pcm = $null
        $chosenRate = $null
        foreach ($rate in -3..10) {
            $memory = New-Object System.IO.MemoryStream
            try {
                $synth.Rate = $rate
                $synth.SetOutputToAudioStream($memory, $format)
                $synth.Speak($fixture.Text)
                $synth.SetOutputToNull()
                $candidate = $memory.ToArray()
                if ($candidate.Length -eq 0 -or $candidate.Length % 2 -ne 0) {
                    throw 'Expected nonempty 16 kHz mono PCM16 speech.'
                }
                if ($candidate.Length -le $targetBytes) {
                    $pcm = $candidate
                    $chosenRate = $rate
                    break
                }
            } finally {
                $memory.Dispose()
            }
        }
        if ($null -eq $pcm) { throw "Speech cannot fit in $($fixture.Seconds) seconds without truncation." }
        $padded = New-Object byte[] $targetBytes
        [System.Array]::Copy($pcm, $padded, $pcm.Length)
        $stem = 'synthetic-{0:D2}s' -f [int]$fixture.Seconds
        $wavPath = Join-Path $OutputDirectory "$stem.wav"
        $textPath = Join-Path $OutputDirectory "$stem.txt"
        Write-PcmWave $wavPath $padded
        [System.IO.File]::WriteAllText($textPath, $fixture.Text + "`n", $utf8)
        $entry = [ordered]@{
            id = $stem
            provenance = 'SYNTHETIC: offline Windows System.Speech'
            voice = $synth.Voice.Name
            speech_rate = $chosenRate
            sample_rate = $sampleRate
            channels = 1
            bits_per_sample = 16
            sample_count = $fixture.Seconds * $sampleRate
            duration_ms = $fixture.Seconds * 1000
            synthesized_audio_ms = $pcm.Length * 1000 / ($sampleRate * $bytesPerSample)
            appended_silence_ms = ($targetBytes - $pcm.Length) * 1000 / ($sampleRate * $bytesPerSample)
            wav_sha256 = (Get-FileHash -LiteralPath $wavPath -Algorithm SHA256).Hash.ToLowerInvariant()
            transcript_sha256 = (Get-FileHash -LiteralPath $textPath -Algorithm SHA256).Hash.ToLowerInvariant()
        }
        $manifest += $entry
        Write-Output ("{0}: {1} samples, {2} ms, voice={3}, rate={4}, padding={5:N2} ms" -f
            $stem, $entry.sample_count, $entry.duration_ms, $entry.voice, $chosenRate, $entry.appended_silence_ms)
    }
    [System.IO.File]::WriteAllText(
        (Join-Path $OutputDirectory 'manifest.json'),
        (ConvertTo-Json -InputObject $manifest -Depth 4) + [Environment]::NewLine,
        $utf8
    )
} finally {
    $synth.Dispose()
}
