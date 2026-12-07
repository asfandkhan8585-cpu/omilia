import { spawnSync } from "node:child_process";
import { readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { parseArgs } from "node:util";
import { fileURLToPath } from "node:url";
import { wordErrorRate, parseBatchResult } from "./evaluate-fixtures.mjs";

export function validateIncrementalResult(result, requestedModel) {
  parseBatchResult(JSON.stringify(result), requestedModel);
  if (
    result.incremental !== true ||
    !Array.isArray(result.live_reports) ||
    result.live_reports.length !== 1
  ) {
    throw new Error(
      "Expected one paced live report from the requested incremental run",
    );
  }
  const live = result.live_reports[0];
  const finite = (value) => Number.isFinite(value) && value >= 0;
  const same = (a, b) => Math.abs(a - b) < 0.1;
  if (
    !live ||
    !Number.isSafeInteger(live.session_id) ||
    live.session_id < 0 ||
    live.key_down !== 0 ||
    !finite(live.first_audio) ||
    !finite(live.key_up) ||
    !finite(live.final_text) ||
    !finite(live.audio_ms) ||
    !same(live.audio_ms, result.audio_secs * 1000) ||
    live.first_audio > live.key_up ||
    live.key_up > live.final_text ||
    !finite(live.tail_ms) ||
    !same(live.tail_ms, live.final_text - live.key_up) ||
    !Number.isSafeInteger(live.partial_count) ||
    live.partial_count < 0 ||
    typeof live.stream_mode !== "boolean" ||
    typeof live.fallback_used !== "boolean" ||
    live.text_injected !== null ||
    live.inject_ms !== null ||
    live.total_after_release_ms !== null
  ) {
    throw new Error(
      "Invalid live timing report: require finite, monotonic, complete headless evidence",
    );
  }
  if (live.first_partial === null) {
    if (live.first_partial_ms !== null || live.partial_count !== 0) {
      throw new Error(
        "A missing partial must have null timing and zero partial count",
      );
    }
  } else if (
    !finite(live.first_partial) ||
    !finite(live.first_partial_ms) ||
    !same(live.first_partial, live.first_partial_ms) ||
    live.partial_count < 1 ||
    live.first_partial < live.first_audio ||
    live.first_partial > live.final_text
  ) {
    throw new Error("Invalid first-partial timing or count");
  }
  return result;
}

export function requirePortableBinary(path) {
  const binary = resolve(path);
  if (!statSync(binary).isFile())
    throw new Error(`Not a binary file: ${binary}`);
  // Read an existing marker; never change the user's application profile.
  const marker = resolve(dirname(binary), "portable");
  if (
    !["Omilia Portable Mode", "Handy Portable Mode"].includes(
      readFileSync(marker, "utf8").trim(),
    )
  ) {
    throw new Error(
      `An existing valid portable marker is required beside the binary: ${marker}`,
    );
  }
  return binary;
}

export function buildFixtureArgs(wav, model, mode, trace = false) {
  const args = ["--transcribe-file", wav, "--model", model, "--json"];
  if (mode === "incremental") {
    args.push("--incremental");
    if (trace) args.push("--partial-trace");
  }
  return args;
}

export function validatePartialTrace(result) {
  const traces = result.partial_traces;
  if (!Array.isArray(traces) || traces.length !== 1) {
    throw new Error("Expected one opt-in fixture partial trace");
  }
  const trace = traces[0];
  if (
    !trace ||
    !Array.isArray(trace.events) ||
    trace.events.length > 256 ||
    !Number.isSafeInteger(trace.omitted_events) ||
    trace.omitted_events < 0 ||
    (trace.omitted_events > 0 && trace.events.length !== 256) ||
    trace.events.length + trace.omitted_events <
      result.live_reports[0].partial_count
  )
    throw new Error("Invalid bounded partial trace or omitted-event count");
  let previous = 0;
  const live = result.live_reports[0];
  for (const event of trace.events) {
    if (
      !event ||
      !Number.isFinite(event.at_ms) ||
      event.at_ms < previous ||
      event.at_ms > result.live_reports[0].final_text + 0.1 ||
      typeof event.snapshot?.committed !== "string" ||
      typeof event.snapshot?.tentative !== "string"
    )
      throw new Error("Invalid or nonmonotonic partial snapshot");
    if (
      (event.snapshot.committed.trim() || event.snapshot.tentative.trim()) &&
      (event.at_ms < live.first_audio ||
        live.first_partial === null ||
        event.at_ms + 0.1 < live.first_partial)
    )
      throw new Error("Visible text precedes audio or first-partial timing");
    previous = event.at_ms;
  }
  return trace;
}

function main() {
  // Runs serially so concurrent ASR jobs cannot distort either measurement.
  const { values } = parseArgs({
    options: {
      binary: { type: "string" },
      model: { type: "string" },
      output: { type: "string" },
      durations: { type: "string", default: "05,30,60" },
      trace: { type: "boolean", default: false },
    },
  });
  if (
    !values.binary?.trim() ||
    !values.model?.trim() ||
    !values.output?.trim()
  ) {
    throw new Error(
      "Required: --binary <omilia.exe> --model <installed id> --output <json> [--durations 05,30,60] [--trace]",
    );
  }
  const binary = requirePortableBinary(values.binary);
  const durations = values.durations.split(",");
  if (durations.some((duration) => !["05", "30", "60"].includes(duration)))
    throw new Error("Unsupported fixture duration");
  const reports = [];
  for (const duration of durations) {
    const fixture = `synthetic-${duration}s`;
    const reference = readFileSync(
      new URL(`../tests/fixtures/${fixture}.txt`, import.meta.url),
      "utf8",
    );
    const wav = new URL(`../tests/fixtures/${fixture}.wav`, import.meta.url);
    const results = {};
    for (const mode of ["batch", "incremental"]) {
      const args = buildFixtureArgs(
        fileURLToPath(wav),
        values.model,
        mode,
        values.trace,
      );
      const env = { ...process.env, OMILIA_DISABLE_UPDATER: "1" };
      // Evaluate exactly the selected model, not the separate developer override.
      delete env.OMILIA_SHERPA_ASSETS;
      const run = spawnSync(binary, args, {
        env,
        encoding: "utf8",
        timeout: 1_800_000,
        maxBuffer: 16 * 1024 * 1024,
        windowsHide: true,
      });
      if (run.error || run.status !== 0)
        throw new Error(`${mode} ${fixture}: ${run.error ?? run.stderr}`);
      const result = parseBatchResult(run.stdout, values.model);
      if (mode === "incremental") {
        validateIncrementalResult(result, values.model);
        if (values.trace) validatePartialTrace(result);
      }
      results[mode] = {
        ...result,
        accuracy: wordErrorRate(reference, result.text),
      };
    }
    const live = results.incremental.live_reports[0];
    reports.push({
      fixture,
      ...results,
      partial_before_release:
        live.first_partial !== null && live.first_partial < live.key_up,
      release_to_final_ms: live.tail_ms,
      accuracy_delta:
        results.incremental.accuracy.wer - results.batch.accuracy.wer,
    });
    writeFileSync(
      resolve(values.output),
      JSON.stringify(
        { synthetic: true, microphone_or_paste_test: false, reports },
        null,
        2,
      ) + "\n",
    );
    console.log(
      `${fixture}: batch ${results.batch.best_ms}ms; first partial ${live.first_partial_ms}ms; tail ${live.tail_ms}ms; WER ${results.incremental.accuracy.wer}; fallback ${live.fallback_used}`,
    );
  }
}

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  try {
    main();
  } catch (error) {
    console.error(`FAIL: ${error.message}`);
    process.exitCode = 1;
  }
}
