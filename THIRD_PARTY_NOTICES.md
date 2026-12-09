# Third-party notices

## Upstream application and runtime components

Omilia is built on an MIT-licensed open-source dictation application by
[CJ Pais](https://github.com/cjpais), copyright (c) 2025 CJ Pais. That
copyright notice and the MIT permission notice are kept in LICENSE.

Omilia uses that project's published libraries and model catalog unchanged
(a microphone capture crate, a keyboard shortcut crate and an npm model
catalog package), and downloads speech models from its public model
repositories. Their package names and download addresses keep their original
spelling so installation, updates and model checksums keep working. Each
dependency keeps its own license in its source and distribution.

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
