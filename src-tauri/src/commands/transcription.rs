use crate::language_detection::LanguageStatus;
use crate::managers::model::ModelManager;
use crate::managers::transcription::TranscriptionManager;
use crate::settings::{get_settings, write_settings, ModelUnloadTimeout};
use serde::Serialize;
use specta::Type;
use std::sync::Arc;
use tauri::{AppHandle, State};

#[derive(Serialize, Type)]
pub struct ModelLoadStatus {
    is_loaded: bool,
    current_model: Option<String>,
}

#[tauri::command]
#[specta::specta]
pub fn set_model_unload_timeout(app: AppHandle, timeout: ModelUnloadTimeout) {
    let mut settings = get_settings(&app);
    settings.model_unload_timeout = timeout;
    write_settings(&app, settings);
}

/// The language transcription on `model_id` will use, for the picker.
#[tauri::command]
#[specta::specta]
pub fn get_language_status(
    app: AppHandle,
    model_manager: State<Arc<ModelManager>>,
    model_id: String,
) -> LanguageStatus {
    let _ = model_id;
    use crate::catalog::language_identity;
    use crate::language_detection::policy::AutoUnavailableReason;
    let settings = get_settings(&app);
    let installed: Vec<String> = model_manager
        .installed_languages()
        .into_iter()
        .map(|code| language_identity(&code))
        .collect();
    let mut enabled = Vec::new();
    for code in settings
        .spoken_languages
        .iter()
        .map(|code| language_identity(code))
    {
        if installed.contains(&code) && !enabled.contains(&code) {
            enabled.push(code);
        }
    }
    let requested = language_identity(&settings.selected_language);
    if requested != "auto" && enabled.contains(&requested) {
        return LanguageStatus::Selected {
            language: requested,
        };
    }
    let Some(fallback) = enabled.first().cloned() else {
        return LanguageStatus::AutoUnavailable {
            language: String::new(),
            reason: AutoUnavailableReason::NoMatch,
        };
    };
    let distinct = crate::catalog::distinct_lid_language_count(enabled.iter().map(String::as_str));
    if distinct < 2 {
        return LanguageStatus::AutoUnavailable {
            language: fallback,
            reason: AutoUnavailableReason::OneLanguage,
        };
    }
    if model_manager.language_detector_path().is_none() {
        return LanguageStatus::DetectorMissing { fallback };
    }
    LanguageStatus::Auto
}

#[tauri::command]
#[specta::specta]
pub fn get_model_load_status(
    transcription_manager: State<Arc<TranscriptionManager>>,
) -> Result<ModelLoadStatus, String> {
    Ok(ModelLoadStatus {
        is_loaded: transcription_manager.is_model_loaded(),
        current_model: transcription_manager.get_current_model(),
    })
}

#[tauri::command]
#[specta::specta]
pub fn unload_model_manually(
    transcription_manager: State<Arc<TranscriptionManager>>,
) -> Result<(), String> {
    transcription_manager.ensure_model_unlocked()?;
    transcription_manager.request_unload();
    Ok(())
}
