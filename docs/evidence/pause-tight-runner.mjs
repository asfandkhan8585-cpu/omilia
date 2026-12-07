import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import {
  parseBatchResult,
  wordErrorRate,
} from "../../tools/evaluate-fixtures.mjs";
import {
  requirePortableBinary,
  validateIncrementalResult,
  validatePartialTrace,
} from "../../tools/evaluate-incremental.mjs";

const binary = requirePortableBinary("target/debug/omilia-pause-final.exe");
const model = "handy-computer/Qwen3-ASR-1.7B-gguf/Qwen3-ASR-1.7B-Q8_0.gguf";
const reports = [];
for (const duration of ["30", "60"]) {
  const fixture = `synthetic-${duration}s`;
  const original = readFileSync(`tests/fixtures/${fixture}.wav`);
  let at = 12;
  while (original.toString("ascii", at, at + 4) !== "data") {
    at += 8 + original.readUInt32LE(at + 4);
    if (at + 8 > original.length) throw new Error("Missing WAV data");
  }
  const pcm = original.subarray(at + 8, at + 8 + original.readUInt32LE(at + 4));
  let last = pcm.length / 2 - 1;
  while (last >= 0 && pcm.readInt16LE(last * 2) === 0) last--;
  const samples = Math.min(pcm.length / 2, last + 1 + 3200);
  const wav = Buffer.alloc(44 + samples * 2);
  wav.write("RIFF", 0);
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(16000, 24);
  wav.writeUInt32LE(32000, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write("data", 36);
  wav.writeUInt32LE(samples * 2, 40);
  pcm.copy(wav, 44, 0, samples * 2);
  const path = resolve(`.tools/tmp/pause-tight-${duration}.wav`);
  writeFileSync(path, wav);
  const env = { ...process.env, HANDY_DISABLE_UPDATER: "1" };
  delete env.OMILIA_SHERPA_ASSETS;
  const run = spawnSync(
    binary,
    [
      "--transcribe-file",
      path,
      "--model",
      model,
      "--json",
      "--incremental",
      "--partial-trace",
    ],
    {
      env,
      encoding: "utf8",
      timeout: 1800000,
      windowsHide: true,
      maxBuffer: 16 * 1024 * 1024,
    },
  );
  writeFileSync(
    `docs/evidence/pause-tight-${duration}-stderr.txt`,
    run.stderr ?? "",
  );
  if (run.error || run.status !== 0) throw new Error(run.error ?? run.stderr);
  const result = parseBatchResult(run.stdout, model);
  validateIncrementalResult(result, model);
  validatePartialTrace(result);
  const accuracy = wordErrorRate(
    readFileSync(`tests/fixtures/${fixture}.txt`, "utf8"),
    result.text,
  );
  reports.push({
    fixture,
    input: {
      original_samples: pcm.length / 2,
      last_nonzero_sample: last,
      retained_samples: samples,
      trailing_padding_samples: samples - last - 1,
      sha256: createHash("sha256").update(wav).digest("hex"),
      encoding:
        "PCM16 mono 16000 Hz, original PCM prefix plus 200ms existing padding",
    },
    result,
    accuracy,
  });
  writeFileSync(
    "docs/evidence/pause-tight-results.json",
    JSON.stringify(
      { synthetic: true, microphone_or_paste_test: false, reports },
      null,
      2,
    ) + "\n",
  );
  console.log(
    `${fixture} tight: ${samples / 16000}s input; tail ${result.live_reports[0].tail_ms}ms; fallback ${result.live_reports[0].fallback_used}; errors ${accuracy.errors}/${accuracy.reference_words}`,
  );
}
