import assert from "node:assert/strict";
import catalog from "../src-tauri/src/catalog/catalog.json";
import {
  getLanguage,
  searchLanguages,
} from "../src/lib/constants/languages.ts";

assert.match(catalog.revision, /^[a-f0-9]{40}$/u);
const manifest = catalog.packs;
const ids = new Set<string>();
const filenames = new Set<string>();
const languageCodes = new Set<string>();
for (const pack of manifest) {
  assert.ok(!ids.has(pack.id), `Duplicate pack id: ${pack.id}`);
  ids.add(pack.id);
  assert.ok(
    !filenames.has(pack.filename),
    `Duplicate pack file: ${pack.filename}`,
  );
  filenames.add(pack.filename);
  assert.match(pack.filename, /^[\w.-]+\.gz$/u);
  assert.match(pack.sha256, /^[a-f0-9]{64}$/u);
  assert.ok(Number.isSafeInteger(pack.size_bytes) && pack.size_bytes > 0);
  assert.equal(pack.version, 10);
  if (!pack.id.startsWith("tinyasr-")) continue;
  assert.ok(pack.languages.length > 0);
  for (const code of pack.languages) {
    assert.ok(!languageCodes.has(code), `Ambiguous language pack: ${code}`);
    languageCodes.add(code);
    const language = getLanguage(code);
    assert.equal(language.code, code);
    assert.ok(language.native.trim(), `Missing language name: ${code}`);
    const match = searchLanguages(code, "en", [language]);
    assert.equal(match.length, 1, `Language must be searchable: ${code}`);
  }
}
assert.equal(
  catalog.tinylid_labels.length,
  new Set(catalog.tinylid_labels).size,
);
assert.ok(catalog.tinylid_labels.includes("other"));
assert.ok(
  catalog.tinylid_labels.includes("en") &&
    catalog.tinylid_labels.includes("ur"),
);
assert.ok(ids.has("silero-vad") && ids.has("tinylid"));
assert.ok(ids.has("tinyasr-en-ru-uk"));
assert.ok(languageCodes.has("en") && languageCodes.has("ur"));
assert.ok(!languageCodes.has("tinylid") && !languageCodes.has("silero-vad"));
console.log(
  `PASS: ${languageCodes.size} unique language codes across ${manifest.filter((pack) => pack.id.startsWith("tinyasr-")).length} speech packs; verified pinned metadata and auxiliary pack visibility.`,
);
