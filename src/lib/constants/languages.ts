/**
 * Presentation helpers for the backend's exact speech language codes.
 * Script and dialect options remain distinct, even if names are similar.
 */

/** `native` is the endonym, never translated. UI names: `languageName`. */
export interface Language {
  code: string;
  native: string;
}

// Intl names "nb" Norwegian Bokmål; people say Norwegian.
const NAME_CODES: Record<string, string> = { nb: "no" };
const NAMES: Record<string, string> = {
  "no-Bokmål": "Norwegian (Bokmål)",
  "no-Nynorsk": "Norwegian (Nynorsk)",
  "ja-Hira": "Japanese (Hiragana)",
  "ja-Kana": "Japanese (Katakana)",
};

/** A language's name in the UI language ("Chinese", "Chinesisch"). */
export const languageName = (code: string, uiLanguage: string): string => {
  try {
    const names = new Intl.DisplayNames([uiLanguage, "en"], {
      type: "language",
    });
    return NAMES[code] ?? names.of(NAME_CODES[code] ?? code) ?? code;
  } catch {
    return NAMES[code] ?? code;
  }
};

/** Languages' names as a list in the UI language ("English and Chinese"). */
export const languageList = (codes: string[], uiLanguage: string): string =>
  new Intl.ListFormat(uiLanguage, { type: "conjunction" }).format(
    codes.map((code) => languageName(code, uiLanguage)),
  );

// Scripts that capitalize a name's first letter. (Georgian has capitals but
// doesn't start words with them.)
const CASED =
  /^[\p{Script=Latin}\p{Script=Cyrillic}\p{Script=Greek}\p{Script=Armenian}]/u;

/** A language's name in itself, capitalized as a heading ("Français"). */
const endonym = (code: string): string => {
  const name = languageName(code, code);
  if (!CASED.test(name)) return name;
  try {
    return name.charAt(0).toLocaleUpperCase(code) + name.slice(1);
  } catch {
    return name.charAt(0).toUpperCase() + name.slice(1);
  }
};

/** A language's exact code, independent of model catalog. */
export const getLanguage = (code: string): Language => ({
  code,
  native: endonym(code),
});

export const languagesOf = (codes: readonly string[]): Language[] =>
  [...new Set(codes)]
    .sort((a, b) => languageName(a, "en").localeCompare(languageName(b, "en")))
    .map(getLanguage);
export const supportsLanguage = (
  codes: readonly string[],
  language: string,
): boolean => codes.includes(language);

// What people might type that isn't the endonym or the name.
const ALIASES: Record<string, string[]> = {
  zh: [
    "chinese",
    "mandarin",
    "putonghua",
    "guoyu",
    "普通话",
    "國語",
    "汉语",
    "華語",
    "中文",
  ],
  yue: ["cantonese", "广东话", "廣東話", "粤语", "粵語"],
  fa: ["farsi"],
  fil: ["tagalog", "pilipino"],
  nb: ["norwegian", "bokmål", "bokmal"],
  ms: ["malaysian", "melayu"],
  id: ["indonesian", "bahasa"],
  he: ["ivrit"],
  hi: ["hindustani"],
  ja: ["nihongo"],
  ko: ["hangul", "hangugeo"],
};

/** Languages matching a query; a prefix match on any name beats a substring. */
export const searchLanguages = (
  query: string,
  uiLanguage: string,
  languages: readonly Language[],
): Language[] => {
  const q = query.trim().toLowerCase();
  if (!q) return languages.slice();
  const hits: [number, Language][] = [];
  for (const l of languages) {
    const names = [
      l.native,
      languageName(l.code, uiLanguage),
      languageName(l.code, "en"),
      l.code,
      ...(ALIASES[l.code] ?? []),
    ].map((n) => n.toLowerCase());
    const prefix = names.some((n) => n.startsWith(q));
    if (prefix || names.some((n) => n.includes(q)))
      hits.push([prefix ? 0 : 1, l]);
  }
  return hits.sort((a, b) => a[0] - b[0]).map(([, l]) => l);
};
