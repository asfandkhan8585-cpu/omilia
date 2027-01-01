# Same-fixture native batch comparison

Measured 2 January 2027 PKT on the same shared Linux x86-64 Intel Xeon cloud CPU
using two inference threads, sequentially. The official prior transcribe.cpp
0.4.0 native release and the original pinned multilingual Whisper Tiny Q8_0
model were compared with the current TinyASR v10 adapter, its English and Urdu
packs, and integrated Silero VAD. Each clip was run three times; all three
transcripts were stable within each model/fixture.

| Fixture | Words | Previous word errors | TinyASR word errors | Previous median batch (ms) | TinyASR median batch (ms) |
|---|---:|---:|---:|---:|---:|
| English synthetic 5 s | 8 | 0 | 0 | 681 | 234 |
| English synthetic 30 s | 61 | 1 | 0 | 1491 | 720 |
| English synthetic 60 s | 121 | 0 | 1 | 2602 | 1684 |
| Urdu FLEURS 1806 | 44 | 30 | 6 | 1284 | 538 |
| Urdu FLEURS 1930 | 20 | 13 | 2 | 751 | 249 |
| Urdu FLEURS 1869 | 49 | 24 | 9 | 1211 | 452 |

- English: both engines made 1 error over 190 reference words (0.53% on this
  small synthetic set). Sum of per-clip medians: 4774 to 2638 ms.
- Urdu: 67/113 to 17/113 word errors (59.29% to 15.04% on these three clips).
  Sum of per-clip medians: 3246 to 1239 ms.
- Peak **process** RSS on the English suite: 145684 to 83100 KiB
  (142.27 to 81.15 MiB). Urdu suite: 131668 to 98696 KiB
  (128.58 to 96.38 MiB).

See the [aggregate evidence](evidence/tinyasr-paired-native-batch.json) for all
18 old and 18 new batch timings, per-fixture SHA-256, word errors and transcript
digests, full source/model provenance and exact process load/peak measurements.

The timing boundary is the batch call, after model load and WAV decoding. The
old engine uses its official Python C binding, with CPU-only native modules
staged and strict CPU inference; the new harness imports the actual Rust
adapter, with native Silero enabled. Wrapper copy/materialization and host
memory overhead differ. Both are real engines on the same hardware and PCM,
but these are **not** controlled engine-allocation RAM, matched cold-start,
Windows desktop or microphone-to-paste measurements. The old native engine
benchmark omits the historical app's separate VAD preflight; the new engine
uses its required integrated Silero. Neither path uses cleanup, language
detection, Tauri or worker IPC. Do not extrapolate these numbers beyond this
single old model, its replacement packs and six fixtures. The independent
[worker proof](evidence/tinyasr-worker-proof.json) verifies transport,
stream/final equivalence and cancellation.

## Reproduction

On a Linux x86-64 system with Rust, Cargo, Python 3.11+, ffmpeg, curl,
GNU coreutils and a network connection for test asset preparation:

```sh
assets=$(mktemp -d)
python3 tools/tinyasr-bench/prepare.py "$assets" --urdu
bash docs/evidence/bench-native-pair.sh "$assets"
```

The script verifies old official release archive/wheel and pinned Whisper
GGUF SHA-256, new downloaded-model hashes, and exact measured fixture hashes.
It stages CPU-only binaries in a unique scratch directory; no app installation,
model changes or writes to the repository are made. A changed fixture hash
(including a different ffmpeg-generated WAV header) requires an explicit new
benchmark identity rather than an unlabelled comparison. Recognition runs
offline after preparation. The scratch output prints word errors and all
fixture medians; raw JSON stays local. The recorded proof is limited to this
platform/fixture set; shared cloud load can change timing.

## Sources and licenses

- [transcribe.cpp 0.4.0 official release](https://github.com/handy-computer/transcribe.cpp/releases/tag/v0.4.0),
  MIT. The downloaded native archive includes its original license plus
  notices for ggml, miniz and Silero VAD. Official GitHub artifact digests
  and measured hashes are listed in the evidence. Neither runtime nor wheel
  is redistributed here.
- [Whisper Tiny GGUF](https://huggingface.co/handy-computer/whisper-tiny-gguf),
  Apache-2.0 as identified in the original pinned catalog; exact revision
  `6687f30c99641ee265df421e582354adbc8848fc`.
- [Telegram TinyASR](https://huggingface.co/TelegramMessenger/TinyASR),
  Apache-2.0; [Silero VAD](https://github.com/snakers4/silero-vad), MIT.
  Exact unpacked and compressed hashes/revisions follow the existing native
  benchmark manifest, not mutable model URLs.
- [Google FLEURS](https://huggingface.co/datasets/google/fleurs), CC BY 4.0,
  `ur_pk/test` IDs 1806, 1930 and 1869. Citation: Conneau et al.,
  [FLEURS, 2022](https://arxiv.org/abs/2205.12446). The original and converted
  file hashes and pinned dataset revision are listed in the evidence. No
  FLEURS audio or transcripts are copied into the repository. The English
  clips are the repository's existing synthetic fixtures.
