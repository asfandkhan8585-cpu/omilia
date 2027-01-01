import type { ModelInfo } from "@/bindings";
import manifest from "../../../src-tauri/src/catalog/catalog.json";

/** The backend's pinned manifest is the single source of languages and pack IDs. */
export const speechPacks = (models: ModelInfo[]) =>
  models.filter((model) => model.id.startsWith("tinyasr-"));

export const packForLanguage = (packs: ModelInfo[], code: string) =>
  packs.find((pack) => pack.supported_languages.includes(code));

export const supportedLanguages = (packs: ModelInfo[]) => [
  ...new Set(packs.flatMap((pack) => pack.supported_languages)),
];

export const packsForLanguages = (packs: ModelInfo[], languages: string[]) =>
  packs.filter((pack) =>
    languages.some(
      (language) => packForLanguage(packs, language)?.id === pack.id,
    ),
  );

export const selectedLanguagesReady = (
  packs: ModelInfo[],
  languages: string[],
) =>
  languages.length > 0 &&
  languages.every(
    (code) => packForLanguage(packs, code)?.is_downloaded === true,
  );

export const installedLanguages = (packs: ModelInfo[], languages: string[]) =>
  languages.filter((code) => packForLanguage(packs, code)?.is_downloaded);

/** Do not collapse actual TinyASR script/dialect variants into one option.
 * For older saved locale codes only, map to the exact supported code when
 * unambiguous. Otherwise ask the user to pick rather than guessing.
 */
export function normalizeLanguageChoices(
  packs: ModelInfo[],
  choices: string[],
) {
  const all = supportedLanguages(packs);
  const aliases: Record<string, string[]> = {
    nb: ["no-Bokmål", "no-Bokmal", "no"],
    no: ["no-Bokmål", "no-Bokmal", "nb"],
    nn: ["no-Nynorsk"],
    tl: ["fil"],
    iw: ["he"],
    jw: ["jv"],
  };
  const selected = choices.flatMap((code) => {
    if (all.includes(code)) return [code];
    const alias = aliases[code]?.find((candidate) => all.includes(candidate));
    if (alias) return [alias];
    const base = code.split(/[-_]/)[0];
    if (all.includes(base)) return [base];
    const candidates = all.filter((candidate) =>
      candidate.startsWith(base + "-"),
    );
    return candidates.length === 1 ? candidates : [];
  });
  return [...new Set(selected)];
}

/** Tinylid cannot distinguish scripts sharing an acoustic language. Mirror the
 * backend's exact-then-base classifier lookup from the same pinned manifest.
 */
export function distinctDetectorLanguages(codes: string[]): number {
  const labels = manifest.tinylid_labels
    .filter((code) => code !== "other" && code !== "nospeech")
    .map((code) => code.toLowerCase());
  const matches = codes
    .map((code) => code.toLowerCase())
    .map(
      (code) =>
        labels.find((label) => label === code) ??
        labels.find((label) => label === code.split("-")[0]),
    )
    .filter((code): code is string => code !== undefined);
  return new Set(matches).size;
}
