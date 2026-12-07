# Third-party notices

## Upstream application and runtime components

Omilia derives from [Handy](https://github.com/cjpais/Handy), copyright (c) 2025
CJ Pais, under the MIT license retained verbatim in LICENSE. The product rename
does not remove that attribution or claim authorship of upstream work.

The application still uses the real external `handy-recorder` and `handy-keys`
Rust crates and the `@handy-computer/models` package. Canonical package names,
model repository IDs, download URLs and upstream source references are retained
so dependency resolution, model integrity and existing downloads keep working.
Those identifiers are not Omilia product branding. Transitive components retain
their own licenses in their source/distributions.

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
