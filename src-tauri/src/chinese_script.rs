//! Locale/script hints kept for existing settings and tray localization.
//! TinyASR recognizes an explicit script variant; no transcription rewriting.

use crate::settings::ChineseScript;

/// The script a locale writes Chinese in, or `None` for non-Chinese locales.
///
/// `zh` is Simplified unless tagged Hant or regioned to Taiwan, Hong Kong or
/// Macau; Cantonese (`yue`) is Traditional unless tagged Hans. Traditional
/// takes Hong Kong's forms for Hong Kong, Macau and Cantonese, else Taiwan's.
pub fn chinese_script_for_locale(locale: &str) -> Option<ChineseScript> {
    let normalized = locale.to_lowercase().replace('_', "-");
    let subtags: Vec<_> = normalized.split('-').collect();
    let has = |subtag: &str| subtags.contains(&subtag);
    let hong_kong = has("hk") || has("mo");

    let script = match subtags.first().copied() {
        Some("zh") if has("hans") => ChineseScript::Simplified,
        Some("zh") if hong_kong => ChineseScript::TraditionalHk,
        Some("zh") if has("hant") || has("tw") => ChineseScript::TraditionalTw,
        Some("zh") => ChineseScript::Simplified,
        Some("yue") if has("hans") => ChineseScript::Simplified,
        Some("yue") if has("tw") => ChineseScript::TraditionalTw,
        Some("yue") => ChineseScript::TraditionalHk,
        _ => return None,
    };
    Some(script)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_locale_hints_without_rewriting_text() {
        assert_eq!(
            chinese_script_for_locale("zh-Hant-TW"),
            Some(ChineseScript::TraditionalTw)
        );
        assert_eq!(
            chinese_script_for_locale("yue-HK"),
            Some(ChineseScript::TraditionalHk)
        );
        assert_eq!(
            chinese_script_for_locale("zh-Hans"),
            Some(ChineseScript::Simplified)
        );
        assert_eq!(chinese_script_for_locale("en-PK"), None);
    }
}
