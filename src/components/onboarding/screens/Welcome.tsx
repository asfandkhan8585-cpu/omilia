import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../ui/Button";
import { Mascot } from "../../shared/Mascot";
import OmiliaWordmark from "../../icons/OmiliaWordmark";
import { OnboardingShell, ScreenHeader } from "../OnboardingShell";
import { AppLanguageMenu } from "../AppLanguageMenu";
import { useOnboardingStore } from "../onboardingStore";
import { getSupportedLanguage } from "@/i18n";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";
import { SpeechLanguagePicker } from "@/components/shared/SpeechPacks";
import {
  normalizeLanguageChoices,
  speechPacks,
} from "@/lib/models/languagePacks";

let waved = false;

export function Welcome({
  progress,
  onContinue,
}: {
  progress: { index: number; count: number };
  onContinue: () => void;
}) {
  const { t, i18n } = useTranslation();
  const { updateSetting } = useSettings();
  const { languages, preview, set } = useOnboardingStore();
  const { models, loadModels, loading } = useModelStore();
  const packs = speechPacks(models);
  const packKey = packs.map((p) => p.id).join("|");
  const [wave] = useState(() => !waved);
  useEffect(() => {
    waved = true;
  }, []);
  useEffect(() => {
    if (!packKey) return;
    const supported = normalizeLanguageChoices(packs, languages);
    if (supported.join("|") !== languages.join("|"))
      set({ languages: supported });
  }, [packKey]);
  const selected = normalizeLanguageChoices(packs, languages);
  const uiLanguage = getSupportedLanguage(i18n.language) || "en";
  return (
    <OnboardingShell
      progress={progress}
      pill={
        <AppLanguageMenu
          value={uiLanguage}
          onChange={(code) => {
            void i18n.changeLanguage(code);
            if (!preview) void updateSetting("app_language", code);
          }}
        />
      }
      hint={selected.length === 0 ? t("tinyasr.pickLanguages") : undefined}
      primary={
        <Button
          type="button"
          variant="primary"
          size="lg"
          disabled={!preview && selected.length === 0}
          onClick={onContinue}
        >
          {t("onboarding.shell.continue")}
        </Button>
      }
    >
      <div className="flex h-full min-h-0 flex-col items-center px-gutter pt-[6px] pb-[4px] text-center">
        <div className="mb-[10px] inline-flex items-end gap-2">
          <Mascot size={54} animation={wave ? "wave" : null} />
          <OmiliaWordmark width={112} className="mb-[4px] block" />
        </div>
        <ScreenHeader
          title={t("tinyasr.spokenLanguages")}
          sub={t("tinyasr.explainer")}
        />
        <div className="mt-4 min-h-0 w-full flex-1 overflow-y-auto text-start">
          {loading ? (
            <p role="status">{t("tinyasr.loading")}</p>
          ) : !packs.length ? (
            <div role="alert" className="space-y-2 text-center">
              <p>{t("tinyasr.catalogUnavailable")}</p>
              {!preview && (
                <Button type="button" variant="outline" onClick={loadModels}>
                  {t("tinyasr.retry")}
                </Button>
              )}
            </div>
          ) : (
            <SpeechLanguagePicker
              packs={packs}
              selected={selected}
              onChange={(codes) => set({ languages: codes })}
            />
          )}
        </div>
      </div>
    </OnboardingShell>
  );
}
