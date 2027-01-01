# TinyASR subprocess integration proof

Unlike the [native adapter benchmark](../tinyasr-bench/README.md), this compact
tool exercises the real application **EngineSupervisor, framed protocol,
worker, allocator and TinyASR adapter** directly. The executable is respawned
with Omilia's real worker flag. Requests and raw PCM travel through the same
stdin/stdout framing as the desktop app. There is no second ASR implementation
or Tauri stub.

From the repository root, with Rust, Python 3.11+ and ffmpeg:

```sh
# Optional online preparation; inference itself is offline.
assets=/tmp/omilia-tinyasr-proof
python tools/tinyasr-bench/prepare.py "$assets" --urdu

# Pinned Rust dependencies; the vendored TinyASR runtime is the app's runtime.
cargo build --manifest-path tools/tinyasr-worker-proof/Cargo.toml --locked --release

proof=tools/tinyasr-worker-proof/target/release/omilia-tinyasr-worker-proof
"$proof" "$assets/en-ru-uk.tzf" "$assets/silero_vad.onnx" tests/fixtures/synthetic-05s.wav en
"$proof" "$assets/hi-mr-ur.tzf" "$assets/silero_vad.onnx" "$assets/fleurs-ur-pk-test-0-pcm16.wav" ur
```

PowerShell users can set the corresponding paths and use the Windows `.exe`
suffix. Only Linux x86-64 has been tested here. No model weights, external
audio samples, executable files or new runtime downloads are included in this
tool or the desktop installer.

The executable checks one CPU device, exact language selection, rejection of an
unknown/missing language and translation task, nonempty batch recognition,
identical native final text for the same fixture streamed in accelerated
one-second chunks, cancellation returning `EngineError::Cancelled` rather
than a final transcript, and exact recovery of the next batch. Each check
must succeed for an exit status of zero. JSON records the fixture SHA-256,
model and VAD SHA-256, actual language, transcript digest, load/batch durations
and observed partial updates.

[Measured proof](../../docs/evidence/tinyasr-worker-proof.json):

- English: the existing repository's `synthetic-05s.wav`, exactly five seconds
  and SHA-256 `cc4ad96d4d90abc169311b9f4aad5483ced41f315348127c2b96265d3f774f85`.
  The reference is in `tests/fixtures/synthetic-05s.txt`.
- Urdu: [Google FLEURS](https://huggingface.co/datasets/google/fleurs),
  CC-BY-4.0, `ur_pk/test` row 0, sample ID 1806, revision
  `70bb2e84b976b7e960aa89f1c648e09c59f894dd`. The preparation utility verifies
  the original WAV SHA-256
  `5e5bd3f594a86ab334f10c4878e748227c9ba344f058de8efce69eac7d7a0d20`,
  then converts it to 16 kHz mono PCM16. Measured converted WAV SHA-256:
  `4d4cda8f39570c563ab3901d7953e0981e9996a57741bc9534dae41d7f425bf4`.
  A different ffmpeg version may produce a different WAV header; compare the
  reported fixture hash before comparing measurements. The external audio is
  not tracked by Omilia.

These are accelerated, isolated CPU inference/transport checks, not a real
Windows microphone, OS paste, webview, installer or broad language accuracy
test. The adapter benchmark separately reports word-error and memory results.
The timings here include the real subprocess request and response only; they
must not be advertised as realtime dictation latency.

## Recording mode and recovery behavior

An explicit installed language, a single installed preferred language or
Auto without the optional detector uses native live recognition. The existing
five-minute raw fallback copy is retained for transport recovery. If a longer
live recording loses frames and a complete recovery copy is unavailable,
Omilia refuses to paste a truncated result.

With multiple detectable preferred languages and TinyLID present, Auto keeps
the complete unfiltered clip as the primary batch input and recognizes it on
release. This reuses the existing raw batch capture policy; there is no
five-minute fallback cap in this mode. Raw PCM requires about 3.84 MB per
minute (16 kHz mono f32), plus ordinary transient/history allocations.
TinyLID examines bounded windows within the first 30 seconds, letting its
native Silero VAD ignore a silent opening. It retries after silence or low
confidence, stops at the first sufficiently confident allowed class and
chooses exactly one configured variant. If that bounded scan cannot choose,
the first installed preferred language is recorded as a fallback. Manual
selection remains preferable when automatic language detection is uncertain.
