//! TinyASR's public versioned manifest, pinned together with the Hub LFS digest
//! and byte count of each compressed runtime asset. Never infer offered
//! languages from filenames: some filenames contain training-only languages.
use once_cell::sync::Lazy;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Deserialize)]
pub struct Pack {
    pub id: String,
    pub languages: Vec<String>,
    pub filename: String,
    pub version: u32,
    pub size_bytes: u64,
    pub sha256: String,
}

impl Pack {
    pub fn is_asr(&self) -> bool {
        self.filename.ends_with(".tzf.gz")
    }
    pub fn unpacked_filename(&self) -> &str {
        self.filename
            .strip_suffix(".gz")
            .expect("pinned gzip filename")
    }
    pub fn url(&self) -> String {
        format!(
            "https://huggingface.co/TelegramMessenger/TinyASR/resolve/{}/models/{}",
            MANIFEST.revision, self.filename
        )
    }
}

#[derive(Debug, Deserialize)]
struct Manifest {
    revision: String,
    packs: Vec<Pack>,
    /// Actual classifier labels parsed from the same pinned tinylid.bin.gz.
    tinylid_labels: Vec<String>,
}

static MANIFEST: Lazy<Manifest> =
    Lazy::new(|| serde_json::from_str(include_str!("catalog.json")).expect("valid pinned catalog"));

fn normalized(code: &str) -> String {
    code.trim().replace('_', "-").to_ascii_lowercase()
}

fn resolve_entries(packs: &[Pack], version: u32) -> HashMap<String, &Pack> {
    let mut best: HashMap<String, &Pack> = HashMap::new();
    for pack in packs.iter().filter(|p| p.version <= version) {
        for language in &pack.languages {
            let key = normalized(language);
            if best.get(&key).is_none_or(|old| old.version < pack.version) {
                best.insert(key, pack);
            }
        }
    }
    best
}

static RESOLVED: Lazy<HashMap<String, &'static Pack>> =
    Lazy::new(|| resolve_entries(&MANIFEST.packs, tinyasr::version()));

/// Preserve original manifest order for variant defaults and visible pack order.
pub fn offered_packs() -> impl Iterator<Item = &'static Pack> {
    MANIFEST.packs.iter().filter(|p| {
        p.is_asr()
            && p.languages.iter().any(|code| {
                RESOLVED
                    .get(&normalized(code))
                    .is_some_and(|best| best.id == p.id)
            })
    })
}

pub fn offered_codes(pack: &Pack) -> Vec<String> {
    pack.languages
        .iter()
        .filter(|code| {
            RESOLVED
                .get(&normalized(code))
                .is_some_and(|best| best.id == pack.id)
        })
        .cloned()
        .collect()
}

pub fn pack_by_id(id: &str) -> Option<&'static Pack> {
    offered_packs().find(|p| p.id == id)
}

pub fn helper(code: &str) -> Option<&'static Pack> {
    RESOLVED.get(code).copied().filter(|p| !p.is_asr())
}

/// Exact tags win (including scripts and dialects). Convert common legacy tags
/// and otherwise use the manifest's first variant for a bare language intent.
pub fn resolve_language(code: &str) -> Option<(&'static Pack, String)> {
    let key = normalized(code);
    if let Some(pack) = RESOLVED.get(&key).filter(|p| p.is_asr()) {
        let exact = pack.languages.iter().find(|c| normalized(c) == key)?;
        return Some((pack, exact.clone()));
    }
    let alias = match key.as_str() {
        "nb" => "no-bokmål",
        "nn" => "no-nynorsk",
        "zh-tw" | "zh-hk" | "zh-mo" => "zh-hant",
        "zh-cn" | "zh-sg" => "zh-hans",
        "iw" => "he",
        "no-nb" => "no-bokmål",
        "no-nn" => "no-nynorsk",
        x if x.starts_with("nb-") => "no-bokmål",
        x if x.starts_with("nn-") => "no-nynorsk",
        x if x.starts_with("zh-hant-") => "zh-hant",
        x if x.starts_with("zh-hans-") => "zh-hans",
        x if x.starts_with("sr-latn-") => "sr-latn",
        x => x,
    };
    if let Some(pack) = RESOLVED.get(alias).filter(|p| p.is_asr()) {
        let exact = pack.languages.iter().find(|c| normalized(c) == alias)?;
        return Some((pack, exact.clone()));
    }
    let base = alias.split('-').next()?;
    for pack in offered_packs() {
        for language in offered_codes(pack) {
            if normalized(&language).split('-').next() == Some(base) {
                return Some((pack, language));
            }
        }
    }
    None
}

pub(crate) fn language_identity(language: &str) -> String {
    resolve_language(language)
        .map(|(_, code)| code)
        .unwrap_or_else(
            || match normalized(language).split('-').next().unwrap_or_default() {
                "tl" => "fil".to_string(),
                "jw" => "jv".to_string(),
                other => other.to_string(),
            },
        )
}

pub fn offers_language(identity: &str) -> bool {
    resolve_language(identity).is_some()
}

/// The actual classifier class for one offered ASR code. Exact classifier
/// labels win (notably the two Kurdish languages); unobservable scripts and
/// regional spelling variants fall back to their shared base class.
pub fn lid_identity(code: &str) -> Option<&'static str> {
    let (_, variant) = resolve_language(code)?;
    let base = variant.split('-').next()?;
    let labels = MANIFEST
        .tinylid_labels
        .iter()
        .filter(|code| *code != "other" && *code != "nospeech");
    labels
        .clone()
        .find(|label| label.eq_ignore_ascii_case(&variant))
        .or_else(|| {
            labels
                .clone()
                .find(|label| label.eq_ignore_ascii_case(base))
        })
        .map(String::as_str)
}

/// Auto can distinguish only genuinely separate TinyLID classifier labels,
/// not script variants that share the same class.
pub fn distinct_lid_language_count<'a>(codes: impl IntoIterator<Item = &'a str>) -> usize {
    codes
        .into_iter()
        .filter_map(lid_identity)
        .collect::<HashSet<_>>()
        .len()
}

#[cfg(test)]
pub fn tinylid_labels() -> &'static [String] {
    &MANIFEST.tinylid_labels
}

#[cfg(test)]
pub fn language_codes() -> Vec<String> {
    let mut seen = HashSet::new();
    offered_packs()
        .flat_map(offered_codes)
        .filter(|code| seen.insert(normalized(code)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_manifest_matches_version_and_metadata() {
        assert_eq!(offered_packs().count(), 37);
        assert_eq!(language_codes().len(), 94);
        assert_eq!(MANIFEST.packs.len(), 40);
        assert_eq!(MANIFEST.revision.len(), 40);
        for pack in &MANIFEST.packs {
            assert!(pack.version <= tinyasr::version());
            assert!(pack.size_bytes > 0);
            assert_eq!(pack.sha256.len(), 64);
            assert!(pack.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(!pack.filename.contains(['/', '\\']));
            assert!(pack.url().contains(&MANIFEST.revision));
        }
    }

    #[test]
    fn shared_packs_and_variants_resolve_from_manifest_not_filenames() {
        let ur = resolve_language("ur-PK").unwrap();
        assert_eq!(ur.0.id, "tinyasr-hi-mr-ur");
        assert_eq!(ur.1, "ur");
        assert_eq!(ur.0.id, resolve_language("hi").unwrap().0.id);
        assert_eq!(ur.0.id, resolve_language("mr").unwrap().0.id);
        assert_eq!(resolve_language("bn").unwrap().0.id, "tinyasr-bn");
        assert_eq!(resolve_language("en").unwrap().0.id, "tinyasr-en-ru-uk");
        assert_eq!(resolve_language("zh_Hant_TW").unwrap().1, "zh-Hant");
        assert_eq!(resolve_language("sr_latn").unwrap().1, "sr-Latn");
        assert_eq!(resolve_language("nb-NO").unwrap().1, "no-Bokmål");
        assert_eq!(resolve_language("nn").unwrap().1, "no-Nynorsk");
        assert!(!offers_language("sw"));
        assert!(!offers_language("silero-vad"));
    }

    #[test]
    fn auto_counts_actual_distinct_spoken_languages_not_scripts() {
        assert_eq!(distinct_lid_language_count(["hi", "hi-Deva"]), 1);
        assert_eq!(distinct_lid_language_count(["hi", "hi-Deva", "ur"]), 2);
        assert_eq!(distinct_lid_language_count(["no-Bokmål", "no-Nynorsk"]), 1);
        assert_eq!(distinct_lid_language_count(["ku-Kurmanji", "ku-Sorani"]), 2);
        assert_eq!(
            distinct_lid_language_count(["zh-Hans", "zh-Hant", "en", "sw"]),
            2
        );
        assert_eq!(distinct_lid_language_count(["other", "tinylid"]), 0);
        assert_eq!(MANIFEST.tinylid_labels.len(), 79);
    }

    #[test]
    fn newer_incompatible_files_ignored_and_first_on_ties() {
        let make = |id: &str, version: u32, languages: &[&str]| Pack {
            id: id.into(),
            version,
            languages: languages.iter().map(|x| x.to_string()).collect(),
            filename: format!("{id}.tzf.gz"),
            size_bytes: 1,
            sha256: String::new(),
        };
        let packs = [
            make("base", 9, &["en", "ur"]),
            make("regroup", 10, &["en"]),
            make("tie", 10, &["en"]),
            make("future", 11, &["ur"]),
        ];
        let resolved = resolve_entries(&packs, 10);
        assert_eq!(resolved["en"].id, "regroup");
        assert_eq!(resolved["ur"].id, "base");
    }
}
