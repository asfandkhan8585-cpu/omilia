// Validate identical benchmark inputs and report text-only accuracy/latency.
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { normalizeWords, wordErrorRate } from "./evaluate-fixtures.mjs";

function readJson(path) {
  const bytes = readFileSync(path);
  const encoding = bytes[0] === 0xff && bytes[1] === 0xfe ? "utf16le" : "utf8";
  return JSON.parse(bytes.toString(encoding).replace(/^\uFEFF/u, ""));
}
const corpusPath = "tests/fixtures/cleanup.json";
const corpus = readJson(corpusPath);
const reports = ["before", "after"].map((phase) => {
  const path = `docs/evidence/cleanup-${phase}.json`;
  const report = readJson(path);
  assert.equal(report.results.length, corpus.length);
  let errors = 0;
  let words = 0;
  const categories = {};
  for (const [i, row] of report.results.entries()) {
    assert.equal(row.input, corpus[i].input);
    assert.equal(row.expected, corpus[i].expected);
    assert.equal(row.exact, row.actual === row.expected);
    const score = wordErrorRate(row.expected, row.actual);
    errors += score.errors;
    words += score.reference_words;
    const group = (categories[row.category] ??= { exact: 0, cases: 0 });
    group.cases++;
    group.exact += Number(row.exact);
    if (phase === "after") {
      const source = normalizeWords(row.input);
      let position = 0;
      for (const word of normalizeWords(row.actual)) {
        while (position < source.length && source[position] !== word)
          position++;
        assert.ok(
          position < source.length,
          `inserted/reordered word: ${corpus[i].id}`,
        );
        position++;
      }
    }
  }
  // Canonical UTF-8 evidence regardless of PowerShell's redirected encoding.
  writeFileSync(path, `${JSON.stringify(report, null, 2)}\n`);
  return {
    phase,
    cases: corpus.length,
    exact: report.exact,
    errors,
    words,
    text_wer: errors / words,
    p50_us: report.p50_us,
    p95_us: report.p95_us,
    max_us: report.max_us,
    first_exact: report.results.filter((r) => r.first_exact ?? r.exact).length,
    timed_mismatches: report.results.every((r) =>
      Number.isInteger(r.timed_mismatches),
    )
      ? report.results.reduce((n, r) => n + r.timed_mismatches, 0)
      : null,
    categories,
  };
});
const summary = {
  date: "2026-11-15",
  base: "b9d0612e",
  scope: "synthetic text cleanup only; excludes ASR, audio, paste",
  corpus_sha256: createHash("sha256")
    .update(readFileSync(corpusPath))
    .digest("hex"),
  rustc: "1.99.1 (58cf8f9c3 2026-10-13)",
  platform: "Windows x64, Intel64 Family 6 Model 186 Stepping 2",
  profile: "dev unoptimized; no competing build during timed runs",
  iterations_per_case: 100,
  baseline_benchmark_sha256:
    "96674ee8295cdd4bf3d1de9673a6165c39652851d835f59bbd83754aeba97072",
  reports,
  median_speedup: reports[0].p50_us / reports[1].p50_us,
  all_after_outputs_are_input_subsequences: true,
};
writeFileSync(
  "docs/evidence/cleanup-summary.json",
  `${JSON.stringify(summary, null, 2)}\n`,
);
console.log(JSON.stringify(summary, null, 2));
assert.equal(
  reports[1].exact,
  corpus.length,
  "warmed cleanup corpus accuracy gate",
);
assert.equal(
  reports[1].timed_mismatches,
  0,
  "timed cleanup calls must match the reference",
);
assert.ok(
  reports[1].p95_us < reports[0].p95_us,
  "cleanup p95 improvement gate",
);
