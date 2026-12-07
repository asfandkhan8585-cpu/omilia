import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import {
  validateIncrementalResult,
  requirePortableBinary,
  buildFixtureArgs,
  validatePartialTrace,
} from "./evaluate-incremental.mjs";

const model = "local-model";
const report = () => ({
  model,
  text: "Please save the document.",
  audio_secs: 5,
  load_ms: 100,
  transcribe_ms: [5200],
  incremental: true,
  live_reports: [
    {
      session_id: 0,
      key_down: 0,
      first_audio: 160,
      first_partial: 1300,
      first_partial_ms: 1300,
      key_up: 5000,
      final_text: 5200,
      tail_ms: 200,
      audio_ms: 5000,
      partial_count: 3,
      stream_mode: false,
      fallback_used: false,
      text_injected: null,
      inject_ms: null,
      total_after_release_ms: null,
    },
  ],
});

test("accepts incremental batch and native reports without requiring a performance claim", () => {
  assert.equal(
    validateIncrementalResult(report(), model).live_reports[0].tail_ms,
    200,
  );
  const native = report();
  native.live_reports[0].stream_mode = true;
  assert.equal(
    validateIncrementalResult(native, model).live_reports[0].stream_mode,
    true,
  );
  const slow = report();
  Object.assign(slow.live_reports[0], {
    first_partial: 5100,
    first_partial_ms: 5100,
    fallback_used: true,
  });
  assert.equal(
    validateIncrementalResult(slow, model).live_reports[0].fallback_used,
    true,
  );
});

test("accepts honest no-partial evidence with null timing", () => {
  const input = report();
  Object.assign(input.live_reports[0], {
    first_partial: null,
    first_partial_ms: null,
    partial_count: 0,
    fallback_used: true,
  });
  assert.equal(
    validateIncrementalResult(input, model).live_reports[0].first_partial,
    null,
  );
});

test("rejects batch-only, mismatched-model and missing/duplicate live evidence", () => {
  for (const change of [
    { incremental: false },
    { model: "wrong" },
    { live_reports: undefined },
    { live_reports: [] },
    { live_reports: [report().live_reports[0], report().live_reports[0]] },
  ]) {
    assert.throws(() =>
      validateIncrementalResult({ ...report(), ...change }, model),
    );
  }
});

test("rejects missing, nonfinite, nonmonotonic or fabricated headless timings", () => {
  for (const change of [
    { first_audio: undefined },
    { key_up: undefined },
    { final_text: undefined },
    { tail_ms: undefined },
    { key_up: null },
    { final_text: NaN },
    { tail_ms: Infinity },
    { tail_ms: -1 },
    { key_up: 5300 },
    { first_audio: 5001 },
    { tail_ms: 100 },
    { audio_ms: 6000 },
    { session_id: -1 },
    { stream_mode: "false" },
    { fallback_used: undefined },
    { text_injected: 5500 },
    { inject_ms: 300 },
    { total_after_release_ms: undefined },
  ]) {
    const input = report();
    Object.assign(input.live_reports[0], change);
    assert.throws(
      () => validateIncrementalResult(input, model),
      JSON.stringify(change),
    );
  }
});

test("rejects contradictory first-partial evidence", () => {
  for (const change of [
    { first_partial: undefined },
    { first_partial: null },
    { first_partial_ms: null },
    { partial_count: 0 },
    { partial_count: 1.5 },
    { first_partial_ms: 1400 },
    { first_partial: 100, first_partial_ms: 100 },
    { first_partial: 5300, first_partial_ms: 5300 },
    { first_partial: null, first_partial_ms: null, partial_count: 2 },
  ]) {
    const input = report();
    Object.assign(input.live_reports[0], change);
    assert.throws(() => validateIncrementalResult(input, model));
  }
});

test("portable preflight rejects missing/invalid markers without modifying them", () => {
  // Preserve tiny test artifacts in the ignored app workspace for inspection.
  const root = resolve(import.meta.dirname, "../.tools/tmp");
  mkdirSync(root, { recursive: true });
  const directory = mkdtempSync(resolve(root, "incremental-portable-"));
  const binary = resolve(directory, "test.exe");
  const marker = resolve(directory, "portable");
  writeFileSync(binary, "fixture");
  assert.throws(() => requirePortableBinary(binary));
  writeFileSync(marker, "invalid");
  assert.throws(() => requirePortableBinary(binary));
  assert.equal(readFileSync(marker, "utf8"), "invalid");
  writeFileSync(marker, "Omilia Portable Mode\n");
  assert.equal(requirePortableBinary(binary), binary);
  assert.equal(readFileSync(marker, "utf8"), "Omilia Portable Mode\n");
  assert.throws(() => requirePortableBinary(directory));
});

test("trace opt-in reaches incremental fixture runs only", () => {
  const normal = [
    "--transcribe-file",
    "fixture.wav",
    "--model",
    model,
    "--json",
  ];
  assert.deepEqual(
    buildFixtureArgs("fixture.wav", model, "batch", true),
    normal,
  );
  assert.deepEqual(buildFixtureArgs("fixture.wav", model, "incremental"), [
    ...normal,
    "--incremental",
  ]);
  assert.deepEqual(
    buildFixtureArgs("fixture.wav", model, "incremental", true),
    [...normal, "--incremental", "--partial-trace"],
  );
});

test("partial trace preserves visible snapshots and distinguishes missing from empty", () => {
  const input = report();
  input.live_reports[0].partial_count = 1;
  const snapshot = { committed: "Please", tentative: "save the document." };
  input.partial_traces = [
    { events: [{ at_ms: 1300, snapshot }], omitted_events: 0 },
  ];
  assert.deepEqual(validatePartialTrace(input).events[0].snapshot, snapshot);
  input.partial_traces[0].events = [];
  assert.throws(() => validatePartialTrace(input));
  Object.assign(input.live_reports[0], {
    partial_count: 0,
    first_partial: null,
    first_partial_ms: null,
  });
  assert.deepEqual(validatePartialTrace(input).events, []);
  delete input.partial_traces;
  assert.throws(() => validatePartialTrace(input));
});

test("partial trace rejects fabricated freshness timing and silent truncation", () => {
  const event = (at_ms) => ({
    at_ms,
    snapshot: { committed: "", tentative: "hello" },
  });
  for (const trace of [
    { events: [event(1400), event(1300)], omitted_events: 0 },
    { events: [event(5300)], omitted_events: 0 },
    { events: [event(NaN)], omitted_events: 0 },
    { events: [{ at_ms: 1300, snapshot: {} }], omitted_events: 0 },
    { events: [event(1300)], omitted_events: 1 },
    {
      events: Array.from({ length: 257 }, () => event(1300)),
      omitted_events: 0,
    },
  ]) {
    const input = { ...report(), partial_traces: [trace] };
    assert.throws(() => validatePartialTrace(input));
  }
  const input = {
    ...report(),
    partial_traces: [
      {
        events: Array.from({ length: 256 }, () => event(1300)),
        omitted_events: 2,
      },
    ],
  };
  assert.equal(validatePartialTrace(input).omitted_events, 2);
});

test("visible partials cannot precede audio or a reported first partial", () => {
  for (const at_ms of [0, 159, 1200]) {
    const input = report();
    input.live_reports[0].partial_count = 1;
    input.partial_traces = [
      {
        events: [{ at_ms, snapshot: { committed: "", tentative: "hello" } }],
        omitted_events: 0,
      },
    ];
    assert.throws(() => validatePartialTrace(input));
  }
  const input = report();
  Object.assign(input.live_reports[0], {
    partial_count: 0,
    first_partial: null,
    first_partial_ms: null,
  });
  input.partial_traces = [
    {
      events: [
        { at_ms: 1400, snapshot: { committed: "hello", tentative: "" } },
      ],
      omitted_events: 0,
    },
  ];
  assert.throws(() => validatePartialTrace(input));
});
