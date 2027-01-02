# Third-party notices

## Upstream application and runtime components

Omilia is built on an MIT-licensed open-source dictation application by
[CJ Pais](https://github.com/cjpais), copyright (c) 2025 CJ Pais. That
copyright notice and the MIT permission notice are kept in LICENSE.

Omilia retains its published microphone capture and native keyboard libraries.
Their original package names and notices are preserved.

## TinyASR recognition runtime and models

The source-only TinyASR runtime is pinned to
[82df8aaa266baacd80f54f80459028dd24e55b31](https://github.com/dkaraush/tinyasr/tree/82df8aaa266baacd80f54f80459028dd24e55b31).
The runtime and quantized TinyASR weights are distributed under the Apache
License, Version 2.0; see `src-tauri/resources/licenses/TinyASR-LICENSE.txt`.
The model sources and attribution are documented in the pinned
[TelegramMessenger/TinyASR model card](https://huggingface.co/TelegramMessenger/TinyASR/blob/688bb321efd4609a4ff1378647faba0a6ce4e48e/README.md).
The card attributes training primarily to YODAS v3 (ESPnet, CC BY 3.0) and
Uzbek model collaboration to kotib.ai. Silero VAD is MIT-licensed, copyright
(c) 2020-present Silero Team. The original MIT terms are included in
`src-tauri/resources/licenses/Silero-MIT.txt`.

The installer includes the runtime and applicable notices, not model weights.
Language pack downloads are separate from the application bundle. Omilia's
own application source remains MIT-licensed.

## Cleanup attribution

`src-tauri/src/audio_toolkit/cleanup.rs` adapts the comparable-word groups and
reparandum/interregnum/repair deletion structure from
[Mend's mend/injector.py](https://github.com/daltonoscar0/mend/blob/main/mend/injector.py).
The month group includes May in Omilia, with a capitalization ambiguity guard.
The optional Torch/Transformers inference and training pipeline is not included.
Source was inspected through GitHub's web reader on 2026-11-14; its commit SHA
could not be resolved because direct GitHub access was unavailable.

MIT License

Copyright (c) 2026 Oscar Dalton

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
