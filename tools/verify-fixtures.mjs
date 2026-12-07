import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const directory = resolve(
  process.argv[2] ??
    fileURLToPath(new URL("../tests/fixtures/", import.meta.url)),
);
const manifest = JSON.parse(
  readFileSync(resolve(directory, "manifest.json"), "utf8"),
);
assert.deepEqual(
  manifest.map((entry) => entry.duration_ms),
  [5000, 30000, 60000],
);

for (const entry of manifest) {
  const wave = readFileSync(resolve(directory, `${entry.id}.wav`));
  const transcript = readFileSync(resolve(directory, `${entry.id}.txt`));
  assert.equal(wave.toString("ascii", 0, 4), "RIFF");
  assert.equal(wave.readUInt32LE(4), wave.length - 8);
  assert.equal(wave.toString("ascii", 8, 12), "WAVE");
  let format;
  let pcm;
  for (let offset = 12; offset + 8 <= wave.length; ) {
    const tag = wave.toString("ascii", offset, offset + 4);
    const length = wave.readUInt32LE(offset + 4);
    const start = offset + 8;
    assert.ok(start + length <= wave.length, "RIFF chunk must fit the file");
    if (tag === "fmt ") {
      format = {
        encoding: wave.readUInt16LE(start),
        channels: wave.readUInt16LE(start + 2),
        sampleRate: wave.readUInt32LE(start + 4),
        byteRate: wave.readUInt32LE(start + 8),
        blockAlign: wave.readUInt16LE(start + 12),
        bits: wave.readUInt16LE(start + 14),
      };
    } else if (tag === "data") {
      pcm = wave.subarray(start, start + length);
    }
    offset = start + length + (length % 2);
  }
  assert.deepEqual(format, {
    encoding: 1,
    channels: 1,
    sampleRate: 16000,
    byteRate: 32000,
    blockAlign: 2,
    bits: 16,
  });
  assert.ok(pcm?.length > 0);
  assert.equal(pcm.length / 2, entry.sample_count);
  assert.equal(pcm.length / 32, entry.duration_ms);
  assert.ok(
    pcm.some((byte) => byte !== 0),
    "Fixture must contain non-silent samples",
  );
  const speechBytes = Math.round(entry.synthesized_audio_ms * 32);
  assert.equal(speechBytes % 2, 0);
  assert.ok(speechBytes <= pcm.length);
  assert.ok(
    pcm.subarray(speechBytes).every((byte) => byte === 0),
    "Appended padding must be silence",
  );
  assert.equal(
    entry.synthesized_audio_ms + entry.appended_silence_ms,
    entry.duration_ms,
  );
  assert.ok(transcript.toString("utf8").trim().length > 0);
  assert.equal(
    createHash("sha256").update(wave).digest("hex"),
    entry.wav_sha256,
  );
  assert.equal(
    createHash("sha256").update(transcript).digest("hex"),
    entry.transcript_sha256,
  );
  console.log(
    `PASS ${entry.id}: PCM16 mono 16000 Hz, ${entry.sample_count} samples, ${entry.duration_ms} ms, signal present, padding and SHA256 verified`,
  );
}
