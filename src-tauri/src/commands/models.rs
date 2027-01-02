use crate::managers::audio::AudioRecordingManager;
use crate::managers::model::{ModelInfo, ModelManager, RetiredModel, LANGUAGE_DETECTOR_ID};
use crate::managers::transcription::{ModelStateEvent, TranscriptionManager};
use crate::notices::{self, NoticeSource};
use crate::settings::{get_settings, write_settings, ModelUnloadTimeout};
use log::error;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
#[specta::specta]
pub async fn get_available_models(
    model_manager: State<'_, Arc<ModelManager>>,
) -> Result<Vec<ModelInfo>, String> {
    Ok(model_manager.get_available_models())
}

#[tauri::command]
#[specta::specta]
pub async fn get_model_info(
    model_manager: State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<Option<ModelInfo>, String> {
    Ok(model_manager.get_model_info(&model_id))
}

/// Re-scan local sources (custom models dir + shared HF cache) for models added
/// since launch
#[tauri::command]
#[specta::specta]
pub async fn rescan_local_models(
    model_manager: State<'_, Arc<ModelManager>>,
) -> Result<(), String> {
    let mm = model_manager.inner().clone();
    tokio::task::spawn_blocking(move || mm.rescan_local_models())
        .await
        .map_err(|e| format!("rescan task panicked: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn download_model(
    app_handle: AppHandle,
    model_manager: State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<(), String> {
    let result = model_manager
        .download_model(&model_id)
        .await
        .map_err(|e| e.to_string());

    if let Err(ref error) = result {
        // Log as well as emit: failed downloads have historically been
        // undiagnosable because logs showed nothing (#1579).
        error!("Model download failed for {}: {}", model_id, error);
        let _ = app_handle.emit(
            "model-download-failed",
            serde_json::json!({ "model_id": &model_id, "error": error }),
        );
    }

    result
}

/// Whether the language detector is on disk.
#[tauri::command]
#[specta::specta]
pub fn is_language_detector_downloaded(model_manager: State<'_, Arc<ModelManager>>) -> bool {
    model_manager.language_detector_path().is_some()
}

/// Download the language detector on its own. Progress, completion,
/// cancellation and failure use the model download events under
/// `LANGUAGE_DETECTOR_ID`.
#[tauri::command]
#[specta::specta]
pub async fn download_language_detector(
    app_handle: AppHandle,
    model_manager: State<'_, Arc<ModelManager>>,
) -> Result<(), String> {
    let result = model_manager
        .download_language_detector()
        .await
        .map_err(|e| e.to_string());
    if let Err(ref error) = result {
        error!("Language detector download failed: {}", error);
        let _ = app_handle.emit(
            "model-download-failed",
            serde_json::json!({ "model_id": LANGUAGE_DETECTOR_ID, "error": error }),
        );
    }
    result
}

#[tauri::command]
#[specta::specta]
pub fn get_retired_models(model_manager: State<'_, Arc<ModelManager>>) -> Vec<RetiredModel> {
    model_manager.get_retired_models()
}

#[tauri::command]
#[specta::specta]
pub async fn delete_retired_model(
    model_manager: State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<(), String> {
    model_manager.delete_retired_model(&model_id).map_err(|e| {
        error!("Retired model delete failed for {}: {}", model_id, e);
        e.to_string()
    })
}

/// Audio capture can exist without a live streaming session (Auto or a
/// deferred engine load); finishing/cleanup can outlive the capture buffer.
/// Do not use the streaming flag by itself as the dictation lock.
fn dictation_change_allowed(
    capturing: bool,
    delivering: bool,
    streaming: bool,
) -> Result<(), String> {
    if capturing || delivering || streaming {
        Err("Finish the current dictation before changing language packs".into())
    } else {
        Ok(())
    }
}

fn ensure_dictation_idle(app: &AppHandle, tm: &TranscriptionManager) -> Result<(), String> {
    tm.ensure_model_unlocked()?;
    dictation_change_allowed(
        app.try_state::<Arc<AudioRecordingManager>>()
            .is_some_and(|a| a.is_recording()),
        crate::tray::dictation_in_progress(app),
        tm.is_streaming(),
    )
}

/// In a desktop invocation hold the coordinator's idle reservation across
/// validation, load and persistence/deletion. Headless tests or CLI contexts
/// may lack the coordinator; the manager/audio checks remain the backstop.
fn reserve_dictation_idle(
    app: &AppHandle,
) -> Result<Option<crate::transcription_coordinator::ModelChangeGuard>, String> {
    app.try_state::<crate::TranscriptionCoordinator>()
        .map(|coordinator| {
            coordinator.try_idle_model_change().ok_or_else(|| {
                "Finish the current dictation or language pack change first".to_string()
            })
        })
        .transpose()
}

#[tauri::command]
#[specta::specta]
pub async fn delete_model(
    app_handle: AppHandle,
    model_manager: State<'_, Arc<ModelManager>>,
    transcription_manager: State<'_, Arc<TranscriptionManager>>,
    model_id: String,
) -> Result<(), String> {
    // Reject invalidating a shared or selected language before changing
    // anything. A file job or live model switch may be using its weights.
    ensure_dictation_idle(&app_handle, &transcription_manager)?;
    let _coordinator_guard = reserve_dictation_idle(&app_handle)?;
    let _deletion_guard = transcription_manager
        .try_start_loading()
        .ok_or_else(|| "A language pack is already loading".to_string())?;
    ensure_dictation_idle(&app_handle, &transcription_manager)?;
    model_manager
        .can_delete_model(&model_id)
        .map_err(|e| e.to_string())?;
    if transcription_manager.get_current_model().as_deref() == Some(model_id.as_str()) {
        let tm = Arc::clone(&transcription_manager);
        tauri::async_runtime::spawn_blocking(move || tm.unload_model())
            .await
            .map_err(|e| format!("Failed to unload model: {e}"))?
            .map_err(|e| format!("Failed to unload model: {e}"))?;
    }

    ensure_dictation_idle(&app_handle, &transcription_manager)?;
    model_manager.delete_model(&model_id).map_err(|e| {
        // The UI only shows a generic failure message, so the cause has to be logged.
        error!("Model delete failed for {}: {}", model_id, e);
        e.to_string()
    })
}

/// Select an exact installed TinyASR language, resolved through its pinned
/// manifest. Auto is app-level language detection only, never an ASR code.
pub fn switch_active_language(app: &AppHandle, language: &str) -> Result<(), String> {
    let mm = app.state::<Arc<ModelManager>>();
    let settings = get_settings(app);
    let (pack, exact) = if language == "auto" {
        if mm.language_detector_path().is_none() {
            return Err("Download automatic language detection first".into());
        }
        let candidates = settings
            .spoken_languages
            .iter()
            .filter_map(|code| mm.resolve_language(code))
            .filter(|(id, _)| mm.get_model_info(id).is_some_and(|m| m.is_downloaded))
            .collect::<Vec<_>>();
        if crate::catalog::distinct_lid_language_count(
            candidates.iter().map(|(_, code)| code.as_str()),
        ) < 2
        {
            return Err("Enable and install at least two distinct spoken languages for automatic detection (script variants are not separate languages)".into());
        }
        let chosen = candidates
            .iter()
            .find(|(id, _)| *id == settings.selected_model)
            .or_else(|| candidates.first())
            .ok_or_else(|| "Enable and install at least one spoken language first".to_string())?;
        (chosen.0.clone(), "auto".to_string())
    } else {
        let chosen = mm
            .resolve_language(language)
            .ok_or_else(|| format!("TinyASR does not offer language: {language}"))?;
        if !settings
            .spoken_languages
            .iter()
            .any(|code| mm.resolve_language(code).as_ref() == Some(&chosen))
        {
            return Err("Enable this spoken language before selecting it".into());
        }
        chosen
    };
    switch_selection(app, &pack, &exact, None)
}

/// The old pack-selection command remains for compatibility. Resolve its
/// active language to one of the pack's actual codes, preferring user choices.
pub fn switch_active_model(app: &AppHandle, model_id: &str) -> Result<(), String> {
    let mm = app.state::<Arc<ModelManager>>();
    mm.get_model_info(model_id)
        .ok_or_else(|| format!("Unknown TinyASR pack: {model_id}"))?;
    let settings = get_settings(app);
    let choices = settings
        .spoken_languages
        .iter()
        .filter_map(|lang| mm.resolve_language(lang))
        .filter(|(id, _)| id == model_id)
        .map(|(_, lang)| lang)
        .collect::<Vec<_>>();
    let selected = mm
        .resolve_language(&settings.selected_language)
        .map(|(_, exact)| exact);
    let language = selected
        .as_ref()
        .filter(|code| choices.contains(code))
        .cloned()
        .or_else(|| choices.first().cloned())
        .ok_or_else(|| "Enable a spoken language from this pack before selecting it".to_string())?;
    switch_selection(app, model_id, &language, None)
}

/// Commit all configured languages and their active selection together. Only
/// explicitly selected, fully downloaded languages join the automatic-detection
/// candidate set. This reuses the existing settings command (no new IPC).
pub fn configure_speech_languages(app: &AppHandle, languages: Vec<String>) -> Result<(), String> {
    let mm = app.state::<Arc<ModelManager>>();
    let mut choices = Vec::<(String, String)>::new();
    for language in languages {
        let (pack, exact) = mm
            .resolve_language(&language)
            .ok_or_else(|| format!("TinyASR does not offer language: {language}"))?;
        if !mm.get_model_info(&pack).is_some_and(|p| p.is_downloaded) {
            return Err(format!("Download the language pack for {exact} first"));
        }
        if !choices.iter().any(|(_, code)| *code == exact) {
            choices.push((pack, exact));
        }
    }
    let settings = get_settings(app);
    let first = choices
        .first()
        .ok_or_else(|| "Enable at least one spoken language".to_string())?;
    let (pack, active) = if settings.selected_language == "auto"
        && crate::catalog::distinct_lid_language_count(
            choices.iter().map(|(_, code)| code.as_str()),
        ) >= 2
        && mm.language_detector_path().is_some()
    {
        let fallback = choices
            .iter()
            .find(|(id, _)| *id == settings.selected_model)
            .unwrap_or(first);
        (fallback.0.clone(), "auto".into())
    } else {
        let selected = mm.resolve_language(&settings.selected_language);
        selected
            .as_ref()
            .filter(|choice| choices.contains(choice))
            .unwrap_or(first)
            .clone()
    };
    switch_selection(
        app,
        &pack,
        &active,
        Some(choices.into_iter().map(|(_, code)| code).collect()),
    )
}

/// Change pack and language together. On load failure restore both settings,
/// so a failed switch cannot silently send a different language to the engine.
fn switch_selection(
    app: &AppHandle,
    model_id: &str,
    language: &str,
    spoken: Option<Vec<String>>,
) -> Result<(), String> {
    let mm = app.state::<Arc<ModelManager>>();
    let tm = app.state::<Arc<TranscriptionManager>>();
    ensure_dictation_idle(app, &tm)?;
    let _coordinator_guard = reserve_dictation_idle(app)?;
    let _loading_guard = tm
        .try_start_loading()
        .ok_or_else(|| "A language pack is already loading".to_string())?;
    let info = mm
        .get_model_info(model_id)
        .ok_or_else(|| format!("Unknown TinyASR pack: {model_id}"))?;
    mm.get_model_path(model_id).map_err(|e| e.to_string())?;
    ensure_dictation_idle(app, &tm)?;
    let mut settings = get_settings(app);
    let old_model = settings.selected_model.clone();
    let old_language = settings.selected_language.clone();
    let old_spoken = settings.spoken_languages.clone();
    let unload_timeout = settings.model_unload_timeout;
    settings.selected_model = model_id.to_string();
    settings.selected_language = language.to_string();
    if let Some(languages) = spoken {
        settings.spoken_languages = languages;
    }
    write_settings(app, settings);

    if unload_timeout != ModelUnloadTimeout::Immediately
        && tm.get_current_model().as_deref() != Some(model_id)
    {
        if let Err(e) = tm.load_model(model_id) {
            notices::raise(app, tm.model_load_notice(model_id, &e, NoticeSource::Model));
            let mut settings = get_settings(app);
            settings.selected_model = old_model;
            settings.selected_language = old_language;
            settings.spoken_languages = old_spoken;
            write_settings(app, settings);
            return Err(e.to_string());
        }
    } else {
        let _ = app.emit(
            "model-state-changed",
            ModelStateEvent {
                event_type: "selection_changed".into(),
                model_id: Some(model_id.into()),
                model_name: Some(info.name),
                error: None,
            },
        );
    }
    let _ = app.emit(
        "settings-changed",
        serde_json::json!({
            "setting": "selected_language", "value": language
        }),
    );
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_active_model(
    app_handle: AppHandle,
    _model_manager: State<'_, Arc<ModelManager>>,
    _transcription_manager: State<'_, Arc<TranscriptionManager>>,
    model_id: String,
) -> Result<(), String> {
    switch_active_model(&app_handle, &model_id)
}

#[tauri::command]
#[specta::specta]
pub async fn get_current_model(app_handle: AppHandle) -> Result<String, String> {
    let settings = get_settings(&app_handle);
    Ok(settings.selected_model)
}

#[tauri::command]
#[specta::specta]
pub async fn get_transcription_model_status(
    transcription_manager: State<'_, Arc<TranscriptionManager>>,
) -> Result<Option<String>, String> {
    Ok(transcription_manager.get_current_model())
}

#[tauri::command]
#[specta::specta]
pub async fn is_model_loading(
    transcription_manager: State<'_, Arc<TranscriptionManager>>,
) -> Result<bool, String> {
    // Check if transcription manager has a loaded model
    let current_model = transcription_manager.get_current_model();
    Ok(current_model.is_none())
}

#[tauri::command]
#[specta::specta]
pub async fn cancel_download(
    model_manager: State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<(), String> {
    model_manager
        .cancel_download(&model_id)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::dictation_change_allowed;

    #[test]
    fn auto_capture_and_finishing_protect_packs_even_without_live_stream() {
        assert!(dictation_change_allowed(true, false, false).is_err());
        assert!(dictation_change_allowed(false, true, false).is_err());
        assert!(dictation_change_allowed(false, false, true).is_err());
        assert!(dictation_change_allowed(false, false, false).is_ok());
    }
}
