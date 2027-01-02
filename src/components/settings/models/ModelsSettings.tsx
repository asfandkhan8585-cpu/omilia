import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";
import {
  SpeechLanguagePicker,
  SpeechPackDownloads,
  saveSpeechLanguages,
} from "@/components/shared/SpeechPacks";
import {
  normalizeLanguageChoices,
  selectedLanguagesReady,
  speechPacks,
} from "@/lib/models/languagePacks";

interface ModelsSettingsProps {
  onChangeLanguages?: () => void;
}

export function ModelsSettings({ onChangeLanguages }: ModelsSettingsProps) {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const {
    models,
    currentModel,
    loading,
    loadModels,
    error: modelError,
  } = useModelStore();
  const packs = speechPacks(models);
  const [choices, setChoices] = useState<string[]>([]);
  const [edited, setEdited] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const enabled = settings?.spoken_languages ?? [];
  const unavailable = enabled.filter(
    (code) => !packs.some((p) => p.supported_languages.includes(code)),
  );
  const enabledKey = enabled.join("|");
  const packKey = packs.map((p) => p.id).join("|");

  useEffect(() => {
    if (!edited && packKey && settings) {
      setChoices(normalizeLanguageChoices(packs, enabled));
    }
  }, [edited, packKey, enabledKey, settings !== null]);

  const allReady = selectedLanguagesReady(packs, choices);
  const changed =
    choices.length !== enabled.length ||
    choices.some((code) => !enabled.includes(code));

  return (
    <main className="w-full max-w-3xl space-y-4 pb-4">
      <header>
        <h1 className="m-0 text-xl font-semibold">{t("tinyasr.packs")}</h1>
        <p className="my-1 text-sm text-ink-2">{t("tinyasr.explainer")}</p>
      </header>
      {loading ? (
        <p role="status" className="text-sm text-ink-2">
          {t("tinyasr.loading")}
        </p>
      ) : !packs.length ? (
        <div
          role="alert"
          className="space-y-2 rounded-lg border border-line p-3"
        >
          <p className="text-sm">{t("tinyasr.catalogUnavailable")}</p>
          {modelError && (
            <p className="break-words text-xs text-error">{modelError}</p>
          )}
          <Button type="button" variant="outline" onClick={loadModels}>
            {t("tinyasr.retry")}
          </Button>
        </div>
      ) : (
        <>
          {unavailable.length > 0 && (
            <p
              className="rounded-lg bg-wash p-3 text-xs text-ink-2"
              role="status"
            >
              {t("tinyasr.oldLanguages", { languages: unavailable.join(", ") })}
            </p>
          )}
          <SpeechLanguagePicker
            packs={packs}
            selected={choices}
            onChange={(codes) => {
              setChoices(codes);
              setEdited(true);
              setSaved(false);
            }}
            disabled={saving}
          />
          <SpeechPackDownloads
            packs={packs}
            selected={choices}
            enabledLanguages={enabled}
            activeLanguage={settings?.selected_language}
            activePack={currentModel}
            allowDelete
          />
          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-3">
            <div className="min-w-0 flex-1">
              {error && (
                <p role="alert" className="m-0 break-words text-xs text-error">
                  {error}
                </p>
              )}
              {saved && (
                <p role="status" className="m-0 text-xs text-moss">
                  {t("tinyasr.saved")}
                </p>
              )}
              {!allReady && (
                <p className="m-0 text-xs text-ink-3">
                  {t("tinyasr.downloadBeforeApply")}
                </p>
              )}
            </div>
            {onChangeLanguages && (
              <Button
                type="button"
                variant="outline"
                onClick={onChangeLanguages}
              >
                {t("tinyasr.dictationSettings")}
              </Button>
            )}
            <Button
              type="button"
              disabled={
                !settings ||
                saving ||
                !allReady ||
                (!changed && currentModel.startsWith("tinyasr-"))
              }
              onClick={async () => {
                setSaving(true);
                setError("");
                setSaved(false);
                try {
                  await saveSpeechLanguages(choices);
                  setEdited(false);
                  setSaved(true);
                } catch (cause) {
                  setError(String(cause));
                } finally {
                  setSaving(false);
                }
              }}
            >
              {saving ? t("tinyasr.saving") : t("tinyasr.applyLanguages")}
            </Button>
          </div>
        </>
      )}
    </main>
  );
}
