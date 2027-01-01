# TinyASR migration

This change replaces the legacy speech engines with Telegram's TinyASR. The
source revision is `82df8aaa266baacd80f54f80459028dd24e55b31` (Apache-2.0), and
model data is pinned to Hugging Face revision
`688bb321efd4609a4ff1378647faba0a6ce4e48e`. The runtime and model catalog are
separate: the installer includes no speech weights.

See the [upstream integration guide](https://github.com/dkaraush/tinyasr/blob/82df8aaa266baacd80f54f80459028dd24e55b31/INTEGRATION.md)
and [model catalog](https://huggingface.co/TelegramMessenger/TinyASR/blob/688bb321efd4609a4ff1378647faba0a6ce4e48e/models.json).
The version-10 manifest resolves to 37 selectable ASR packs, 94 language/script
codes and approximately 73 base languages. The catalog, not the filename or a
marketing count, determines supported language variants. For example Urdu,
Hindi and Marathi share one pack. English plus this pack and the required
Silero VAD occupy 67,183,378 compressed download bytes (~64.1 MiB); optional
tinylid adds 3,877,996 bytes (~3.7 MiB). The unpacked storage footprint differs.

## Existing language coverage

Comparing ASR entries in Omilia v1.0.5 at `7596cf8` with the pinned manifest,
these 30 previously catalogued languages have no offered TinyASR equivalent:
Tibetan, Breton, Catalan, Welsh, Basque, Filipino/Tagalog, Faroese, Irish,
Galician, Hausa, Hawaiian, Haitian Creole, Javanese, Latin, Luxembourgish,
Lingala, Malagasy, Māori, Maltese, Nepali, Occitan, Pashto, Sanskrit, Sindhi,
Shona, Somali, Sundanese, Swahili, Yiddish and Yoruba. This compares catalogs,
not the user's downloaded models. Norwegian Bokmål and Nynorsk remain distinct
via explicit mapping. English, Urdu, Hindi and Punjabi remain available. Urdu
script text is not a promise of Roman Urdu transliteration; code-switching
accuracy is not guaranteed by a one-language session.

## Existing installations

Do not remove the user's old model directories or shared Hugging Face cache
as part of the upgrade. They may be used by other applications or a rollback.
Keep audio, history, keyboard and paste settings. Require the user to choose
and install a compatible pack before dictation. No legacy speech engine is
available in this build. A selected language is separate from the underlying
shared pack; removing one language must not remove a pack still needed by
another selected language.

## Validation gates

Compare the same old/new release profile on the same Windows hardware. Report
raw word/character error rate separately from intended-text cleanup accuracy;
report cold/warm p50 and p95 finalization-to-paste latency, cleanup-only delay,
peak process-tree RAM, exact installer bytes and optional model storage.

Test voice onset, noisy and silent input, long pauses, cancel, explicit
language and opt-in detection, file transcription, clipboard preservation,
exactly one final paste, interrupted/corrupt pack downloads, restart offline,
shared-pack lifecycle, and old settings import. Text fixtures and native
Linux inference tests provide supporting evidence, not a substitute for real
Windows GUI and microphone validation. Document failures and unmeasured metrics
rather than publishing benchmark claims from unrelated hardware.
