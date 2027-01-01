# Raw / Clean and local model evaluation

Raw is the unmodified ASR final text, before the optional transcript editor.
Clean runs the bounded local rule worker once, after final recognition and
before history/paste. The old network-provider and arbitrary rewrite hook do
not run for either mode. Existing independent paste preferences still apply.
The original ASR transcript is retained in history; a separate history field
stores edited text only when it changed. No model weights are bundled or
downloaded for cleanup by this candidate.

The 50 ms rule deadline (not the historical 5 ms value), bounded 32 KiB input,
single reusable worker and one queued job remain. Busy/expired/oversized
requests return byte-identical input. Existing language-gated fillers and
comparability guards are retained. The new rules handle the requested explicit
restarts, scoped value corrections, doubled pronoun stutters, unambiguous
contextual discourse asides, basic existing-punctuation/casing fixes and
explicit ordered lists. They abstain on ambiguous approximations, protected
text, code/URLs/quotes and uncertain language. This does not promise arbitrary
grammar correction or multilingual self-correction. A new recording invalidates
the prior recording's pending paste; physical Windows injection remains to be
tested.

## Text-only comparison

Measured on the same attached Linux cloud CPU, Rust 1.99.1 release build, actual
base commit `7596cf8607feb8282fec925bcf3a8648450472f0` and candidate source, with the
same unchanged text helper. This is not ASR accuracy, Windows microphone/paste
latency or full-application RAM. The old 60-case corpus is SHA-256
`0342545c7d31e7e0abc5fc20c2293ab5ca35a69835fcfc8e99f76e2d9a83362b`.
The shared expanded 74-case input file used by both versions is SHA-256
`c9e131f7bf5f83b185c16288bb7355ba5d9933a46ed7a4f75238c406eb472dc1`.
The isolated actual source test harness passed 59 candidate text/cleanup tests,
including the original 60-case corpus loop and new expected/negative cases.

| Metric | Base | Candidate |
| --- | ---: | ---: |
| Expected exact output | 64/74 | 74/74 |
| Timed errors across 7,400 calls | 1,000 | 0 |
| Median cleanup (ms) | 0.032 | 0.032 |
| p95 cleanup (ms) | 0.158 | 0.168 |

These are synthetic text fixtures. Other workload on the cloud machine was not
controlled; differences in sub-millisecond latency are not meaningful claims
of improvement or regression. The [raw evidence](evidence/tinyasr-cleanup/rule-comparison.json)
includes source hashes. Reproduce with an unmodified base checkout:

```bash
python tools/compare-cleanup-rules.py --baseline /path/to/base-checkout
```

## Optional model gate

We evaluated three *actual* verified publisher GGUF model downloads, using
[llama.cpp b13888](https://github.com/ggml-org/llama.cpp/releases/tag/b13888),
Linux x64 CPU, 3 threads, 1024 tokens context, one slot, offline, no GPU. Models
are Apache-2.0; llama.cpp is MIT. The b13888 Linux archive was SHA-256
`68b1db9ed9f8fa558b6302fc72a74a64a3ab3ea9d947ffc84a89f372db6bbdeb`.

The 24 hand-labeled synthetic cases include 11 valid proposed edits and 13
meaning-changing or ambiguous proposals. Both the raw and proposed string are
provided to the model; generation is constrained to the actual choice
`0` (reject) or `1` (approve), with temperature 0. This does **not** test
unconstrained rewrite accuracy or all languages. It tests whether even the
simpler, safer optional verifier could distinguish proposed edits, including
false approvals of changes to negation, quantities and protected speech.
The shared corpus hash is
`9f89b69cac7f30928d840586647433c8a1fe746a1fa8d4eb5821fbb707125345`.

| Model (publisher files) | Verified bytes | Correct / 24 | Valid approved / 11 | Unsafe approved / 13 | Warm p50 / p95 (s) | Startup (s) | Runner peak RSS (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Qwen2.5-0.5B Instruct Q4_K_M](https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF) | 491,400,032 | 13 | 0 | 0 | 0.313 / 0.593 | 1.158 | 626.85 |
| [Qwen2.5-1.5B Instruct Q4_K_M](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF) | 1,117,320,736 | 15 | 11 | 9 | 0.718 / 1.202 | 2.169 | 1820.91 |
| [Qwen3-0.6B Q8_0](https://huggingface.co/Qwen/Qwen3-0.6B-GGUF), thinking off | 639,446,688 | 13 | 0 | 0 | 0.666 / 1.069 | 3.530 | 843.80 |

Model SHA-256, in table order:

- `74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db`
- `6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e`
- `9465e63a22add5354d9bb4b99e90117043c7124007664907259bd16d043bb031`

Startup is server readiness; request latency includes localhost transport
and the first request; RSS is runner Linux process high-water RSS, not
Omilia or Windows process-tree RAM. The larger model approved unsafe
negation/quantity/meaning changes; the two smaller ones approved none of
the valid edits. Therefore **no candidate meets both usefulness and safety**.
The optional LLM feature is deliberately deferred, not a hidden/unimplemented
toggle, and the shipped local rules remain deterministic. Qwen2.5's publisher
claims over 29 languages; Qwen3's [language table](https://qwenlm.github.io/blog/qwen3/)
includes Urdu and Hindi, but neither constitutes an app cleanup-quality claim.

Detailed JSON outputs are in `docs/evidence/tinyasr-cleanup/`. Reproduce the
local synthetic verifier benchmark using the verified models and runner:

```bash
python tools/evaluate-local-cleanup.py --server /path/to/llama-server \
  --output-dir /tmp/cleanup-evaluation /path/to/model1.gguf /path/to/model2.gguf
```

Any future optional model must have zero unsafe approvals and materially
improve the conservative rules on held-out tests, use a bounded local
runtime, preserve raw byte-identically on failure/timeout and pass actual
Windows latency, memory and paste checks. Model licensing and pack
verification must precede distribution.
