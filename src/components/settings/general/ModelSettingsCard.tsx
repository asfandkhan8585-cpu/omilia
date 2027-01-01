import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { useModelStore } from "@/stores/modelStore";
import { useSettings } from "@/hooks/useSettings";
import { useLanguageDetector } from "@/hooks/useLanguageDetector";
import {
  distinctDetectorLanguages,
  installedLanguages,
  speechPacks,
} from "@/lib/models/languagePacks";
import { languageName } from "@/lib/constants/languages";

export function ModelSettingsCard() {
  const { t, i18n } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const { models, loadCurrentModel } = useModelStore();
  const detector = useLanguageDetector();
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [confirmDetectorDelete, setConfirmDetectorDelete] = useState(false);
  const choices = installedLanguages(
    speechPacks(models),
    settings?.spoken_languages ?? [],
  );
  const detectable = distinctDetectorLanguages(choices) >= 2;
  const autoReady = detectable && detector.downloaded === true;
  const language = settings?.selected_language ?? "";
  const selectedSupported =
    choices.includes(language) || (language === "auto" && autoReady);
  const setLanguage = async (code: string) => {
    setError("");
    setSaving(true);
    try {
      const result = await commands.changeSelectedLanguageSetting(code);
      if (result.status === "error") throw new Error(result.error);
      await Promise.all([refreshSettings(), loadCurrentModel()]);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setSaving(false);
    }
  };
  const setClean = async (clean: boolean) => {
    setSaving(true);
    setError("");
    try {
      const result =
        await commands.changeFillerWordRemovalEnabledSetting(clean);
      if (result.status === "error") throw new Error(result.error);
      await refreshSettings();
    } catch (cause) {
      setError(String(cause));
    } finally {
      setSaving(false);
    }
  };

  return (
    <SettingsGroup title={t("tinyasr.dictationSettings")}>
      <SettingContainer
        title={t("tinyasr.dictationLanguage")}
        description={t("tinyasr.oneLanguage")}
        descriptionMode="inline"
        grouped
      >
        <select
          aria-label={t("tinyasr.dictationLanguage")}
          className="max-w-52 rounded-md border border-line-strong bg-background px-2 py-1 text-sm"
          disabled={saving || choices.length === 0}
          value={selectedSupported ? language : ""}
          onChange={(event) => void setLanguage(event.target.value)}
        >
          {!selectedSupported && (
            <option value="" disabled>
              {t("tinyasr.pickLanguage")}
            </option>
          )}
          {choices.map((code) => (
            <option key={code} value={code}>
              {languageName(code, i18n.language)}
            </option>
          ))}
          {autoReady && <option value="auto">{t("tinyasr.auto")}</option>}
        </select>
      </SettingContainer>
      <SettingContainer
        title={t("tinyasr.auto")}
        description={t("tinyasr.autoDescription")}
        descriptionMode="inline"
        grouped
      >
        <div className="flex flex-wrap items-center gap-2">
          {detector.downloading ? (
            <>
              <progress
                value={detector.percent}
                max={100}
                aria-label={t("tinyasr.downloading", {
                  percent: detector.percent,
                })}
                className="w-16 accent-logo-primary"
              />
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={detector.cancel}
              >
                {t("tinyasr.cancel")}
              </Button>
            </>
          ) : detector.downloaded ? (
            <>
              <span className="text-xs text-ink-2">
                {t("tinyasr.installed")}
              </span>
              <Button
                type="button"
                size="sm"
                variant="danger-ghost"
                disabled={language === "auto" || saving}
                onClick={() => setConfirmDetectorDelete(true)}
              >
                {t("tinyasr.deleteDetector")}
              </Button>
            </>
          ) : (
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={detector.downloaded === null || !detectable}
              onClick={detector.download}
            >
              {t("tinyasr.downloadDetector")}
            </Button>
          )}
        </div>
      </SettingContainer>
      {detector.downloaded && language === "auto" && (
        <p className="mx-4 my-2 text-xs text-ink-3">
          {t("tinyasr.detectorInUse")}
        </p>
      )}
      {confirmDetectorDelete && detector.downloaded && language !== "auto" && (
        <div className="mx-4 my-2 rounded-md bg-wash p-3 text-xs">
          <p className="mt-0">{t("tinyasr.deleteDetectorWarning")}</p>
          <div className="flex justify-end gap-2">
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => setConfirmDetectorDelete(false)}
            >
              {t("tinyasr.cancel")}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="danger"
              disabled={saving}
              onClick={async () => {
                setSaving(true);
                setError("");
                setConfirmDetectorDelete(false);
                try {
                  if (!(await detector.remove()))
                    setError(t("tinyasr.deleteFailed"));
                } catch (cause) {
                  setError(String(cause));
                } finally {
                  setSaving(false);
                }
              }}
            >
              {t("tinyasr.confirmDeleteDetector")}
            </Button>
          </div>
        </div>
      )}
      {!detectable && (
        <p className="mx-4 my-2 text-xs text-ink-3">
          {t("tinyasr.autoNeedsTwo")}
        </p>
      )}
      <SettingContainer
        title={t("tinyasr.transcriptMode")}
        description={t("tinyasr.modeDescription")}
        descriptionMode="inline"
        grouped
      >
        <div
          role="group"
          aria-label={t("tinyasr.transcriptMode")}
          className="flex gap-1 rounded-lg border border-line bg-wash p-1"
        >
          {[false, true].map((clean) => (
            <Button
              key={String(clean)}
              type="button"
              size="sm"
              disabled={saving || !settings}
              aria-pressed={
                (settings?.filler_word_removal_enabled ?? true) === clean
              }
              variant={
                (settings?.filler_word_removal_enabled ?? true) === clean
                  ? "primary"
                  : "ghost"
              }
              onClick={() => void setClean(clean)}
            >
              {t(clean ? "tinyasr.clean" : "tinyasr.raw")}
            </Button>
          ))}
        </div>
      </SettingContainer>
      {error && (
        <p role="alert" className="mx-4 text-xs text-error">
          {error}
        </p>
      )}
      {!choices.length && (
        <p className="mx-4 text-xs text-ink-3">{t("tinyasr.pickLanguages")}</p>
      )}
    </SettingsGroup>
  );
}
