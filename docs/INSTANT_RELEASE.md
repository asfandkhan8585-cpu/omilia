# Instant release for live batch models (2026-12-07)

Goal: key release to final text in well under a second, with no full-recording
re-transcription on the normal path. Applies to incremental (batch-window)
models such as Parakeet. Native streams and Qwen's release-only path are unchanged.

## What was wrong

- Pauses were only found by an absolute energy test (RMS <= 0.003). A real
  microphone's noise floor in a pause is often louder, so windows never sealed
  at pauses. They grew to 12-24 s and had to be stitched by overlap. One failed
  stitch forced release to re-decode the whole recording.
- Pauses that lay inside audio a preview had already decoded were skipped, so
  long stretches still went uncut depending on preview timing.
- A breath or click decoded to no words, and that flagged the whole
  dictation for full recovery.
- Recovery always re-decoded the entire recording.

## What changed

- `activity.rs`: the existing VAD now records closed pauses (>= 320 ms between
  confirmed speech runs) at their midpoint. No extra model work.
- `incremental.rs`: detected pauses are cut candidates alongside the energy
  test, including pauses inside already previewed audio. Each clean pause seal
  (and each quiet-gap commit) records a checkpoint: confirmed text plus the raw
  sample it covers. A short (<= 2 s) burst that decodes empty before a pause
  adds no words instead of forcing recovery. The overlay doesn't
  momentarily drop words when a seal covers less than was shown.
- `transcription.rs`: recovery decodes only `samples[checkpoint..]` and
  prepends the confirmed text. Without a checkpoint, or if any live samples were
  dropped, it re-decodes the whole recording as before.

## Evidence (Parakeet TDT 0.6B v3 Q8, CPU, paced real-time playback)

Release-to-final-text (`tail_ms`). Clips: user's own local recordings, and the
synthetic fixtures with a ~-45 dBFS noise floor and trailing silence removed.

| clip | before | after (two runs) |
|---|---|---|
| noisy 60 s, tight release | 8600 ms, full re-transcription | 497 / 481 ms |
| noisy 30 s, tight release | 794 ms | 490 / 493 ms |
| real 3.7 s (breath at start) | 520 ms, full re-transcription | 342 / 323 ms |
| other real clips (2.8-29 s) | 155-557 ms | 19-410 ms |
| standard fixtures 5/30/60 s | 17-25 ms | 18-22 ms |

Accuracy: standard and noisy fixtures keep identical WER (0, 0, 1/121). On the
29 s joined real clip, scored against its parts decoded alone, errors fell from 14
to 9 and deletions from 11 to 3: the old path dropped one recording's words.

Forced failure: two consecutive decoder crashes at ~25 s into the 60 s clip
(debug `OMILIA_WORKER_FAULT`). Recovery started at 17.82 s instead of 0, and
text kept 1/121 errors with no insertions or deletions (4.0 s vs 8.6 s for a full
re-decode). A single crash is already retried silently by the supervisor.

## Limits

- Physical microphone, Alt key and paste were not exercised; numbers are headless.
- Paste adds its configured 60 ms + 60 ms safety delays after the final text.
- Qwen3-ASR stays release-only (user's earlier choice), so it still waits for a
  full decode after release (~1x real time on this CPU).

## Fast continuous speech (2026-12-08)

A real 67 s take still waited 1.82 s: its last 16.3 s had no >= 320 ms pause, so
release decoded that whole stretch. `activity.rs` now also accepts a >= 96 ms
detector gap once 8 s of speech have passed since the last cut. Silero holds
speech briefly after it ends, so a 96 ms detector gap is a ~200 ms+ real gap,
between words. 160 ms was tried first: on the test clip it cut only once in 46 s.

Paced Parakeet, CPU (this run's machine was noisier than 2026-12-07's):

| clip | before | after |
|---|---|---|
| noisy 60 s, pauses squeezed to 250 ms (46 s) | 5204 / 1812 ms | 651 / 749 ms |
| real joined, pauses squeezed (27.8 s) | 505-825 ms | 260-319 ms |
| real joined 29 s, 3 runs | 604 / 1294 / 717 ms | 958 / 1185 / 696 ms |

The pause-free 46 s clip has identical, exact text. Standard clips have the same
words, except the mumbled trailing "Mm-hmm" in real-joined: it was dropped in 4 of 4
runs after the change, versus 1 of 3 before. A filler cut off alone by a pause
can decode to nothing. Clips and scripts: .tools/tmp/wispr (clips-fast, bench-fast.ps1).
