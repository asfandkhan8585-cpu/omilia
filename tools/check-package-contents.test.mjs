import assert from "node:assert/strict";
import test from "node:test";
import {
  auditPackagePaths,
  requiredNotices,
} from "./check-package-contents.mjs";

const valid = [
  ...requiredNotices.map((name) => `resources/licenses/${name}`),
  "omilia.exe",
  "resources/pop_start.wav",
  "resources/omilia.png",
  "vcruntime140.dll",
];
test("allows model-free app with required notices and runtime CRT", () => {
  assert.deepEqual(auditPackagePaths(valid), { forbidden: [], missing: [] });
});
test("rejects weights and old speech backends in either layout", () => {
  const old = [
    "resources\\models\\model.gguf",
    "foo/en.tzf.gz",
    "/usr/lib/Omilia/libggml.so.1",
    "bin/transcribe.dll",
    "sherpa-onnx-c-api.dll",
    "silero-vad.onnx",
  ];
  assert.deepEqual(auditPackagePaths([...valid, ...old]).forbidden, [
    "model.gguf",
    "en.tzf.gz",
    "libggml.so.1",
    "transcribe.dll",
    "sherpa-onnx-c-api.dll",
    "silero-vad.onnx",
  ]);
});
test("rejects new auxiliary weights, retired executable/runtime and legacy model directory regardless of extension", () => {
  const bad = [
    "tinylid.bin.gz",
    "tinypar.tpar.gz",
    "omilia-streaming-fixture.exe",
    "vcomp140.dll",
    "resources/models/unknown.dat",
  ];
  assert.deepEqual(auditPackagePaths([...valid, ...bad]).forbidden, [
    "tinylid.bin.gz",
    "tinypar.tpar.gz",
    "omilia-streaming-fixture.exe",
    "vcomp140.dll",
    "unknown.dat",
  ]);
});
test("rejects missing legal copies", () => {
  assert.deepEqual(auditPackagePaths(valid.slice(1)).missing, [
    requiredNotices[0],
  ]);
});
