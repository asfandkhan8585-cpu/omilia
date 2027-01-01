//! English display names for transcription language codes, for the tray menu.
//!
//! The settings window names languages with `Intl.DisplayNames` in the UI
//! language; the tray has no `Intl`, so it uses ISO 639 English names.

use isolang::Language;

/// Names people use that differ from ISO 639's ("Modern Greek", "Pushto").
const OVERRIDES: &[(&str, &str)] = &[
    ("el", "Greek"),
    ("ht", "Haitian Creole"),
    ("no", "Norwegian"),
    ("pa", "Punjabi"),
    ("ps", "Pashto"),
    ("yue", "Cantonese"),
];

/// A language's English name, from any code a model or setting uses
/// (`en-US`, `jw`). Falls back to the code itself.
pub fn language_name(code: &str) -> String {
    let identity = crate::catalog::language_identity(code);
    let base = identity.split('-').next().unwrap_or(&identity);
    let name = if let Some((_, name)) = OVERRIDES.iter().find(|(c, _)| *c == base) {
        (*name).to_string()
    } else {
        let language = match base.len() {
            2 => Language::from_639_1(base),
            3 => Language::from_639_3(base),
            _ => None,
        };
        language
            .map(|l| l.to_name().to_string())
            .unwrap_or_else(|| base.to_string())
    };
    if let Some((_, variant)) = identity.split_once('-') {
        format!("{name} ({variant})")
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::language_name;

    #[test]
    fn names_codes_however_spelled() {
        assert_eq!(language_name("en-US"), "English");
        assert_eq!(language_name("zh"), "Chinese (Hans)");
        assert_eq!(language_name("no"), "Norwegian (Bokmål)");
        assert_eq!(language_name("yue"), "Cantonese");
        assert_eq!(language_name("jw"), "Javanese");
        assert_eq!(language_name("xx"), "xx");
    }
}
