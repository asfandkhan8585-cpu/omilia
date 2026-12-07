# Offline cleanup and Backtrack

Verified local build/installation:2026-11-15. Synthetic text exact outputs improve
28/60→60/60 warmed; median40.564→0.0392ms, p9543.4493→0.0648ms. All6000 timed
after calls match; first-call outputs59/60 because the first cold request returns
raw in6.257ms including startup/scheduling. Receive-wait budget is5ms. These
figures describe this text corpus/CPU, not universal language or ASR accuracy.
Paired Qwen/Whisper5s batch/live fixtures all retain0/8 word errors and early
partials without fallback; ASR tail measurements do not establish a speedup.
Full gate:425 Rust/17 Node tests and3 fixture integrity checks pass. Complete
evidence: [cleanup-verification.json](evidence/cleanup-verification.json),
[cleanup-summary.json](evidence/cleanup-summary.json).

The existing Advanced cleanup switch controls final-text filler removal,
mechanical punctuation/casing and Backtrack. Partials, audio transport, engine
selection and recovery are unchanged. No network request, new model, Python
sidecar, Cargo dependency or inference is added.

Backtrack deletes an abandoned value and an explicit editing phrase when the
adjacent replacement belongs to the same small word group. Examples:
`Monday, no actually Tuesday` -> `Tuesday`;
`Send it to John no wait Sarah.` -> `Send it to Sarah.`
It retains sentence boundaries, ambiguous discourse, incomplete corrections,
quotations, code, URLs and email addresses. It never guesses arbitrary name or
phrase boundaries. Unknown and non-English output retains the existing
language-aware fillers/normalization; English repair/casing rules require
English output evidence and ASCII alphabetic text. This is safe operation across
languages, not a claim of multilingual grammar/repair coverage.

Grammar cleanup is deliberately mechanical: initial/lone-I capitalization and
spacing around existing punctuation. General agreement changes, paraphrasing,
added words and inferred terminal punctuation conflict with the strict lexical
preservation requirement and are not performed. Existing user-configured custom
words remain an explicit independent override.

New processing has a 5ms caller deadline and 32KiB input limit; on deadline,
panic, busy/disconnected queue or oversized input it returns the untouched input.
One reusable worker has at most one queued job; no per-call threads accumulate.
Internal checks between stages/per repair token also stop obsolete work. The
operating system can preempt a thread, so this is not a hard real-time wall-clock
guarantee. Cold regex compilation may return raw text on the first request.
Custom lists over 32 entries or an entry over 128 bytes bypass cleanup; smaller
custom lists keep their legacy override semantics. Enhanced cleanup preserves
repeated emphasis rather than guessing whether repetition is a stutter.

## Upstream audit (2026-11-14)

| Repository | License/dependencies inspected | Integration |
| --- | --- | --- |
| [Mend](https://github.com/daltonoscar0/mend) | LICENSE: MIT, Oscar Dalton 2026. `pyproject.toml`: torch 2.9, transformers 4.57, datasets 4.4, peft 0.18, accelerate 1.12, numpy 2.3 and evaluation tools. `clean.py` loads a trained model. | Adapt small `injector.py` word groups and deletion structure; retain MIT notice in THIRD_PARTY_NOTICES.md. No runtime dependencies imported. |
| [FreeFlow](https://github.com/Dvorinka/freeflow) | README advertises MIT and rules in `src-tauri/src/cleanup.rs`, optional Ollama. LICENSE text, implementation and dependency manifest could not be fetched. | Not copied: compatibility cannot be verified. |
| [Voicisst](https://github.com/lucyfromnaarm/voicisst) | LICENSE read: MIT, Lucy and Voicisst contributors 2026. README describes Whisper and Ollama/OpenAI-compatible model polish. Implementation and dependency manifest could not be fetched. | Not copied: no verified lightweight implementation available. |

Direct shallow clone, codeload download and Node fetch failed to connect.
Web reader exposes Mend source and Voicisst license, but returns Cache miss for
FreeFlow/Voicisst source. Browser access host is unavailable. No source revision
is claimed for these unversioned web snapshots. Completing source inspection of
the other two repositories remains an external access limitation; do not label
README claims as source reuse or a completed dependency audit.

## Reproduce measurements

From an appropriately configured project terminal:

```powershell
cargo run --offline --manifest-path src-tauri/Cargo.toml --example cleanup-benchmark
```

The benchmark uses the independent tester's synthetic 60-case text corpus,
checks exact outputs, and measures 100 calls per case plus each first call.
The new facade warms outside timing until the expected output is available
(bounded at2s), then counts mismatches in every timed call. Initial/cold outputs
are retained separately; early fallback is not mislabeled as successful cleanup.
Compare `docs/evidence/cleanup-before.json` (unchanged pipeline at base
`b9d0612e`) and `cleanup-after.json`. This measures cleanup only, not ASR word
error rate, microphone timing or injection. Physical voice/hotkey/paste and
cross-hardware validation remain pending. Existing ASR fixture checks still run
in scripts/check.ps1 -SherpaStreaming.

For the historical baseline, use the same corpus and benchmark in an isolated
checkout at `b9d0612e`, replacing its `process` closure with the original exported
helpers (and importing them):

```rust
normalize_transcription_output(&remove_filler_words(&case.input, &language, &None, true))
```

The original benchmark binary was retained locally before source integration;
its hash is recorded in cleanup-summary.json. Final paired timing runs execute
the original/new binaries serially without a compiler running. Run
`node tools/summarize-cleanup.mjs` to validate identical inputs, reference outputs,
word-preservation invariants and timing/accuracy summaries.
