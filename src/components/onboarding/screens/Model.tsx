import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../../ui/Button";
import { OnboardingShell, ScreenHeader } from "../OnboardingShell";
import { useOnboardingStore } from "../onboardingStore";
import { useModelStore } from "@/stores/modelStore";
import {
  selectedLanguagesReady,
  speechPacks,
} from "@/lib/models/languagePacks";
import {
  saveSpeechLanguages,
  SpeechPackDownloads,
} from "@/components/shared/SpeechPacks";

export function Model({
  progress,
  onBack,
  onContinue,
}: {
  progress: { index: number; count: number };
  onBack: () => void;
  onContinue: () => void;
}) {
  const { t } = useTranslation();
  const { languages, preview } = useOnboardingStore();
  const packs = speechPacks(useModelStore((state) => state.models));
  const ready = selectedLanguagesReady(packs, languages);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  return (
    <OnboardingShell
      progress={progress}
      onBack={onBack}
      hint={
        error ? (
          <span role="alert" className="text-error">
            {error}
          </span>
        ) : !ready && !preview ? (
          t("tinyasr.downloadBeforeApply")
        ) : undefined
      }
      primary={
        <Button
          type="button"
          size="lg"
          disabled={saving || (!ready && !preview)}
          onClick={async () => {
            if (preview) {
              onContinue();
              return;
            }
            setSaving(true);
            setError("");
            try {
              await saveSpeechLanguages(languages);
              onContinue();
            } catch (cause) {
              setError(String(cause));
            } finally {
              setSaving(false);
            }
          }}
        >
          {saving ? t("tinyasr.saving") : t("onboarding.shell.continue")}
        </Button>
      }
    >
      <div className="flex h-full min-h-0 flex-col gap-4 px-gutter text-center">
        <ScreenHeader
          title={t("tinyasr.packs")}
          sub={t("tinyasr.downloadIntro")}
        />
        <div className="min-h-0 flex-1 overflow-y-auto text-start">
          <SpeechPackDownloads
            packs={packs}
            selected={languages}
            preview={preview}
          />
        </div>
      </div>
    </OnboardingShell>
  );
}
