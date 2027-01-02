import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ModelInfo } from "@/bindings";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { useModelStore } from "@/stores/modelStore";
import { useSettingsStore } from "@/stores/settingsStore";
import {
  getLanguage,
  languageList,
  languageName,
  searchLanguages,
} from "@/lib/constants/languages";
import {
  installedLanguages,
  normalizeLanguageChoices,
  packForLanguage,
  packsForLanguages,
  supportedLanguages,
} from "@/lib/models/languagePacks";

/** Use the persisted backend command results, never an optimistic UI success. */
export async function saveSpeechLanguages(languages: string[]) {
  if (!languages.length) throw new Error("At least one language is required");
  // The backend updates the enabled list, chosen language and active pack
  // atomically. Its failure must leave the previous selection intact.
  const result = await commands.changeSpokenLanguagesSetting(languages);
  if (result.status === "error") throw new Error(result.error);
  await Promise.all([
    useSettingsStore.getState().refreshSettings(),
    useModelStore.getState().loadCurrentModel(),
  ]);
}

/** Controlled, keyboard-accessible selections. The same pack can cover several
 * distinct languages, but selecting one never implicitly opts into the others.
 */
export function SpeechLanguagePicker({
  packs,
  selected,
  onChange,
  disabled = false,
}: {
  packs: ModelInfo[];
  selected: string[];
  onChange: (codes: string[]) => void;
  disabled?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const [query, setQuery] = useState("");
  const all = supportedLanguages(packs).map(getLanguage);
  all.sort((a, b) =>
    languageName(a.code, i18n.language).localeCompare(
      languageName(b.code, i18n.language),
    ),
  );
  const filtered = searchLanguages(query, i18n.language, all);
  return (
    <div className="flex min-h-0 flex-col gap-2">
      <input
        type="search"
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        placeholder={t("tinyasr.search")}
        aria-label={t("tinyasr.search")}
        className="w-full shrink-0 rounded-lg border border-line-strong bg-background px-3 py-2 text-sm focus:outline-none focus:ring-1 focus:ring-logo-primary"
      />
      {!!selected.length && (
        <p className="m-0 text-sm text-ink-2" aria-live="polite">
          {t("tinyasr.selected", {
            languages: languageList(selected, i18n.language),
          })}
        </p>
      )}
      <div
        role="group"
        aria-label={t("tinyasr.spokenLanguages")}
        className="grid min-h-0 max-h-64 grid-cols-2 gap-1 overflow-y-auto rounded-lg border border-line p-2 sm:grid-cols-3"
      >
        {filtered.map((language) => (
          <label
            key={language.code}
            className="flex min-w-0 cursor-pointer items-start gap-2 rounded-md px-2 py-2 text-start text-small hover:bg-wash"
          >
            <input
              type="checkbox"
              checked={selected.includes(language.code)}
              disabled={disabled}
              onChange={(event) =>
                onChange(
                  event.target.checked
                    ? [...selected, language.code]
                    : selected.filter((code) => code !== language.code),
                )
              }
              className="mt-1 shrink-0 accent-logo-primary"
            />
            <span className="min-w-0 break-words">
              <bdi>{languageName(language.code, i18n.language)}</bdi>
              {language.native !==
                languageName(language.code, i18n.language) && (
                <small className="block text-ink-3" lang={language.code}>
                  {language.native}
                </small>
              )}
              {language.code.includes("-") && (
                <small className="block text-ink-3">{language.code}</small>
              )}
            </span>
          </label>
        ))}
        {!filtered.length && (
          <p className="col-span-full py-4 text-center text-ink-3">
            {t("tinyasr.noLanguages")}
          </p>
        )}
      </div>
    </div>
  );
}

/** Pack downloads reuse the verified backend transfer events. Each unique
 * pack is displayed once; sequential installation also avoids concurrent VAD
 * requests. Cancelling or failing stops a download-all queue until retry.
 */
export function SpeechPackDownloads({
  packs,
  selected,
  enabledLanguages = [],
  activeLanguage,
  activePack,
  preview = false,
  allowDelete = false,
}: {
  packs: ModelInfo[];
  selected: string[];
  enabledLanguages?: string[];
  activeLanguage?: string;
  activePack?: string;
  preview?: boolean;
  allowDelete?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const {
    downloadingModels,
    verifyingModels,
    downloadProgress,
    downloadModel,
    cancelDownload,
    deleteModel,
    loadModels,
  } = useModelStore();
  const [queueBusy, setQueueBusy] = useState(false);
  const queueGeneration = useRef(0);
  const selectedKey = selected.join("|");
  useEffect(() => {
    return () => {
      queueGeneration.current += 1;
    };
  }, [selectedKey]);

  const [rowBusy, setRowBusy] = useState<string | null>(null);
  const [failed, setFailed] = useState<string[]>([]);
  const [deletePrompt, setDeletePrompt] = useState<string | null>(null);
  const [error, setError] = useState("");
  const required = packsForLanguages(packs, selected);
  const missing = required.filter((pack) => !pack.is_downloaded);
  const items = packs.filter(
    (pack) =>
      required.some((item) => item.id === pack.id) ||
      (allowDelete &&
        (pack.is_downloaded || pack.partial_size > 0 || pack.is_downloading)) ||
      downloadingModels[pack.id] ||
      verifyingModels[pack.id],
  );
  const transferInProgress = items.some(
    (pack) =>
      pack.is_downloading ||
      !!downloadingModels[pack.id] ||
      !!verifyingModels[pack.id],
  );

  const run = async (pack: ModelInfo) => {
    setFailed((previous) => previous.filter((id) => id !== pack.id));
    const ok = await downloadModel(pack.id);
    await loadModels();
    const ready = !!useModelStore
      .getState()
      .models.find((model) => model.id === pack.id && model.is_downloaded);
    if (!ok || !ready) {
      setFailed((previous) => [...new Set([...previous, pack.id])]);
      return false;
    }
    return true;
  };

  const downloadAll = async () => {
    if (queueBusy || transferInProgress || preview || rowBusy) return;
    const generation = ++queueGeneration.current;
    setQueueBusy(true);
    setError("");
    try {
      for (const pack of missing) {
        if (generation !== queueGeneration.current) break;
        const current = useModelStore
          .getState()
          .models.find((model) => model.id === pack.id);
        if (current?.is_downloaded) continue;
        if (!(await run(pack))) break;
      }
    } catch (cause) {
      setError(String(cause));
    } finally {
      setQueueBusy(false);
    }
  };

  // Re-read model statuses if returning to the screen after a restart.
  useEffect(() => {
    if (!preview) void loadModels();
  }, [preview, loadModels]);

  return (
    <section className="min-w-0 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="m-0 text-sm font-semibold">{t("tinyasr.packs")}</p>
        {missing.length > 0 && (
          <Button
            type="button"
            size="sm"
            disabled={
              queueBusy || transferInProgress || preview || rowBusy !== null
            }
            onClick={downloadAll}
          >
            {t("tinyasr.downloadMissing")}
          </Button>
        )}
      </div>
      {required.length > 0 && (
        <p className="m-0 text-xs text-ink-3">
          {t("tinyasr.packSummary", { count: required.length })}
        </p>
      )}
      {error && (
        <p role="alert" className="m-0 break-words text-sm text-error">
          {error}
        </p>
      )}
      {!items.length && (
        <p className="m-0 text-sm text-ink-3">{t("tinyasr.pickLanguages")}</p>
      )}
      {items.map((pack) => {
        const verifying = !!verifyingModels[pack.id];
        const downloading = !!downloadingModels[pack.id] || pack.is_downloading;
        const progress = downloadProgress[pack.id];
        const percent = Math.min(100, Math.max(0, progress?.percentage ?? 0));
        const shared = languageList(pack.supported_languages, i18n.language);
        const references = enabledLanguages.filter(
          (code) => packForLanguage(packs, code)?.id === pack.id,
        );
        const inUse =
          references.length > 0 ||
          activePack === pack.id ||
          (activeLanguage !== undefined &&
            pack.supported_languages.includes(activeLanguage));
        const status = verifying
          ? t("tinyasr.verifying")
          : downloading
            ? t("tinyasr.downloading", { percent: Math.round(percent) })
            : pack.is_downloaded
              ? t("tinyasr.installed")
              : failed.includes(pack.id)
                ? t("tinyasr.interrupted")
                : pack.partial_size > 0
                  ? t("tinyasr.partial")
                  : t("tinyasr.notDownloaded");
        return (
          <article
            key={pack.id}
            data-pack-id={pack.id}
            className="rounded-lg border border-line px-3 py-3 text-start"
          >
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div className="min-w-0 flex-1">
                <h3 className="m-0 break-words text-sm font-semibold">
                  {shared}
                </h3>
                <p className="m-0 break-words text-xs text-ink-3">
                  {t("tinyasr.sizeAndStatus", { size: pack.size_mb, status })}
                </p>
                {pack.supported_languages.length > 1 && (
                  <p className="my-1 text-xs text-ink-2">
                    {t("tinyasr.sharedPack")}
                  </p>
                )}
                {allowDelete && inUse && (
                  <p className="my-1 text-xs text-ink-2">
                    {references.length
                      ? t("tinyasr.packInUse", {
                          languages: languageList(references, i18n.language),
                        })
                      : t("tinyasr.activePack")}
                  </p>
                )}
              </div>
              <div className="flex shrink-0 flex-wrap gap-2">
                {downloading || verifying ? (
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={preview}
                    onClick={async () => {
                      if (!(await cancelDownload(pack.id)))
                        setError(t("tinyasr.cancelFailed"));
                      await loadModels();
                    }}
                  >
                    {t("tinyasr.cancel")}
                  </Button>
                ) : !pack.is_downloaded ? (
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={
                      preview ||
                      queueBusy ||
                      transferInProgress ||
                      rowBusy !== null
                    }
                    onClick={async () => {
                      setRowBusy(pack.id);
                      try {
                        await run(pack);
                      } catch (cause) {
                        setError(String(cause));
                      } finally {
                        setRowBusy(null);
                      }
                    }}
                  >
                    {failed.includes(pack.id) || pack.partial_size > 0
                      ? t("tinyasr.retry")
                      : t("tinyasr.download")}
                  </Button>
                ) : null}
                {allowDelete &&
                  (pack.is_downloaded || pack.partial_size > 0) &&
                  !downloading &&
                  !verifying && (
                    <Button
                      type="button"
                      size="sm"
                      variant="danger-ghost"
                      disabled={
                        preview || inUse || rowBusy !== null || queueBusy
                      }
                      onClick={() => setDeletePrompt(pack.id)}
                    >
                      {t("tinyasr.delete")}
                    </Button>
                  )}
              </div>
            </div>
            {downloading && (
              <progress
                className="mt-2 h-2 w-full accent-logo-primary"
                aria-label={t("tinyasr.downloading", {
                  percent: Math.round(percent),
                })}
                max={100}
                value={progress && progress.total > 0 ? percent : undefined}
              />
            )}
            {deletePrompt === pack.id && !inUse && (
              <div className="mt-3 rounded-md bg-wash p-2 text-xs">
                <p className="mt-0 mb-2">
                  {t("tinyasr.deleteWarning", { languages: shared })}
                </p>
                <div className="flex justify-end gap-2">
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    onClick={() => setDeletePrompt(null)}
                  >
                    {t("tinyasr.cancel")}
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="danger"
                    onClick={async () => {
                      setDeletePrompt(null);
                      setRowBusy(pack.id);
                      try {
                        if (!(await deleteModel(pack.id)))
                          setError(t("tinyasr.deleteFailed"));
                      } catch (cause) {
                        setError(String(cause));
                      } finally {
                        setRowBusy(null);
                      }
                    }}
                  >
                    {t("tinyasr.confirmDelete")}
                  </Button>
                </div>
              </div>
            )}
          </article>
        );
      })}
      {allowDelete &&
        selected.length > 0 &&
        installedLanguages(packs, selected).length !==
          normalizeLanguageChoices(packs, selected).length && (
          <p className="m-0 text-xs text-ink-3">
            {t("tinyasr.downloadBeforeApply")}
          </p>
        )}
    </section>
  );
}
