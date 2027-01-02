import { test, expect, type Page } from "@playwright/test";

/** Actual React application with a deterministic Tauri IPC fixture.
 * No model files/network, microphone or real desktop insertion are involved.
 */
async function mockSpeechBackend(
  page: Page,
  returning: boolean,
  sameScripts = false,
) {
  await page.addInitScript(
    ({ returning, sameScripts }) => {
      const w = window as any;
      const callbacks = new Map<number, (value: any) => void>();
      const listeners = new Map<string, Set<number>>();
      let sequence = 0;
      const emit = (event: string, payload: any) =>
        listeners
          .get(event)
          ?.forEach((id) => callbacks.get(id)?.({ event, id, payload }));
      const model = (id: string, languages: string[], size_mb: number) => ({
        id,
        name: id,
        description: "",
        filename: id + ".tzf",
        source: {
          kind: "url",
          url: "https://example.invalid/model",
          sha256: null,
        },
        size_mb,
        is_downloaded: returning,
        is_downloading: false,
        partial_size: 0,
        accuracy_score: 0,
        speed_score: 0,
        supports_translation: false,
        is_recommended: false,
        supported_languages: languages,
        supports_language_selection: true,
        is_custom: false,
        supports_streaming: true,
        supports_language_detection: false,
      });
      const english = model("tinyasr-en-ru-uk", ["en", "ru", "uk"], 32);
      const urdu = model(
        "tinyasr-hi-mr-ur",
        sameScripts ? ["hi", "hi-Deva", "mr", "ur"] : ["hi", "mr", "ur"],
        31,
      );
      const models = [english, urdu];
      const settings = {
        onboarding_completed: returning,
        spoken_languages: returning
          ? sameScripts
            ? ["hi", "hi-Deva"]
            : ["en", "hi", "ur"]
          : [],
        selected_model: returning ? (sameScripts ? urdu.id : english.id) : "",
        selected_language: returning ? (sameScripts ? "hi" : "en") : "",
        filler_word_removal_enabled: true,
        bindings: {
          transcribe: {
            id: "transcribe",
            name: "Transcribe",
            description: "Transcribe",
            current_binding: "ctrl+space",
            default_binding: "ctrl+space",
          },
          cancel: {
            id: "cancel",
            name: "Cancel",
            description: "Cancel",
            current_binding: "esc",
            default_binding: "esc",
          },
        },
        shortcut_activation: "hold_or_toggle",
        language_detection: "when_needed",
        audio_feedback: false,
        selected_microphone: "Default",
        selected_output_device: "Default",
        app_language: "en",
        theme: "light",
        show_whats_new_on_update: false,
        update_checks_enabled: false,
        debug_mode: false,
        post_process_enabled: false,
      };
      const downloadRequests: string[] = [];
      const deleteRequests: string[] = [];
      const canceled = new Set<string>();
      let detector = false;
      w.__SPEECH_TEST__ = { downloadRequests, deleteRequests, settings };
      w.__TAURI_OS_PLUGIN_INTERNALS__ = {
        platform: "windows",
        os_type: "windows",
        family: "windows",
        arch: "x86_64",
        version: "11",
        exe_extension: "exe",
        locale: "en-US",
      };
      w.__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: { label: "main" },
          currentWebview: { label: "main", windowLabel: "main" },
        },
        transformCallback(callback: (value: any) => void) {
          const id = ++sequence;
          callbacks.set(id, callback);
          return id;
        },
        unregisterCallback(id: number) {
          callbacks.delete(id);
        },
        convertFileSrc(path: string) {
          return path;
        },
        async invoke(command: string, payload: Record<string, any> = {}) {
          switch (command) {
            case "plugin:event|listen":
              if (!listeners.has(payload.event))
                listeners.set(payload.event, new Set());
              listeners.get(payload.event)!.add(payload.handler);
              return payload.handler;
            case "plugin:event|unlisten":
              listeners
                .get(payload.event)
                ?.delete(payload.eventId ?? payload.id);
              return null;
            case "plugin:event|emit":
              emit(payload.event, payload.payload);
              return null;
            case "get_app_settings":
            case "get_default_settings":
              return structuredClone(settings);
            case "get_available_models":
              return structuredClone(models);
            case "get_current_model":
              return settings.selected_model;
            case "get_windows_microphone_permission_status":
              return {
                supported: true,
                overall_access: "granted",
                device_access: "granted",
                app_access: "granted",
                desktop_app_access: "granted",
              };
            case "get_active_notices":
              return [];
            case "get_available_microphones":
            case "get_available_output_devices":
              return [];
            case "check_custom_sounds":
              return { start: false, stop: false };
            case "plugin:app|version":
              return "1.0.5";
            case "is_update_checks_locked":
              return true;
            case "is_language_detector_downloaded":
              return detector;
            case "download_language_detector":
              detector = true;
              emit("model-download-complete", "language-detector");
              return null;
            case "change_spoken_languages_setting": {
              settings.spoken_languages = [...payload.languages];
              settings.selected_language = settings.spoken_languages.includes(
                settings.selected_language,
              )
                ? settings.selected_language
                : (settings.spoken_languages[0] ?? "");
              settings.selected_model =
                models.find((m) =>
                  m.supported_languages.includes(settings.selected_language),
                )?.id ?? "";
              return null;
            }
            case "change_selected_language_setting":
              settings.selected_language = payload.language;
              settings.selected_model =
                models.find((m) =>
                  m.supported_languages.includes(payload.language),
                )?.id ?? settings.selected_model;
              return null;
            case "change_filler_word_removal_enabled_setting":
              settings.filler_word_removal_enabled = payload.enabled;
              return null;
            case "download_model": {
              const id = payload.modelId;
              const value = models.find((m) => m.id === id);
              if (!value || value.is_downloading || value.is_downloaded)
                throw "invalid duplicate download";
              downloadRequests.push(id);
              canceled.delete(id);
              value.is_downloading = true;
              emit("model-download-progress", {
                model_id: id,
                downloaded: 500,
                total: 1000,
                percentage: 50,
                bytes_per_sec: 100,
              });
              await new Promise((resolve) => setTimeout(resolve, 700));
              if (canceled.has(id)) {
                value.is_downloading = false;
                value.partial_size = 500;
                emit("model-download-cancelled", id);
                throw "cancelled";
              }
              value.is_downloading = false;
              value.is_downloaded = true;
              value.partial_size = 0;
              emit("model-download-complete", id);
              return null;
            }
            case "cancel_download":
              canceled.add(payload.modelId);
              return null;
            case "delete_model": {
              if (payload.modelId === "language-detector") {
                if (settings.selected_language === "auto")
                  throw "detector in use";
                detector = false;
                deleteRequests.push(payload.modelId);
                emit("model-deleted", payload.modelId);
                return null;
              }
              const value = models.find((m) => m.id === payload.modelId);
              if (
                !value ||
                value.supported_languages.some((code) =>
                  settings.spoken_languages.includes(code),
                )
              ) {
                throw "pack in use";
              }
              deleteRequests.push(payload.modelId);
              value.is_downloaded = false;
              emit("model-deleted", payload.modelId);
              return null;
            }
            case "get_secure_input_status":
              return {
                sustained: false,
                degraded_bindings: [],
                uncovered_bindings: [],
                recorder_blocked: false,
              };
            default:
              return null;
          }
        },
      };
      w.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener(event: string, id: number) {
          listeners.get(event)?.delete(id);
        },
      };
    },
    { returning, sameScripts },
  );
  await page.goto("/");
}

test("first launch downloads one shared pack for Hindi and Urdu, then preserves choices", async ({
  page,
}) => {
  await mockSpeechBackend(page, false);
  await expect(
    page.getByRole("heading", { name: "Choose languages for dictation" }),
  ).toBeVisible();
  await page.getByRole("checkbox", { name: /Hindi/ }).check();
  await page.getByRole("checkbox", { name: /Urdu/ }).check();
  await page.getByRole("checkbox", { name: /English/ }).check();
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.locator("[data-pack-id]")).toHaveCount(2);
  await expect(page.getByRole("button", { name: "Continue" })).toBeDisabled();
  await page.getByRole("button", { name: "Download required packs" }).click();
  await expect(page.getByRole("button", { name: "Continue" })).toBeEnabled();
  expect(
    await page.evaluate(() => (window as any).__SPEECH_TEST__.downloadRequests),
  ).toEqual(["tinyasr-en-ru-uk", "tinyasr-hi-mr-ur"]);
  await page.getByRole("button", { name: "Continue" }).click();
  await expect
    .poll(() =>
      page.evaluate(
        () => (window as any).__SPEECH_TEST__.settings.spoken_languages,
      ),
    )
    .toEqual(expect.arrayContaining(["en", "hi", "ur"]));
});

test("cancel and retry do not lose partial pack state", async ({ page }) => {
  await mockSpeechBackend(page, false);
  await page.getByRole("checkbox", { name: /English/ }).check();
  await page.getByRole("button", { name: "Continue" }).click();
  const row = page.locator('[data-pack-id="tinyasr-en-ru-uk"]');
  await row.getByRole("button", { name: "Download", exact: true }).click();
  await expect(row.locator("progress")).toBeVisible();
  await row.getByRole("button", { name: "Cancel" }).click();
  await expect(
    row.getByRole("button", { name: "Retry / resume" }),
  ).toBeEnabled();
  await row.getByRole("button", { name: "Retry / resume" }).click();
  await expect(page.getByRole("button", { name: "Continue" })).toBeEnabled();
  expect(
    await page.evaluate(() => (window as any).__SPEECH_TEST__.downloadRequests),
  ).toEqual(["tinyasr-en-ru-uk", "tinyasr-en-ru-uk"]);
});

test("shared installed pack cannot be deleted before all enabled languages are removed", async ({
  page,
}) => {
  await mockSpeechBackend(page, true);
  await page.getByText("Language packs", { exact: true }).click();
  const row = page.locator('[data-pack-id="tinyasr-hi-mr-ur"]');
  await expect(row.getByRole("button", { name: "Delete pack" })).toBeDisabled();
  await page.getByRole("checkbox", { name: /Hindi/ }).uncheck();
  await page.getByRole("checkbox", { name: /Urdu/ }).uncheck();
  await expect(row.getByRole("button", { name: "Delete pack" })).toBeDisabled();
  await page.getByRole("button", { name: "Apply language selection" }).click();
  await expect(row.getByRole("button", { name: "Delete pack" })).toBeEnabled();
  await row.getByRole("button", { name: "Delete pack" }).click();
  await row.getByRole("button", { name: "Delete this pack" }).click();
  await expect(row).toHaveCount(0);
  expect(
    await page.evaluate(() => (window as any).__SPEECH_TEST__.deleteRequests),
  ).toEqual(["tinyasr-hi-mr-ur"]);
});

test("Raw/Clean and optional auto-detect follow actual backend state", async ({
  page,
}) => {
  await mockSpeechBackend(page, true);
  const language = page.getByRole("combobox", { name: "Dictation language" });
  await expect(language).toBeVisible();
  await expect(
    language.getByRole("option", { name: "Auto-detect" }),
  ).toHaveCount(0);
  await page.getByRole("button", { name: /Download detector/ }).click();
  await expect(
    language.getByRole("option", { name: "Auto-detect" }),
  ).toHaveCount(1);
  await language.selectOption("auto");
  await expect(language).toHaveValue("auto");
  await page.getByRole("button", { name: "Raw", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Raw", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "Clean", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "Clean", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  expect(
    await page.evaluate(
      () =>
        (window as any).__SPEECH_TEST__.settings.filler_word_removal_enabled,
    ),
  ).toBe(true);
});

test("script variants sharing one classifier do not offer auto-detection", async ({
  page,
}) => {
  await mockSpeechBackend(page, true, true);
  const language = page.getByRole("combobox", { name: "Dictation language" });
  await expect(language).toBeVisible();
  await expect(
    language.getByRole("option", { name: "Auto-detect" }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: /Download detector/ }),
  ).toBeDisabled();
});

test("720px Windows-size pack setup has no horizontal page overflow", async ({
  page,
}) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await mockSpeechBackend(page, false);
  await page.getByRole("checkbox", { name: /Hindi/ }).check();
  await page.getByRole("checkbox", { name: /Urdu/ }).check();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(720);
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(
    page.getByRole("button", { name: "Download required packs" }),
  ).toBeVisible();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(720);
});

test("optional detector deletion requires manual language selection", async ({
  page,
}) => {
  await mockSpeechBackend(page, true);
  const language = page.getByRole("combobox", { name: "Dictation language" });
  await page.getByRole("button", { name: /Download detector/ }).click();
  await language.selectOption("auto");
  await expect(
    page.getByRole("button", { name: "Delete detector" }),
  ).toBeDisabled();
  await language.selectOption("en");
  await page.getByRole("button", { name: "Delete detector" }).click();
  await page.getByRole("button", { name: "Delete language detector" }).click();
  await expect(
    page.getByRole("button", { name: /Download detector/ }),
  ).toBeEnabled();
  await expect(
    language.getByRole("option", { name: "Auto-detect" }),
  ).toHaveCount(0);
});
