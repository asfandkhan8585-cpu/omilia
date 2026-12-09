# Omilia v0.1 contract

Opening-audio update (2026-11-15): ordinary warm Windows/Linux capture includes
a bounded lead-in received around key-down (150ms onset margin). `first_audio`
marks when that session accepts audio, including replay; `audio_ms` counts all
accepted real samples, including the lead-in. Neither measures physical device
latency or proves a zero-delay hotkey. No idle audio reaches ASR or the latency
store. macOS/headset-taking paths keep their native per-recording lifecycle.

The M1 latency command/event below is implemented; the other rows remain planned. Change deliberately and keep Rust and generated TypeScript aligned.

| UI command                                              | Purpose                                         |
| ------------------------------------------------------- | ----------------------------------------------- |
| `start_dictation`, `stop_dictation`, `cancel_dictation` | Manual control; hotkey uses the same controller |
| `get_settings`, `set_setting(key, value)`               | Hotkey, model, language, overlay                |
| `list_models`, `download_model(id)`, `select_model(id)` | Model management                                |
| `get_latency_history(n)`                                | Most recent reports, up to 50                   |

| Rust event        | Payload                                                                                                                                         |
| ----------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `dictation_state` | `session_id`, `state`: idle/listening/finishing/injecting/error                                                                                 |
| `partial_text`    | `session_id`, `seq`, `text` (overlay only)                                                                                                      |
| `final_text`      | `session_id`, `text`, `mode`: stream/fallback                                                                                                   |
| `latency_report`  | `session_id`, `audio_ms`, `first_partial_ms`, `tail_ms`, `inject_ms`, `total_after_release_ms`, `partial_count`, `stream_mode`, `fallback_used` |
| `model_status`    | `id`, `state`, `progress`                                                                                                                       |
| `app_error`       | `code`, `message`, `recoverable`                                                                                                                |

Durations use a monotonic clock and milliseconds. `first_partial_ms` is null when no partial appears. `stream_mode` describes the actual engine path, never an overlay label or batch chunking. `fallback_used` becomes true on any fallback and stays true for that session. Baseline batch sessions report `stream_mode=false`; use `fallback_used=true` for the contract's batch fallback path. Never manufacture partial timestamps or timing results.

Existing the upstream app commands/events are preserved until migration is implemented. Existing notices remain the user-facing error mechanism (see AGENTS.md).

M1 measurement boundaries: `key_down=0` is coordinator input ingress for the accepted start trigger. `key_up` is the ingress time of the stop trigger (a release for push-to-talk, a second press for toggle), so queue time and release grace are included without changing the state machine's clock. The report also carries nullable `first_audio`, `first_partial`, `key_up`, `final_text`, and `text_injected` timestamps relative to key-down. Audio duration counts valid 16 kHz samples before VAD, excluding recorder padding. Native streaming progress alone counts as partials; batch chunking never sets `stream_mode=true`.

`tail_ms` ends when the ASR call returns, before WAV verification, output processing, hooks and paste. `inject_ms` runs from ASR return to successful OS input-call completion; `total_after_release_ms` runs from stop-trigger ingress to that completion. This is not proof that the target app displayed the text. Disabled paste, external scripts and failed reliable-paste chords have no verified injection timestamp; those metrics stay null. Empty/error/cancelled sessions also retain null for unreached stages. Reports contain no transcript or audio, are retained only in memory (last 50 completions, newest first), and are emitted once on terminal paths. Hardware/OS event delivery before coordinator ingress is outside the measurement.
