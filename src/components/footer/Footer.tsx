import React, { useState, useEffect } from "react";
import { getVersion } from "@tauri-apps/api/app";

import { useTranslation } from "react-i18next";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";
import {
  distinctDetectorLanguages,
  installedLanguages,
  speechPacks,
} from "@/lib/models/languagePacks";
import { languageName } from "@/lib/constants/languages";
import UpdateChecker from "../update-checker";
import NoticeChip from "./NoticeChip";
import TranscriptionStatus from "./TranscriptionStatus";

interface FooterProps {
  onShowHistory: () => void;
  onChangeLanguages: () => void;
}

const Footer: React.FC<FooterProps> = ({
  onShowHistory,
  onChangeLanguages,
}) => {
  const { t, i18n } = useTranslation();
  const { settings } = useSettings();
  const models = useModelStore((state) => state.models);
  const languages = installedLanguages(
    speechPacks(models),
    settings?.spoken_languages ?? [],
  );
  const selected = settings?.selected_language;
  const label =
    selected === "auto" &&
    distinctDetectorLanguages(languages) >= 2 &&
    models.some((model) => model.supports_language_detection)
      ? t("tinyasr.auto")
      : selected && languages.includes(selected)
        ? languageName(selected, i18n.language)
        : t("tinyasr.pickLanguage");
  const [version, setVersion] = useState("");

  useEffect(() => {
    const fetchVersion = async () => {
      try {
        const appVersion = await getVersion();
        setVersion(appVersion);
      } catch (error) {
        console.error("Failed to get app version:", error);
        setVersion("0.1.2");
      }
    };

    fetchVersion();
  }, []);

  return (
    <div className="w-full border-t border-line pt-3">
      <div className="flex justify-between items-center text-xs px-4 pb-3 text-ink-2">
        <div className="flex items-center gap-4">
          <button
            type="button"
            className="flex min-w-0 cursor-pointer items-center gap-2 rounded-md px-2 py-1 hover:bg-wash focus-visible:ring-1 focus-visible:ring-logo-primary"
            onClick={onChangeLanguages}
            aria-label={t("tinyasr.dictationLanguage")}
          >
            <span className="max-w-28 truncate">{label}</span>
          </button>
          <TranscriptionStatus onShowHistory={onShowHistory} />
        </div>

        <div className="flex items-center gap-3">
          {/* Update Status */}
          <div className="flex items-center gap-1">
            <UpdateChecker />
            <span>•</span>
            {/* eslint-disable-next-line i18next/no-literal-string */}
            <span>v{version}</span>
          </div>
          <NoticeChip />
        </div>
      </div>
    </div>
  );
};

export default Footer;
