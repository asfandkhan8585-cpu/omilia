import assert from "node:assert/strict";
import { test } from "node:test";
import {
  normalizeWords,
  wordErrorRate,
  parseBatchResult,
} from "./evaluate-fixtures.mjs";

test("English normalization ignores case/punctuation and normalizes curly contractions", () => {
  assert.deepEqual(
    normalizeWords("  DON’T stop—please! Full-width: ＡＢＣ. "),
    ["dont", "stop", "please", "full", "width", "abc"],
  );
  assert.equal(wordErrorRate("Don't STOP.", "don’t stop!").wer, 0);
});

test("WER counts substitutions, deletions and insertions", () => {
  assert.deepEqual(wordErrorRate("one two three", "one four three five"), {
    errors: 2,
    substitutions: 1,
    deletions: 0,
    insertions: 1,
    reference_words: 3,
    hypothesis_words: 4,
    wer: 2 / 3,
  });
  assert.equal(wordErrorRate("one two three", "one three").deletions, 1);
});

test("Repeated spoken words are not collapsed", () => {
  const score = wordErrorRate("very very good", "very good");
  assert.equal(score.reference_words, 3);
  assert.equal(score.deletions, 1);
  assert.equal(score.wer, 1 / 3);
});

test("Empty references are explicit and WER may exceed one", () => {
  assert.equal(wordErrorRate("", "").wer, 0);
  assert.equal(wordErrorRate("", "invented words").wer, null);
  assert.equal(wordErrorRate("hello", "").wer, 1);
  assert.equal(wordErrorRate("hello", "hello extra extra").wer, 2);
});

test("CLI result validation rejects corrupt/mismatched/missing timing data", () => {
  assert.throws(() => parseBatchResult("not JSON", "test"), /invalid JSON/);
  assert.throws(
    () => parseBatchResult("{}", "test"),
    /Invalid batch CLI result/,
  );
  assert.throws(
    () =>
      parseBatchResult(
        '{"text":"x","model":"wrong","audio_secs":1,"load_ms":0,"transcribe_ms":[0]}',
        "test",
      ),
    /Invalid batch CLI result/,
  );
  assert.throws(
    () =>
      parseBatchResult(
        '{"text":"x","model":"test","audio_secs":1,"load_ms":0,"transcribe_ms":[-1]}',
        "test",
      ),
    /Invalid batch CLI result/,
  );
});
