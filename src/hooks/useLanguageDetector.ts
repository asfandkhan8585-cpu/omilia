import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { commands } from "@/bindings";
import { useModelStore } from "@/stores/modelStore";

/** Download id of the language detector (`LANGUAGE_DETECTOR_ID` in Rust). */
export const LANGUAGE_DETECTOR_ID = "language-detector";

/** The language detector's download state, shared everywhere it's offered. */
export const useLanguageDetector = () => {
  const [downloaded, setDownloaded] = useState<boolean | null>(null);
  const [starting, setStarting] = useState(false);
  const progress = useModelStore(
    (state) => state.downloadProgress[LANGUAGE_DETECTOR_ID],
  );

  const refresh = useCallback(
    () =>
      commands
        .isLanguageDetectorDownloaded()
        .then(setDownloaded)
        .catch(() => setDownloaded(false)),
    [],
  );

  useEffect(() => {
    refresh();
    // A model download can bring the detector along, so any completion
    // may change it.
    const unlisten = [
      listen("model-download-complete", refresh),
      listen("model-deleted", refresh),
    ];
    return () => {
      unlisten.forEach((pending) => pending.then((stop) => stop()));
    };
  }, [refresh]);

  const download = useCallback(async () => {
    setStarting(true);
    try {
      // Failure notices come from the model store's download-failed listener.
      await commands.downloadLanguageDetector();
    } finally {
      setStarting(false);
    }
    await refresh();
  }, [refresh]);

  // Stops at once in the UI; the next download resumes where this one ended.
  const cancel = useCallback(() => {
    setStarting(false);
    return useModelStore.getState().cancelDownload(LANGUAGE_DETECTOR_ID);
  }, []);

  const remove = useCallback(async () => {
    const deleted = await useModelStore
      .getState()
      .deleteModel(LANGUAGE_DETECTOR_ID);
    await refresh();
    return deleted;
  }, [refresh]);

  return {
    downloaded,
    downloading: starting || progress !== undefined,
    percent: Math.round(progress?.percentage ?? 0),
    download,
    cancel,
    remove,
  };
};
