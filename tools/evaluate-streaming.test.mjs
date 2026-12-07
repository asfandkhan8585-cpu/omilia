import test from "node:test";
import assert from "node:assert/strict";
import { validateStreamingReport } from "./evaluate-streaming.mjs";

const report = () => ({
  text: "hello",
  runtime_version: "2.0.1",
  stream_mode: true,
  fallback_used: false,
  feed_mode: "accelerated_160ms_chunks",
  partial_before_end: true,
  partial_count: 2,
  audio_ms: 5000,
  first_partial_ms: 120,
  first_partial_audio_ms: 640,
  tail_ms: 80,
  load_ms: 200,
  runtime_sha256: "a".repeat(64),
  model_manifest_sha256: "b".repeat(64),
});

test("accepts complete accelerated fixture evidence", () => {
  assert.equal(validateStreamingReport(report()).text, "hello");
});

test("rejects batch, fallback, late partial and unpinned runtime evidence", () => {
  for (const change of [
    { stream_mode: false },
    { fallback_used: true },
    { partial_before_end: false },
    { first_partial_audio_ms: 5000 },
    { runtime_version: "1.12.0" },
    { runtime_sha256: "unknown" },
    { model_manifest_sha256: null },
    { tail_ms: -1 },
    { partial_count: 0 },
  ]) {
    assert.throws(() => validateStreamingReport({ ...report(), ...change }));
  }
});
