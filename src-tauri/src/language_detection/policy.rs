//! Wire-facing language status for the TinyASR language picker.
use serde::Serialize;
use specta::Type;

/// What the language picker shows: the language a transcription will run in,
/// or Auto when it's decided per transcription. Derived from [`plan`], so it
/// can't disagree with what transcription does.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LanguageStatus {
    /// The language they picked.
    Selected { language: String },
    /// Decided per transcription: the model's own detection, or Omilia's.
    Auto,
    /// Auto needs Omilia's detector, which isn't downloaded; `fallback` (the
    /// first preferred language) is used until it is.
    DetectorMissing { fallback: String },
    /// Auto can't work here; `language` is used instead.
    AutoUnavailable {
        language: String,
        reason: AutoUnavailableReason,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AutoUnavailableReason {
    /// Only one of their languages (or only one at all) fits the model.
    OneLanguage,
    /// The detector can't identify these spoken languages.
    #[allow(dead_code)] // keep the established status wire variant for future manifest gaps
    Undetectable { languages: Vec<String> },
    /// None of their languages fit the model.
    NoMatch,
}
