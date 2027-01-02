# TinyASR adapter verification

This small independent Rust harness imports Omilia's actual `tinyasr_engine.rs`
and the pinned vendored native runtime. It does not launch Tauri or touch saved
settings. No speech packs, audio downloads, compiled binaries or Python are
bundled into the installer.

From the repository root on Linux (shell syntax can be adapted to PowerShell):

```sh
# Python 3.11+, and ffmpeg for preparing the optional Urdu clips.
assets=/tmp/omilia-tinyasr-bench
python tools/tinyasr-bench/prepare.py "$assets" --urdu
cargo test --manifest-path tools/tinyasr-bench/Cargo.toml --locked --release
cargo build --manifest-path tools/tinyasr-bench/Cargo.toml --locked --release

bench=tools/tinyasr-bench/target/release/omilia-tinyasr-bench
"$bench" "$assets/en-ru-uk.tzf" "$assets/silero_vad.onnx" en \
  tests/fixtures/synthetic-05s.wav tests/fixtures/synthetic-30s.wav tests/fixtures/synthetic-60s.wav \
  > "$assets/en.txt"
python tools/tinyasr-bench/score.py "$assets/en.txt" docs/evidence/m1-batch-baseline.json

"$bench" "$assets/hi-mr-ur.tzf" "$assets/silero_vad.onnx" ur \
  "$assets/fleurs-ur-pk-test-0-pcm16.wav" "$assets/fleurs-ur-pk-test-1-pcm16.wav" "$assets/fleurs-ur-pk-test-2-pcm16.wav" \
  > "$assets/ur.txt"
python tools/tinyasr-bench/score.py "$assets/ur.txt" "$assets/fleurs-ur-references.json"
```

On Windows the compiled harness ends in `.exe`. Recognition itself needs no
network; `prepare.py` verifies each pinned compressed/downloaded file and its
decompressed SHA-256. Set `CARGO_TARGET_DIR` if an external build directory
is preferred. TinyLID is loaded if its unpacked file exists beside the ASR
pack. In the harness, candidates are limited to `en` and `ur`.

The committed [benchmark evidence](../../docs/evidence/tinyasr-native-bench.json)
records both batch and streaming word-error counts, load, inference and
finalization times, fixture hashes and peak RSS on a cloud Linux CPU (two
inference threads). Peak RSS was measured with Python's
`resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss` around each harness
process; Linux reports KiB. Stream audio was pushed in accelerated 160 ms
chunks, not realtime microphone input. The harness rejects invalid or
multiple languages, verifies empty silence, distinguishes committed text
from partial previews, verifies idempotent finish and checks VAD and LID.
These are **not** whole-desktop app, Windows, microphone-to-paste, or broad
accuracy benchmarks. Historical Whisper measurements are provided only as
a cautious same-fixture word-error comparison, not as a matched timing test.

Urdu examples are from [Google FLEURS](https://huggingface.co/datasets/google/fleurs)
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); [Conneau et al., FLEURS, 2022](https://arxiv.org/abs/2205.12446)),
`ur_pk/test` row IDs 1806, 1930 and 1869, pinned revision recorded in the
evidence. The utility refuses changed source hashes/revision instead of
reporting incomparable metrics. No FLEURS audio or transcripts are copied
into Omilia's repository. User audio is never used.
