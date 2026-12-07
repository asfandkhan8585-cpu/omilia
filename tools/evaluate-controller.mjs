import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { wordErrorRate } from "./evaluate-fixtures.mjs";

// Validate measured native evidence, never manufacture missing fields.
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const path = process.argv[2];
if (!path)
  throw new Error(
    "Usage: node tools/evaluate-controller.mjs <native-proof.json>",
  );
const report = JSON.parse(readFileSync(resolve(path), "utf8"));
if (
  report.runtime_version !== "2.0.1" ||
  report.passed !== true ||
  report.soak_requested !== 200 ||
  report.soak_completed !== 200 ||
  report.soak_same_text !== true ||
  report.forced_drop_samples <= 0 ||
  report.forced_batch_failure !== true ||
  report.forced_latency_report?.fallback_used !== true ||
  report.forced_latency_report?.stream_mode !== true ||
  !report.forced_recovered_partial?.trim() ||
  !Number.isFinite(report.median_tail_spread_ms) ||
  report.median_tail_spread_ms > 50 ||
  report.proof?.length !== 3
) {
  throw new Error("Native controller proof/soak/fallback gate failed");
}
const baseline = JSON.parse(
  readFileSync(resolve(root, "docs/evidence/m1-batch-baseline.json"), "utf8"),
);
let errors = 0;
let words = 0;
for (const clip of baseline) {
  const row = report.proof.find((r) => r.fixture === clip.fixture);
  if (
    !row ||
    row.partial_before_end !== true ||
    row.tail_runs_ms?.length !== 3 ||
    row.tail_runs_ms.some((v) => !Number.isFinite(v) || v < 0)
  ) {
    throw new Error(`Missing measured early partial/tails: ${clip.fixture}`);
  }
  const reference = readFileSync(
    resolve(root, "tests/fixtures", clip.fixture.replace(/\.wav$/u, ".txt")),
    "utf8",
  );
  const score = wordErrorRate(reference, row.text);
  errors += score.errors;
  words += score.reference_words;
  console.log(
    `${clip.fixture}: WER=${(100 * score.wer).toFixed(2)}%, median finish=${row.median_tail_ms.toFixed(2)} ms`,
  );
}
const baselineWer =
  baseline.reduce((n, r) => n + r.errors, 0) /
  baseline.reduce((n, r) => n + r.reference_words, 0);
if (errors / words > baselineWer + 0.05)
  throw new Error("Native WER regression exceeds five percentage points");
console.log(
  `PASS: ${report.soak_completed} native sessions; ${errors}/${words} word errors; median tail spread ${report.median_tail_spread_ms.toFixed(2)} ms; forced-drop last-partial recovery.`,
);
