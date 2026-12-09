# Dictation fixtures — SYNTHETIC

`synthetic-05s`, `synthetic-30s`, and `synthetic-60s` are offline Windows
System.Speech utterances, each paired with the exact text passed to the voice.
They are **SYNTHETIC**, not microphone recordings and not a measured ASR baseline.
The WAV files are uncompressed 16 kHz, mono, signed PCM16. `manifest.json` records
the voice, speech rate, exact sample count, duration, appended silence, and SHA256
of both WAV and reference transcript.

Reference transcripts use UTF-8 without a BOM and LF line endings. Git attributes
preserve those bytes on Windows and Unix so the recorded SHA256 stays valid.

Regenerate on Windows with:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/generate-fixtures.ps1
node tools/verify-fixtures.mjs
```

The generator tries speech rates until the complete utterance fits the duration,
then appends zero samples. It never cuts speech to meet the duration. A different
voice or Windows speech version may produce different files; preserve the
manifest alongside every saved benchmark. Appended silence is reported because
it can make end-of-input timing easier than natural dictation. Do not use these
fixtures alone to claim real-world latency, WER, microphone health or hotkey
correctness. Timing comparisons must disclose silence and use identical inputs.

For real voice fixtures, record approximately 5, 30 and 60 seconds of English
speech in a quiet room using the intended microphone. Export as WAV, PCM16,
16 kHz, mono without noise suppression or trimming that changes word boundaries.
Listen to the exported clip and write every spoken word to a matching `.txt` file;
do not use an ASR hypothesis as the reference. Keep sentences and repeated words.
Record the OS, microphone, room noise and recording settings. Add a clip with a
long initial silence and then complete speech to check early silence handling.

Evaluate each original clip through the same selected baseline batch model and
streaming model, recording model names, checksums, runtime versions, WER, partial
count, time to first partial, tail time and fallback flags. Feed streaming clips
in 2,560-sample (160 ms) chunks using one persistent stream. Preserve leftover
samples and finish once. Do not infer streaming from chunking a batch decoder.
Real-time pacing must be used for the streaming latency proof; faster-than-real-
time fixture decoding is a separate throughput measure.

## Existing batch CLI evaluation

The tool uses the existing `--transcribe-file`, `--model`, and `--json` options
verified in `src-tauri/src/cli.rs:31`. The result fields are emitted by
`src-tauri/src/lib.rs:628`; `transcribe_ms` is an array, not a scalar.
Supply a built native executable and an already installed model explicitly:

```powershell
node tools/evaluate-fixtures.mjs --binary src-tauri/target/debug/omilia.exe --model whisper-tiny --output docs/evidence/batch-baseline.json
node --test tools/evaluate-fixtures.test.mjs
```

The binary must have an existing valid `portable` marker beside it. The tool
preserves that marker, starts each WAV as a separate process, disables the updater
with `OMILIA_DISABLE_UPDATER=1`, and never downloads a model. Missing binary/model,
missing paired transcript, process failure, malformed JSON or invalid timing fields
fail the command. The child process receives a direct argument array without a
shell and has a ten minute timeout per fixture.

Each row reports normalized English WER, the CLI's batch decode time, model load
time and process wall time. Process wall time includes startup and model loading;
**none of these are key-release latency, streaming tail latency or a streaming
proof**. Normalization applies Unicode NFKC, lowercase, removes apostrophes and
splits punctuation/whitespace. It preserves repeated words and does not expand
numbers or apply spelling equivalences. Empty-reference WER is undefined when
the hypothesis contains words. Unit tests verify scoring and rejected result
formats; they do not perform inference or produce ASR benchmark measurements.
