# Immediate Alt capture configuration - 2026-11-15

Applied the existing **Always-On Microphone** option to this portable
installation, while Omilia was closed. The microphone device opens at app
startup and stays warm between takes. Alt still controls dictation; Qwen3-ASR
still records while held and starts ASR after release. Other models keep live
decoding. This is a local configuration fix, with no application code or
executable rebuild and no change to any other stored setting.

The technical logs show repeated on-demand opens taking0.870-1.168s, while
settings/stream planning takes2.5-4.2ms. Existing code already supplies the
appropriate fast path:

- `src-tauri/src/managers/audio.rs:526`: choose mode from the persisted flag.
- `src-tauri/src/managers/audio.rs:561`: open at construction in AlwaysOn mode.
- `src-tauri/src/managers/audio.rs:814`: reuse an open, healthy recorder.
- `src-tauri/src/managers/audio.rs:1063`: begin recording on the warm stream.
- `src/overlay/RecordingOverlay.tsx:152`: blue readiness follows actual delivery.

The edit replaced exactly one `false` token with `true` for
`settings.always_on_microphone`. The script validated full parsed-document
equality against the expected one-field change, preserved all other bytes,
then reread and checked the persisted result. No settings contents or secrets
were printed, copied to documentation, or committed. Evidence:
`docs/evidence/instant-alt-setting.json`.

Independent reviewer: No findings. Independent tester: no must-fix probe issues.
Confirmed source/executable unchanged, warm-path reuse, retained true readiness,
and no ongoing ASR outside dictation. The microphone stays active between takes;
the operating system can show microphone use while Omilia is idle. The existing
toggle remains available if the user later prefers on-demand opening.

Recorder-only verification used the already-present handy-recorder0.1.0
(checksum4a734d6d16eb8eb485548d75f383fa0c09d65b037a20e648c19730860f7a8a3f).
An ignored standalone helper under `.tools/instant-capture-probe` counts first
delivery time and samples without retaining, transcribing or writing audio.
It uses the system-default microphone and mixed input matching the current
selection, with512sample/32ms delivery chunks. Cargo check passed1m37s and build
passed48.12s. The intended one-cold/five-warm run was denied microphone access
in this execution session before capture(OS error -2147024891, exit1). No timing
numbers or successful hardware test are claimed. OS privacy settings were not
changed or bypassed. A separate record is in instant-alt-verification.json;
raw logs: instant-alt-probe-check.txt and instant-alt-microphone-probe.txt.

No full application suite rerun is warranted for the single-boolean local fix;
the previous Qwen test/build results are historical. Installed executable remains
SHA25649d7a991b3ec83f1aaa23bc47f33cc236c17799a396754d7147fe6185cff2e45.
CLI review was attempted but `codex` is unavailable(exit1). No CLI pass claimed.

Reopen normal **Start Omilia.cmd** to use the warm device. Physical Alt-to-blue,
Alt-to-first-delivered-audio and focused-app paste remain pending. Hardware
startup at app launch or after reconnect can still take time; no zero-latency
or error-free guarantee is established by this configuration change.
