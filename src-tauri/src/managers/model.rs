//! App-owned, content-addressed TinyASR speech packs. Downloads are pinned to
//! the exact manifest revision and verified before decompression. Old engines'
//! files and shared caches are never scanned, modified, or automatically deleted.
use crate::catalog::{self, Pack};
use crate::settings::{get_settings, write_settings};
use anyhow::{anyhow, bail, Context, Result};
use flate2::read::MultiGzDecoder;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

mod download;
use download::HttpDownloadOutcome;

pub const LANGUAGE_DETECTOR_ID: &str = "language-detector";
const VAD_ID: &str = "silero-vad";
const LID_ID: &str = "tinylid";
const MAX_UNPACKED_ASR_BYTES: u64 = 256 * 1024 * 1024;
const MAX_UNPACKED_HELPER_BYTES: u64 = 64 * 1024 * 1024;

/// Retain the public IPC shape, but only pinned Url sources are created by this
/// engine. Legacy identifiers are never accepted for download or inference.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub enum ModelSource {
    Url { url: String, sha256: Option<String> },
    HuggingFace { repo_id: String, revision: String },
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub filename: String,
    pub source: ModelSource,
    pub size_mb: u64,
    pub is_downloaded: bool,
    pub is_downloading: bool,
    pub partial_size: u64,
    pub accuracy_score: f32,
    pub speed_score: f32,
    pub supports_translation: bool,
    pub is_recommended: bool,
    pub supported_languages: Vec<String>,
    pub supports_language_selection: bool,
    pub is_custom: bool,
    pub supports_streaming: bool,
    pub supports_language_detection: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DownloadProgress {
    pub model_id: String,
    pub downloaded: u64,
    pub total: u64,
    pub percentage: f64,
    pub bytes_per_sec: Option<f64>,
}

pub(super) struct ProgressTarget {
    pub model_id: String,
    pub offset: u64,
    pub total: Option<u64>,
}

impl ProgressTarget {
    pub(super) fn progress(
        &self,
        downloaded: u64,
        total: u64,
        bytes_per_sec: Option<f64>,
    ) -> DownloadProgress {
        let downloaded = self.offset + downloaded;
        let total = self.total.unwrap_or(self.offset + total).max(downloaded);
        DownloadProgress {
            model_id: self.model_id.clone(),
            downloaded,
            total,
            bytes_per_sec,
            percentage: if total > 0 {
                downloaded as f64 / total as f64 * 100.0
            } else {
                0.0
            },
        }
    }
}

/// Compatibility IPC only; old model files aren't exposed for deletion.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct RetiredModel {
    pub id: String,
    pub name: String,
    pub size_mb: u64,
    pub replacement_repo: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ReadyRecord {
    compressed_sha256: String,
    compressed_bytes: u64,
    unpacked_sha256: String,
    unpacked_bytes: u64,
    version: u32,
}

/// A pin has a separate final directory so an app or manifest upgrade cannot
/// overwrite a previously usable file. All paths below come from the trusted
/// compiled catalog, never a user-provided path or an arbitrary URL.
fn pack_dir(root: &Path, pack: &Pack) -> PathBuf {
    root.join(&pack.id).join(&pack.sha256)
}

fn partial_path(root: &Path, pack: &Pack) -> PathBuf {
    root.join(&pack.id).join(format!("{}.partial", pack.sha256))
}

fn read_ready(root: &Path, pack: &Pack) -> Option<(PathBuf, ReadyRecord)> {
    let dir = pack_dir(root, pack);
    let path = dir.join(pack.unpacked_filename());
    let receipt_path = dir.join("ready.json");
    let receipt_meta = fs::symlink_metadata(&receipt_path).ok()?;
    if !receipt_meta.file_type().is_file() || receipt_meta.len() > 4096 {
        return None;
    }
    let record: ReadyRecord = serde_json::from_slice(&fs::read(receipt_path).ok()?).ok()?;
    let meta = fs::symlink_metadata(&path).ok()?;
    if record.version != pack.version
        || record.compressed_sha256 != pack.sha256
        || record.compressed_bytes != pack.size_bytes
        || record.unpacked_sha256.len() != 64
        || record.unpacked_bytes == 0
        || !meta.file_type().is_file()
        || meta.len() != record.unpacked_bytes
    {
        return None;
    }
    Some((path, record))
}

fn validated_path(root: &Path, pack: &Pack) -> Option<PathBuf> {
    let (path, record) = read_ready(root, pack)?;
    (ModelManager::compute_sha256(&path).ok()? == record.unpacked_sha256).then_some(path)
}

/// Never recursively remove arbitrary content in a pack directory. A stale
/// staging directory contains exactly the two files that this installer writes.
fn remove_owned_dir(dir: &Path, pack: &Pack) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    if fs::symlink_metadata(dir)?.file_type().is_symlink() {
        bail!("Refusing to remove a symbolic link in the model store");
    }
    for name in [pack.unpacked_filename(), "ready.json"] {
        let path = dir.join(name);
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    fs::remove_dir(dir)?;
    Ok(())
}

/// Stream decompression with a known maximum output size. The staged tree is
/// invisible to readers until both data and ready marker have been flushed.
fn install_verified(root: &Path, pack: &Pack, token: &CancellationToken) -> Result<bool> {
    let partial = partial_path(root, pack);
    // The transport already verified these bytes; keep this explicit so the
    // installer cannot be used to promote any other local .partial file.
    if fs::metadata(&partial)?.len() != pack.size_bytes
        || ModelManager::compute_sha256(&partial)? != pack.sha256
    {
        let _ = fs::remove_file(&partial);
        bail!("Model checksum or size does not match the pinned asset");
    }
    if token.is_cancelled() {
        return Ok(false);
    }
    let final_dir = pack_dir(root, pack);
    if validated_path(root, pack).is_some() {
        let _ = fs::remove_file(&partial);
        return Ok(true);
    }
    let parent = final_dir.parent().expect("pack directory parent");
    let staging = parent.join(format!("{}.installing", pack.sha256));
    let old = parent.join(format!("{}.invalid", pack.sha256));
    remove_owned_dir(&staging, pack)?;
    fs::create_dir(&staging)?;
    let staged_path = staging.join(pack.unpacked_filename());
    let result = (|| -> Result<bool> {
        let mut input = MultiGzDecoder::new(File::open(&partial)?);
        let mut output = File::create(&staged_path)?;
        let limit = if pack.is_asr() {
            MAX_UNPACKED_ASR_BYTES
        } else {
            MAX_UNPACKED_HELPER_BYTES
        };
        let mut bytes = 0u64;
        let mut buffer = [0u8; 65536];
        loop {
            if token.is_cancelled() {
                return Ok(false);
            }
            let n = input.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            bytes += n as u64;
            if bytes > limit {
                bail!("Unpacked model exceeds the maximum expected size");
            }
            output.write_all(&buffer[..n])?;
        }
        if bytes == 0 {
            bail!("Unpacked model is empty");
        }
        output.sync_all()?;
        drop(output);
        let record = ReadyRecord {
            compressed_sha256: pack.sha256.clone(),
            compressed_bytes: pack.size_bytes,
            unpacked_sha256: ModelManager::compute_sha256(&staged_path)?,
            unpacked_bytes: bytes,
            version: pack.version,
        };
        let mut receipt = File::create(staging.join("ready.json"))?;
        serde_json::to_writer(&mut receipt, &record)?;
        receipt.sync_all()?;
        drop(receipt);
        if token.is_cancelled() {
            return Ok(false);
        }
        // A corrupt same-pin file may be replaced only after the new verified
        // copy is ready. Preserve it until the rename succeeds; never touch
        // other pin generations or shared caches.
        if final_dir.exists() {
            remove_owned_dir(&old, pack)?;
            fs::rename(&final_dir, &old)?;
            if let Err(e) = fs::rename(&staging, &final_dir) {
                let _ = fs::rename(&old, &final_dir);
                return Err(e.into());
            }
            let _ = remove_owned_dir(&old, pack);
        } else {
            fs::rename(&staging, &final_dir)?;
        }
        let _ = fs::remove_file(&partial);
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        let _ = remove_owned_dir(&staging, pack);
    }
    result
}

struct DownloadGuard<'a> {
    flags: &'a Mutex<HashMap<String, CancellationToken>>,
    id: String,
}

impl Drop for DownloadGuard<'_> {
    fn drop(&mut self) {
        self.flags.lock().unwrap().remove(&self.id);
    }
}

/// Cache only a verified file/receipt identity. On a normal listing refresh,
/// no 40 MiB model is rehashed. Changed files and explicit rescans are checked
/// anew; get_model_path independently verifies before invoking native inference.
#[derive(Debug, PartialEq, Eq)]
struct VerificationStamp {
    modified: SystemTime,
    len: u64,
    digest: String,
}

#[derive(Default)]
struct ReadyCache(Mutex<HashMap<String, (VerificationStamp, bool)>>);

impl ReadyCache {
    fn check(&self, root: &Path, pack: &Pack, force: bool) -> bool {
        let Some((path, record)) = read_ready(root, pack) else {
            return false;
        };
        let stamp = fs::metadata(&path).ok().and_then(|meta| {
            Some(VerificationStamp {
                modified: meta.modified().ok()?,
                len: meta.len(),
                digest: record.unpacked_sha256.clone(),
            })
        });
        if let Some(ref stamp) = stamp {
            if !force {
                let cache = self.0.lock().unwrap();
                if let Some((saved, good)) = cache.get(&pack.sha256) {
                    if saved == stamp {
                        return *good;
                    }
                }
            }
        }
        let valid =
            ModelManager::compute_sha256(&path).is_ok_and(|sha| sha == record.unpacked_sha256);
        if let Some(stamp) = stamp {
            self.0
                .lock()
                .unwrap()
                .insert(pack.sha256.clone(), (stamp, valid));
        }
        valid
    }
    fn invalidate(&self, pack: &Pack) {
        self.0.lock().unwrap().remove(&pack.sha256);
    }
    fn clear(&self) {
        self.0.lock().unwrap().clear();
    }
}

fn needs_language_setup(selected_model: &str, onboarding_completed: bool, usable: bool) -> bool {
    !usable && (onboarding_completed || !selected_model.is_empty())
}

fn pack_users<'a>(pack_id: &str, configured: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    configured
        .into_iter()
        .filter(|code| catalog::resolve_language(code).is_some_and(|(p, _)| p.id == pack_id))
        .cloned()
        .collect()
}

pub struct ModelManager {
    app_handle: AppHandle,
    models_dir: PathBuf,
    cancel_flags: Mutex<HashMap<String, CancellationToken>>,
    ready: ReadyCache,
    /// Only one file transfer/finalization at a time; a second pack that needs
    /// the VAD checks the already installed shared asset instead of redownloading.
    transfer: tokio::sync::Mutex<()>,
}

impl ModelManager {
    pub fn new(app_handle: &AppHandle) -> Result<Self> {
        let models_dir = crate::portable::app_data_dir(app_handle)
            .map_err(|e| anyhow!("Failed to get app data dir: {e}"))?
            .join("models")
            .join("tinyasr-v10");
        fs::create_dir_all(&models_dir)?;
        let manager = Self {
            app_handle: app_handle.clone(),
            models_dir,
            cancel_flags: Mutex::new(HashMap::new()),
            ready: ReadyCache::default(),
            transfer: tokio::sync::Mutex::new(()),
        };

        let mut settings = get_settings(app_handle);
        let usable = !settings.selected_model.is_empty()
            && manager.get_model_path(&settings.selected_model).is_ok();
        if needs_language_setup(
            &settings.selected_model,
            settings.onboarding_completed,
            usable,
        ) {
            settings.selected_model.clear();
            settings.onboarding_completed = false;
            write_settings(app_handle, settings);
        }
        Ok(manager)
    }

    fn fast_ready(&self, pack: &Pack) -> bool {
        self.ready.check(&self.models_dir, pack, false)
    }

    fn helper_ready(&self, id: &str) -> bool {
        catalog::helper(id).is_some_and(|p| self.fast_ready(p))
    }

    fn info(&self, pack: &Pack) -> ModelInfo {
        let vad = catalog::helper(VAD_ID);
        let need_vad = !self.helper_ready(VAD_ID);
        let pack_installed = self.fast_ready(pack);
        let asr_partial = fs::metadata(partial_path(&self.models_dir, pack))
            .map(|m| m.len())
            .unwrap_or(0);
        let vad_partial = if need_vad {
            vad.and_then(|v| fs::metadata(partial_path(&self.models_dir, v)).ok())
                .map(|m| m.len())
                .unwrap_or(0)
        } else {
            0
        };
        let languages = catalog::offered_codes(pack);
        let mut names = Vec::new();
        for code in &languages {
            let name = crate::languages::language_name(code);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        ModelInfo {
            id: pack.id.clone(),
            name: format!("TinyASR — {}", names.join(", ")),
            description: "On-device TinyASR language pack".into(),
            filename: pack.unpacked_filename().into(),
            source: ModelSource::Url {
                url: pack.url(),
                sha256: Some(pack.sha256.clone()),
            },
            size_mb: pack.size_bytes.div_ceil(1024 * 1024),
            is_downloaded: pack_installed && !need_vad,
            is_downloading: self.cancel_flags.lock().unwrap().contains_key(&pack.id),
            partial_size: if pack_installed && !need_vad {
                0
            } else {
                asr_partial + vad_partial
            },
            // No fabricated comparative benchmark grades.
            accuracy_score: 0.0,
            speed_score: 0.0,
            supports_translation: false,
            is_recommended: pack.id == "tinyasr-en-ru-uk",
            supported_languages: languages,
            supports_language_selection: true,
            is_custom: false,
            supports_streaming: true,
            supports_language_detection: self.helper_ready(LID_ID) && !need_vad,
        }
    }

    pub fn get_available_models(&self) -> Vec<ModelInfo> {
        catalog::offered_packs().map(|p| self.info(p)).collect()
    }

    pub fn get_model_info(&self, model_id: &str) -> Option<ModelInfo> {
        catalog::pack_by_id(model_id).map(|p| self.info(p))
    }

    pub fn resolve_language(&self, code: &str) -> Option<(String, String)> {
        catalog::resolve_language(code).map(|(pack, exact)| (pack.id.clone(), exact))
    }

    pub fn installed_languages(&self) -> Vec<String> {
        if !self.helper_ready(VAD_ID) {
            return Vec::new();
        }
        catalog::offered_packs()
            .filter(|pack| self.fast_ready(pack))
            .flat_map(catalog::offered_codes)
            .collect()
    }

    pub fn get_model_path(&self, model_id: &str) -> Result<PathBuf> {
        let pack = catalog::pack_by_id(model_id)
            .ok_or_else(|| anyhow!("Unknown TinyASR pack: {model_id}"))?;
        if self.vad_path().is_none() {
            bail!("Silero VAD is missing or damaged; download the language pack again");
        }
        if !self.ready.check(&self.models_dir, pack, true) {
            bail!("TinyASR pack is missing or damaged: {model_id}");
        }
        read_ready(&self.models_dir, pack)
            .map(|(path, _)| path)
            .ok_or_else(|| anyhow!("TinyASR pack is missing or damaged: {model_id}"))
    }

    pub fn vad_path(&self) -> Option<PathBuf> {
        let pack = catalog::helper(VAD_ID)?;
        self.ready
            .check(&self.models_dir, pack, true)
            .then(|| read_ready(&self.models_dir, pack).map(|(p, _)| p))
            .flatten()
    }

    pub fn language_detector_path(&self) -> Option<PathBuf> {
        self.vad_path()?;
        let pack = catalog::helper(LID_ID)?;
        self.ready
            .check(&self.models_dir, pack, true)
            .then(|| read_ready(&self.models_dir, pack).map(|(p, _)| p))
            .flatten()
    }

    /// Status is computed from the pinned ready records, not arbitrary files.
    /// Do not discover custom GGUFs or read the legacy shared Hugging Face cache.
    pub fn rescan_local_models(&self) -> Result<()> {
        self.ready.clear();
        for pack in catalog::offered_packs() {
            self.fast_ready(pack);
        }
        Ok(())
    }

    pub fn get_retired_models(&self) -> Vec<RetiredModel> {
        Vec::new()
    }
    pub fn delete_retired_model(&self, _model_id: &str) -> Result<()> {
        bail!("Legacy model caches are preserved and not managed by TinyASR")
    }

    fn begin(&self, id: &str) -> Result<(DownloadGuard<'_>, CancellationToken)> {
        let mut flags = self.cancel_flags.lock().unwrap();
        if flags.contains_key(id) {
            bail!("Download already in progress for {id}");
        }
        let token = CancellationToken::new();
        flags.insert(id.to_string(), token.clone());
        Ok((
            DownloadGuard {
                flags: &self.cancel_flags,
                id: id.to_string(),
            },
            token,
        ))
    }

    async fn fetch(
        &self,
        pack: &'static Pack,
        target: &ProgressTarget,
        token: &CancellationToken,
    ) -> Result<bool> {
        if token.is_cancelled() {
            return Ok(false);
        }
        let root = self.models_dir.clone();
        if tokio::task::spawn_blocking(move || validated_path(&root, pack).is_some()).await? {
            return Ok(true);
        }
        let partial = partial_path(&self.models_dir, pack);
        fs::create_dir_all(partial.parent().expect("partial parent"))?;
        let url = pack.url();
        let mut last_error = None;
        // Three bounded attempts, keeping resumable bytes when a connection
        // drops. Integrity failures discard the tainted partial in transport.
        for attempt in 0..3 {
            let outcome = self
                .download_http_resumable(
                    target,
                    &url,
                    &partial,
                    Some(pack.size_bytes),
                    Some(&pack.sha256),
                    token,
                )
                .await;
            match outcome {
                Ok(HttpDownloadOutcome::Completed) => {
                    let root = self.models_dir.clone();
                    let token = token.clone();
                    let result =
                        tokio::task::spawn_blocking(move || install_verified(&root, pack, &token))
                            .await
                            .context("Model unpacking task failed")?;
                    self.ready.invalidate(pack);
                    return result;
                }
                Ok(HttpDownloadOutcome::Cancelled) => return Ok(false),
                Err(error) => last_error = Some(error),
            }
            if attempt < 2 {
                tokio::select! {
                    _ = token.cancelled() => return Ok(false),
                    _ = tokio::time::sleep(Duration::from_secs(1 << attempt)) => {}
                }
            }
        }
        Err(last_error.unwrap_or_else(|| anyhow!("Download failed")))
    }

    async fn download_with_vad(&self, model_id: &str, pack: &'static Pack) -> Result<()> {
        let (guard, token) = self.begin(model_id)?;
        let result: Result<bool> = async {
            let _serial = tokio::select! {
                lock = self.transfer.lock() => lock,
                _ = token.cancelled() => return Ok(false),
            };
            let vad = catalog::helper(VAD_ID)
                .ok_or_else(|| anyhow!("TinyASR catalog missing Silero VAD"))?;
            let vad_is_valid = self.vad_path().is_some();
            let pack_ready = validated_path(&self.models_dir, pack).is_some();
            let missing_vad = if vad_is_valid { 0 } else { vad.size_bytes };
            let missing_pack = if pack_ready { 0 } else { pack.size_bytes };
            let total = missing_vad + missing_pack;
            if !vad_is_valid
                && !self
                    .fetch(
                        vad,
                        &ProgressTarget {
                            model_id: model_id.into(),
                            offset: 0,
                            total: Some(total),
                        },
                        &token,
                    )
                    .await?
            {
                return Ok(false);
            }
            if !pack_ready
                && !self
                    .fetch(
                        pack,
                        &ProgressTarget {
                            model_id: model_id.into(),
                            offset: missing_vad,
                            total: Some(total),
                        },
                        &token,
                    )
                    .await?
            {
                return Ok(false);
            }
            Ok(true)
        }
        .await;
        drop(guard);
        match result {
            Ok(true) => {
                self.ready.invalidate(pack);
                if let Some(vad) = catalog::helper(VAD_ID) {
                    self.ready.invalidate(vad);
                }
                let _ = self.app_handle.emit("model-download-complete", model_id);
                Ok(())
            }
            Ok(false) => {
                let _ = self.app_handle.emit("model-download-cancelled", model_id);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    pub async fn download_model(&self, model_id: &str) -> Result<()> {
        let pack = catalog::pack_by_id(model_id)
            .ok_or_else(|| anyhow!("Unknown TinyASR pack: {model_id}"))?;
        self.download_with_vad(model_id, pack).await
    }

    pub async fn download_language_detector(&self) -> Result<()> {
        let pack =
            catalog::helper(LID_ID).ok_or_else(|| anyhow!("TinyASR catalog missing tinylid"))?;
        self.download_with_vad(LANGUAGE_DETECTOR_ID, pack).await
    }

    pub fn cancel_download(&self, model_id: &str) -> Result<()> {
        if let Some(token) = self.cancel_flags.lock().unwrap().get(model_id) {
            token.cancel();
        }
        Ok(())
    }

    pub fn can_delete_model(&self, model_id: &str) -> Result<()> {
        let settings = get_settings(&self.app_handle);
        if model_id == LANGUAGE_DETECTOR_ID {
            if settings.selected_language == "auto" {
                bail!("Select a fixed language before deleting automatic detection");
            }
            return Ok(());
        }
        let pack = catalog::pack_by_id(model_id)
            .ok_or_else(|| anyhow!("Unknown TinyASR pack: {model_id}"))?;
        let selected_codes = settings
            .spoken_languages
            .iter()
            .chain(std::iter::once(&settings.selected_language));
        let users = pack_users(&pack.id, selected_codes);
        if !users.is_empty() {
            bail!("This pack is still needed by enabled languages: {}. Disable those languages and switch to another language first.", users.join(", "));
        }
        if settings.selected_model == model_id {
            bail!("Switch to another installed language before deleting the active pack");
        }
        Ok(())
    }

    pub fn delete_model(&self, model_id: &str) -> Result<()> {
        let _idle = self
            .transfer
            .try_lock()
            .map_err(|_| anyhow!("Wait for the active download before deleting packs"))?;
        self.can_delete_model(model_id)?;
        if self.cancel_flags.lock().unwrap().contains_key(model_id) {
            bail!("Cancel the pack download before deleting it");
        }
        let pack = if model_id == LANGUAGE_DETECTOR_ID {
            catalog::helper(LID_ID)
        } else {
            catalog::pack_by_id(model_id)
        }
        .ok_or_else(|| anyhow!("Unknown TinyASR asset"))?;
        remove_owned_dir(&pack_dir(&self.models_dir, pack), pack)?;
        let partial = partial_path(&self.models_dir, pack);
        match fs::remove_file(&partial) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        // Silero is shared across packs. Retain it rather than accidentally
        // invalidating installed languages.
        let _ = self.app_handle.emit("model-deleted", model_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};
    use tempfile::tempdir;

    fn synthetic_pack(root: &Path, data: &[u8]) -> Pack {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        gzip.write_all(data).unwrap();
        let bytes = gzip.finish().unwrap();
        let mut p = Pack {
            id: "synthetic".into(),
            filename: "fixture.tzf.gz".into(),
            languages: vec!["en".into(), "ur".into()],
            version: 10,
            size_bytes: bytes.len() as u64,
            sha256: String::new(),
        };
        use sha2::{Digest, Sha256};
        p.sha256 = format!("{:x}", Sha256::digest(&bytes));
        let partial = partial_path(root, &p);
        fs::create_dir_all(partial.parent().unwrap()).unwrap();
        fs::write(partial, bytes).unwrap();
        p
    }

    #[test]
    fn verified_unpack_promotes_atomically_and_detects_damage() {
        let d = tempdir().unwrap();
        let p = synthetic_pack(d.path(), b"known-good bytes");
        assert!(read_ready(d.path(), &p).is_none());
        assert!(install_verified(d.path(), &p, &CancellationToken::new()).unwrap());
        let installed = validated_path(d.path(), &p).unwrap();
        assert_eq!(fs::read(&installed).unwrap(), b"known-good bytes");
        assert!(!partial_path(d.path(), &p).exists());
        fs::write(&installed, b"known-bad! bytes").unwrap();
        assert!(validated_path(d.path(), &p).is_none());
    }

    #[test]
    fn cancellation_keeps_partial_and_does_not_promote() {
        let d = tempdir().unwrap();
        let p = synthetic_pack(d.path(), b"data");
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        assert!(!install_verified(d.path(), &p, &cancelled).unwrap());
        assert!(partial_path(d.path(), &p).exists());
        assert!(!pack_dir(d.path(), &p).exists());
    }

    #[test]
    fn corrupt_download_never_replaces_existing_valid_pin() {
        let d = tempdir().unwrap();
        let original = synthetic_pack(d.path(), b"original");
        assert!(install_verified(d.path(), &original, &CancellationToken::new()).unwrap());
        let replacement = synthetic_pack(d.path(), b"replacement");
        fs::write(partial_path(d.path(), &replacement), b"corrupt").unwrap();
        assert!(install_verified(d.path(), &replacement, &CancellationToken::new()).is_err());
        assert_eq!(
            fs::read(validated_path(d.path(), &original).unwrap()).unwrap(),
            b"original"
        );
        assert!(validated_path(d.path(), &replacement).is_none());
    }

    #[test]
    fn setup_reopens_if_old_missing_or_empty_selection() {
        assert!(needs_language_setup("old-whisper", true, false));
        assert!(needs_language_setup("", true, false));
        assert!(!needs_language_setup("", false, false));
        assert!(!needs_language_setup("tinyasr-en-ru-uk", true, true));
    }

    #[test]
    fn shared_pack_references_include_each_enabled_language() {
        let chosen = vec!["ur".to_string(), "hi".to_string(), "en".to_string()];
        assert_eq!(pack_users("tinyasr-hi-mr-ur", &chosen), vec!["ur", "hi"]);
        assert_eq!(pack_users("tinyasr-hi-mr-ur", &chosen[..1]), vec!["ur"]);
        assert!(pack_users("tinyasr-hi-mr-ur", &chosen[2..]).is_empty());
    }

    #[test]
    fn corrupt_same_size_model_fails_readiness_and_can_be_repaired() {
        let d = tempdir().unwrap();
        let p = synthetic_pack(d.path(), b"good bytes");
        assert!(install_verified(d.path(), &p, &CancellationToken::new()).unwrap());
        let cache = ReadyCache::default();
        assert!(cache.check(d.path(), &p, false));
        let path = validated_path(d.path(), &p).unwrap();
        fs::write(&path, b"evil bytes").unwrap();
        // Forced validation before any native model load must reject, even if
        // a filesystem retained its coarse timestamp.
        assert!(!cache.check(d.path(), &p, true));
        assert!(!cache.check(d.path(), &p, false));
        let same = synthetic_pack(d.path(), b"good bytes");
        assert_eq!(same.sha256, p.sha256);
        assert!(install_verified(d.path(), &same, &CancellationToken::new()).unwrap());
        cache.invalidate(&same);
        assert!(cache.check(d.path(), &p, false));
    }

    /// Optional real asset smoke. Download the four exact pinned gzip files
    /// listed in catalog.json into one directory first; this test stays offline.
    #[test]
    #[ignore = "requires the four pinned TinyASR gzip fixtures (OMILIA_TINYASR_FIXTURES)"]
    fn real_pinned_assets_install_and_load() {
        let source =
            PathBuf::from(std::env::var_os("OMILIA_TINYASR_FIXTURES").expect("fixture directory"));
        let d = tempdir().unwrap();
        let vad = catalog::helper(VAD_ID).unwrap();
        let lid = catalog::helper(LID_ID).unwrap();
        let en = catalog::pack_by_id("tinyasr-en-ru-uk").unwrap();
        let ur = catalog::pack_by_id("tinyasr-hi-mr-ur").unwrap();
        for pack in [vad, lid, en, ur] {
            let partial = partial_path(d.path(), pack);
            fs::create_dir_all(partial.parent().unwrap()).unwrap();
            fs::copy(source.join(&pack.filename), &partial).unwrap();
            assert!(install_verified(d.path(), pack, &CancellationToken::new()).unwrap());
            assert!(validated_path(d.path(), pack).is_some());
            assert!(!partial.exists());
        }
        let vad_path = validated_path(d.path(), vad).unwrap();
        let lid_model =
            tinyasr::lid::Model::from_file(validated_path(d.path(), lid).unwrap()).unwrap();
        assert_eq!(lid_model.languages(), catalog::tinylid_labels());
        for (pack, lang) in [(en, "en"), (ur, "ur")] {
            let asr_path = validated_path(d.path(), pack).unwrap();
            let m = tinyasr::Models::load_file(asr_path, &vad_path).unwrap();
            assert!(m.langs().contains(&lang));
        }
    }
}
