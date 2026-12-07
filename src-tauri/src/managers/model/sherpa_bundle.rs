//! Checksummed online-model bundles, using ModelManager's existing transport.
use super::{download::HttpDownloadOutcome, ModelManager};
use anyhow::{bail, Context, Result};
use hf_hub::api::tokio::CancellationToken;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    file: String,
    sha256: String,
    #[serde(default)]
    urls: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    encoder: Asset,
    decoder: Asset,
    joiner: Asset,
    tokens: Asset,
}

pub(crate) struct ModelPaths {
    pub encoder: PathBuf,
    pub decoder: PathBuf,
    pub joiner: PathBuf,
    pub tokens: PathBuf,
    pub manifest_sha256: String,
}

impl Asset {
    fn path(&self, root: &Path) -> Result<PathBuf> {
        let mut components = Path::new(&self.file).components();
        if !matches!(components.next(), Some(Component::Normal(_)))
            || components.next().is_some()
            || self.file.contains(':')
            || self.file.ends_with(['.', ' '])
            || self.file.contains('~')
            || !self
                .file
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || self.sha256.len() != 64
            || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            bail!("Invalid bundle filename or SHA256: {}", self.file);
        }
        Ok(root.join(&self.file))
    }
}

impl ModelManager {
    /// Existing local files are checked without deleting corrupt user assets.
    pub(crate) fn verify_sherpa_file(path: &Path, expected: &str) -> Result<()> {
        if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("Expected a 64-character SHA256 for {}", path.display());
        }
        let actual = Self::compute_sha256(path)?;
        if !actual.eq_ignore_ascii_case(expected) {
            bail!("SHA256 mismatch for {}", path.display());
        }
        Ok(())
    }

    /// A bundle is usable only once every model asset verifies. Alternate URLs
    /// must supply exactly the same pinned bytes. No archive extraction here.
    pub(crate) async fn prepare_sherpa_bundle(root: &Path, download: bool) -> Result<ModelPaths> {
        let root = root
            .canonicalize()
            .context("Model bundle directory is missing")?;
        let manifest_bytes = fs::read(root.join("model.json"))?;
        let manifest_sha256 = format!("{:x}", Sha256::digest(&manifest_bytes));
        let manifest: Manifest = serde_json::from_slice(&manifest_bytes)?;
        let assets = [
            &manifest.encoder,
            &manifest.decoder,
            &manifest.joiner,
            &manifest.tokens,
        ];
        // Validate all destinations before any download: Windows aliases and
        // resumable temporary paths must not collide with another model asset.
        let mut destinations = std::collections::HashSet::new();
        destinations.insert("model.json".to_string());
        for asset in assets {
            asset.path(&root)?;
            for name in [asset.file.clone(), format!("{}.partial", asset.file)] {
                if !destinations.insert(name.to_ascii_lowercase()) {
                    bail!("Model bundle asset names must be distinct, including temporary paths");
                }
            }
        }
        let mut paths = Vec::with_capacity(4);
        for asset in assets {
            let path = asset.path(&root)?;
            if !path.exists() && download {
                let partial = root.join(format!("{}.partial", asset.file));
                for candidate in [&path, &partial] {
                    if let Ok(metadata) = fs::symlink_metadata(candidate) {
                        if !metadata.file_type().is_file() {
                            bail!("Unsafe bundle download destination");
                        }
                    }
                }
                let mut completed = false;
                for url in &asset.urls {
                    let parsed = reqwest::Url::parse(url)?;
                    if parsed.scheme() != "https"
                        || !parsed.username().is_empty()
                        || parsed.password().is_some()
                    {
                        bail!("Bundle download sources must be public HTTPS URLs");
                    }
                    match Self::download_http_resumable_with_events(
                        "sherpa-streaming",
                        url,
                        &partial,
                        None,
                        Some(&asset.sha256.to_ascii_lowercase()),
                        &CancellationToken::new(),
                        &|_| {},
                    )
                    .await
                    {
                        Ok(HttpDownloadOutcome::Completed) => {
                            fs::rename(&partial, &path)?;
                            completed = true;
                            break;
                        }
                        Ok(HttpDownloadOutcome::Cancelled) => bail!("Bundle download cancelled"),
                        Err(error) => {
                            log::warn!("Sherpa asset source failed for {}: {error}", asset.file)
                        }
                    }
                }
                if !completed {
                    bail!("No source supplied verified bytes for {}", asset.file);
                }
            }
            let resolved = path
                .canonicalize()
                .with_context(|| format!("Missing model asset {}", asset.file))?;
            if !resolved.starts_with(&root) {
                bail!("Model asset escapes its bundle directory");
            }
            Self::verify_sherpa_file(&resolved, &asset.sha256)?;
            paths.push(resolved);
        }
        let mut paths = paths.into_iter();
        let mut next = || paths.next().context("Incomplete model bundle");
        Ok(ModelPaths {
            encoder: next()?,
            decoder: next()?,
            joiner: next()?,
            tokens: next()?,
            manifest_sha256,
        })
    }
}
