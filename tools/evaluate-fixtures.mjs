import { spawnSync } from "node:child_process";
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { performance } from "node:perf_hooks";

// English comparison policy: Unicode compatibility normalization, lowercase,
// ignore apostrophes, split punctuation/whitespace. No number/spelling expansion.
export function normalizeWords(text) {
  return (
    text
      .normalize("NFKC")
      .toLowerCase()
      .replace(/['\u2018\u2019]/gu, "")
      .match(/[\p{L}\p{N}]+/gu) ?? []
  );
}

export function wordErrorRate(reference, hypothesis) {
  const expected = normalizeWords(reference);
  const actual = normalizeWords(hypothesis);
  let previous = Array.from({ length: actual.length + 1 }, (_, index) => ({
    errors: index,
    substitutions: 0,
    deletions: 0,
    insertions: index,
  }));
  for (let row = 1; row <= expected.length; row++) {
    const current = [
      { errors: row, substitutions: 0, deletions: row, insertions: 0 },
    ];
    for (let column = 1; column <= actual.length; column++) {
      if (expected[row - 1] === actual[column - 1]) {
        current.push(previous[column - 1]);
        continue;
      }
      const substitution = previous[column - 1];
      const deletion = previous[column];
      const insertion = current[column - 1];
      const candidates = [
        {
          ...substitution,
          errors: substitution.errors + 1,
          substitutions: substitution.substitutions + 1,
        },
        {
          ...deletion,
          errors: deletion.errors + 1,
          deletions: deletion.deletions + 1,
        },
        {
          ...insertion,
          errors: insertion.errors + 1,
          insertions: insertion.insertions + 1,
        },
      ];
      current.push(
        candidates.reduce((best, candidate) =>
          candidate.errors < best.errors ? candidate : best,
        ),
      );
    }
    previous = current;
  }
  const counts = previous[actual.length];
  return {
    ...counts,
    reference_words: expected.length,
    hypothesis_words: actual.length,
    wer:
      expected.length === 0
        ? actual.length === 0
          ? 0
          : null
        : counts.errors / expected.length,
  };
}

export function parseBatchResult(stdout, requestedModel) {
  let result;
  try {
    result = JSON.parse(stdout.trim());
  } catch (error) {
    throw new Error(`The batch CLI returned invalid JSON: ${error.message}`);
  }
  if (
    !result ||
    typeof result !== "object" ||
    Array.isArray(result) ||
    typeof result.text !== "string" ||
    result.model !== requestedModel ||
    !Number.isFinite(result.load_ms) ||
    result.load_ms < 0 ||
    !Number.isFinite(result.audio_secs) ||
    result.audio_secs <= 0 ||
    !Array.isArray(result.transcribe_ms) ||
    result.transcribe_ms.length !== 1 ||
    result.transcribe_ms.some((value) => !Number.isFinite(value) || value < 0)
  ) {
    throw new Error(
      "Invalid batch CLI result: expected matching model, text, positive audio_secs, nonnegative load_ms and one transcribe_ms value.",
    );
  }
  return result;
}

function main() {
  const { values } = parseArgs({
    options: {
      binary: { type: "string" },
      model: { type: "string" },
      fixtures: {
        type: "string",
        default: fileURLToPath(new URL("../tests/fixtures/", import.meta.url)),
      },
      output: { type: "string" },
    },
    strict: true,
    allowPositionals: false,
  });
  if (!values.binary?.trim() || !values.model?.trim()) {
    throw new Error(
      "Usage: node tools/evaluate-fixtures.mjs --binary <omilia.exe> --model <installed-model-id> [--fixtures <directory>] [--output <results.json>]",
    );
  }
  const binary = resolve(values.binary);
  if (!statSync(binary).isFile())
    throw new Error(`Not a binary file: ${binary}`);
  // Do not modify this marker or touch the user's regular application profile.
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
  const fixtureDirectory = resolve(values.fixtures);
  const fixtures = readdirSync(fixtureDirectory)
    .filter((name) => name.toLowerCase().endsWith(".wav"))
    .sort();
  if (fixtures.length === 0)
    throw new Error(`No WAV fixtures found: ${fixtureDirectory}`);
  const reports = [];
  console.log(
    "BATCH CLI evaluation: decode/load/wall times do not measure streaming tail or key-release latency.",
  );
  for (const name of fixtures) {
    const wav = resolve(fixtureDirectory, name);
    const reference = readFileSync(
      resolve(fixtureDirectory, `${name.slice(0, -4)}.txt`),
      "utf8",
    );
    const argumentsList = [
      "--transcribe-file",
      wav,
      "--model",
      values.model,
      "--json",
    ];
    const start = performance.now();
    const child = spawnSync(binary, argumentsList, {
      shell: false,
      windowsHide: true,
      encoding: "utf8",
      env: { ...process.env, OMILIA_DISABLE_UPDATER: "1" },
      timeout: 600_000,
      maxBuffer: 8 * 1024 * 1024,
    });
    const wallMs = performance.now() - start;
    if (child.error)
      throw new Error(
        `${name}: could not run batch CLI: ${child.error.message}`,
      );
    if (child.status !== 0)
      throw new Error(
        `${name}: batch CLI exited ${child.status} (signal ${child.signal ?? "none"}): ${child.stderr?.trim()}`,
      );
    const result = parseBatchResult(child.stdout, values.model);
    const score = wordErrorRate(reference, result.text);
    const report = {
      fixture: name,
      mode: "batch_cli",
      binary,
      model: result.model,
      bound_backend: result.bound_backend ?? null,
      audio_ms: result.audio_secs * 1000,
      load_ms: result.load_ms,
      batch_decode_ms: result.transcribe_ms[0],
      process_wall_ms: Number(wallMs.toFixed(3)),
      ...score,
      reference: reference.trim(),
      hypothesis: result.text,
    };
    reports.push(report);
    const wer =
      score.wer === null
        ? "undefined (empty reference)"
        : `${(score.wer * 100).toFixed(2)}%`;
    console.log(
      `${name}: WER=${wer} (${score.errors}/${score.reference_words}), batch_decode_ms=${report.batch_decode_ms}, load_ms=${report.load_ms}, process_wall_ms=${report.process_wall_ms}`,
    );
  }
  if (values.output)
    writeFileSync(
      resolve(values.output),
      `${JSON.stringify(reports, null, 2)}\n`,
      "utf8",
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
