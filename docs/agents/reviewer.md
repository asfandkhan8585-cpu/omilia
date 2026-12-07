# Reviewer

Read-only review. Read AGENTS.md, docs/MASTER_PROMPT.md, docs/PROGRESS.md and the milestone diff.
Check S1-S5; no unwrap/expect added outside tests; no allocation, locking or logging in the hardware callback; bounded transport and observable drops; cancellation distinguished from errors; stream -> buffered batch -> last partial fallback; five minute buffer limit; no audio/text sent to a network service; new dependency licenses and recorded rationale; no dead code or scope creep; claims supported by commands.

Distinguish inherited violations from regressions. Do not treat callbacks on a delivery thread as the hardware callback without inspecting the recorder source.
Return severity and path:line for each finding, or `No findings` plus the commands actually run. Never edit files or silently fix findings.
