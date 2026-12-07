import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import { fileURLToPath } from "node:url";
import { wordErrorRate } from "./evaluate-fixtures.mjs";

export function validateStreamingReport(report) {
  const finite = (value) => Number.isFinite(value) && value >= 0;
  const hash = (value) =>
    typeof value === "string" && /^[a-f0-9]{64}$/u.test(value);
  if (
    typeof report?.text !== "string" ||
    report.runtime_version !== "2.0.1" ||
    report.stream_mode !== true ||
    report.fallback_used !== false ||
    report.feed_mode !== "accelerated_160ms_chunks" ||
    report.partial_before_end !== true ||
    !Number.isInteger(report.partial_count) ||
    report.partial_count < 1 ||
    !finite(report.audio_ms) ||
    report.audio_ms <= 0 ||
    report.audio_ms > 300000 ||
    !finite(report.first_partial_ms) ||
    !finite(report.first_partial_audio_ms) ||
    report.first_partial_audio_ms <= 0 ||
    report.first_partial_audio_ms >= report.audio_ms ||
    !finite(report.tail_ms) ||
    !finite(report.load_ms) ||
    !hash(report.runtime_sha256) ||
    !hash(report.model_manifest_sha256)
  )
    throw new Error(
      "Streaming proof requires native version/hash identity and a nonempty partial before the last audio chunk.",
    );
  return report;
}

function main() {
  const { values } = parseArgs({
    options: {
      binary: { type: "string" },
      runtime: { type: "string" },
      "runtime-sha256": { type: "string" },
      bundle: { type: "string" },
      output: { type: "string" },
    },
    strict: true,
  });
  for (const key of ["binary", "runtime", "runtime-sha256", "bundle"]) {
    if (!values[key]) throw new Error(`Required: --${key}`);
  }
  const fixtures = fileURLToPath(
    new URL("../tests/fixtures/", import.meta.url),
  );
  const baseline = JSON.parse(
    readFileSync(
      new URL("../docs/evidence/m1-batch-baseline.json", import.meta.url),
      "utf8",
    ),
  );
  const reports = [];
  console.log(
    "Accelerated native streaming fixture gate; timings do not measure microphone/hotkey/paste latency.",
  );
  for (const clip of baseline) {
    const child = spawnSync(
      resolve(values.binary),
      [
        "--runtime",
        resolve(values.runtime),
        "--runtime-sha256",
        values["runtime-sha256"],
        "--bundle",
        resolve(values.bundle),
        "--wav",
        resolve(fixtures, clip.fixture),
      ],
      {
        shell: false,
        windowsHide: true,
        encoding: "utf8",
        timeout: 600_000,
        maxBuffer: 8 * 1024 * 1024,
      },
    );
    if (child.error) throw child.error;
    if (child.status !== 0)
      throw new Error(
        `${clip.fixture}: native fixture process failed: ${child.stderr.trim()}`,
      );
    const report = validateStreamingReport(JSON.parse(child.stdout));
    if (
      report.runtime_sha256 !== values["runtime-sha256"].toLowerCase() ||
      report.audio_ms !== clip.audio_ms
    ) {
      throw new Error(
        "Runtime hash or fixture duration changed during evaluation",
      );
    }
    const reference = readFileSync(
      resolve(fixtures, clip.fixture.replace(/\.wav$/u, ".txt")),
      "utf8",
    );
    const score = wordErrorRate(reference, report.text);
    reports.push({ fixture: clip.fixture, ...report, ...score });
    console.log(
      `${clip.fixture}: WER=${(score.wer * 100).toFixed(2)}%, first_partial_audio_ms=${report.first_partial_audio_ms}, finish_ms=${report.tail_ms.toFixed(1)}`,
    );
  }
  if (new Set(reports.map((r) => r.model_manifest_sha256)).size !== 1)
    throw new Error("Model bundle changed between fixtures");
  const ratio = (rows) =>
    rows.reduce((n, r) => n + r.errors, 0) /
    rows.reduce((n, r) => n + r.reference_words, 0);
  const corpusWer = ratio(reports);
  const baselineWer = ratio(baseline);
  const result = {
    reports,
    corpus_wer: corpusWer,
    baseline_wer: baselineWer,
    maximum_regression: 0.05,
    passed: corpusWer <= baselineWer + 0.05,
  };
  if (values.output)
    writeFileSync(
      resolve(values.output),
      `${JSON.stringify(result, null, 2)}\n`,
      "utf8",
    );
  if (!result.passed)
    throw new Error(
      "Corpus WER exceeds the recorded baseline by more than five percentage points",
    );
  console.log(
    `PASS: native fixture partial/accuracy gate, corpus WER=${(corpusWer * 100).toFixed(2)}%`,
  );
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
