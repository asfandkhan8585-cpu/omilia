//! Windows x64 dynamic binding to the pinned official sherpa-onnx 2.0.1 C API.
//! Loading at runtime avoids a build-time native download; no new Rust crate is needed.
mod abi;
mod realtime;
pub(crate) mod service;

use super::{
    dictation::{run_engine, DictationEngine},
    Transcription,
};
use crate::managers::model::{sherpa_bundle::ModelPaths, ModelManager};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::ffi::{CStr, CString};
use std::path::Path;
use std::ptr::NonNull;
use std::time::Instant;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
};

const RUNTIME_VERSION: &str = "2.0.1";
const SAMPLE_RATE: i32 = 16_000;
const CHUNK_SAMPLES: usize = 2560;
const MAX_SAMPLES: usize = 16_000 * 60 * 5;

struct Library(HMODULE);
impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: this object uniquely owns the successfully loaded module.
        let _ = unsafe { FreeLibrary(self.0) };
    }
}

struct Api {
    create:
        unsafe extern "C" fn(*const abi::OnlineRecognizerConfig) -> *const abi::OnlineRecognizer,
    destroy: unsafe extern "C" fn(*const abi::OnlineRecognizer),
    create_stream: unsafe extern "C" fn(*const abi::OnlineRecognizer) -> *const abi::OnlineStream,
    destroy_stream: unsafe extern "C" fn(*const abi::OnlineStream),
    accept: unsafe extern "C" fn(*const abi::OnlineStream, i32, *const f32, i32),
    ready: unsafe extern "C" fn(*const abi::OnlineRecognizer, *const abi::OnlineStream) -> i32,
    decode: unsafe extern "C" fn(*const abi::OnlineRecognizer, *const abi::OnlineStream),
    result: unsafe extern "C" fn(
        *const abi::OnlineRecognizer,
        *const abi::OnlineStream,
    ) -> *const std::ffi::c_char,
    free_result: unsafe extern "C" fn(*const std::ffi::c_char),
    endpoint: unsafe extern "C" fn(*const abi::OnlineRecognizer, *const abi::OnlineStream) -> i32,
    reset: unsafe extern "C" fn(*const abi::OnlineRecognizer, *const abi::OnlineStream),
    finished: unsafe extern "C" fn(*const abi::OnlineStream),
    version: String,
    onnx_version: String,
    git_revision: String,
    _library: Library,
}

impl Api {
    fn load(path: &Path) -> Result<Self> {
        use std::os::windows::ffi::OsStrExt;
        let absolute = path
            .canonicalize()
            .context("Sherpa runtime DLL is missing")?;
        let mut wide: Vec<u16> = absolute.as_os_str().encode_wide().collect();
        wide.push(0);
        // SAFETY: a nul-terminated absolute path, with dependency search limited
        // to that DLL's directory and the standard safe Windows directories.
        let library = Library(unsafe {
            LoadLibraryExW(
                PCWSTR(wide.as_ptr()),
                None,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        }?);
        macro_rules! symbol {
            ($name:literal, $signature:ty) => {{
                // SAFETY: export names/signatures are copied from the official
                // 2.0.1 Rust sys bindings. Version is checked before config use.
                let address =
                    unsafe { GetProcAddress(library.0, PCSTR(concat!($name, "\0").as_ptr())) }
                        .with_context(|| concat!("Missing Sherpa export: ", $name))?;
                unsafe {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $signature>(address)
                }
            }};
        }
        let version_fn = symbol!(
            "SherpaOnnxGetVersionStr",
            unsafe extern "C" fn() -> *const std::ffi::c_char
        );
        let onnx_fn = symbol!(
            "SherpaOnnxGetOnnxruntimeVersionStr",
            unsafe extern "C" fn() -> *const std::ffi::c_char
        );
        let git_fn = symbol!(
            "SherpaOnnxGetGitSha1",
            unsafe extern "C" fn() -> *const std::ffi::c_char
        );
        let version = native_string(unsafe { version_fn() })?;
        if version != RUNTIME_VERSION {
            bail!("Expected Sherpa {RUNTIME_VERSION}, loaded {version}");
        }
        Ok(Self {
            create: symbol!(
                "SherpaOnnxCreateOnlineRecognizer",
                unsafe extern "C" fn(
                    *const abi::OnlineRecognizerConfig,
                ) -> *const abi::OnlineRecognizer
            ),
            destroy: symbol!(
                "SherpaOnnxDestroyOnlineRecognizer",
                unsafe extern "C" fn(*const abi::OnlineRecognizer)
            ),
            create_stream: symbol!(
                "SherpaOnnxCreateOnlineStream",
                unsafe extern "C" fn(*const abi::OnlineRecognizer) -> *const abi::OnlineStream
            ),
            destroy_stream: symbol!(
                "SherpaOnnxDestroyOnlineStream",
                unsafe extern "C" fn(*const abi::OnlineStream)
            ),
            accept: symbol!(
                "SherpaOnnxOnlineStreamAcceptWaveform",
                unsafe extern "C" fn(*const abi::OnlineStream, i32, *const f32, i32)
            ),
            ready: symbol!(
                "SherpaOnnxIsOnlineStreamReady",
                unsafe extern "C" fn(*const abi::OnlineRecognizer, *const abi::OnlineStream) -> i32
            ),
            decode: symbol!(
                "SherpaOnnxDecodeOnlineStream",
                unsafe extern "C" fn(*const abi::OnlineRecognizer, *const abi::OnlineStream)
            ),
            result: symbol!(
                "SherpaOnnxGetOnlineStreamResultAsJson",
                unsafe extern "C" fn(
                    *const abi::OnlineRecognizer,
                    *const abi::OnlineStream,
                ) -> *const std::ffi::c_char
            ),
            free_result: symbol!(
                "SherpaOnnxDestroyOnlineStreamResultJson",
                unsafe extern "C" fn(*const std::ffi::c_char)
            ),
            endpoint: symbol!(
                "SherpaOnnxOnlineStreamIsEndpoint",
                unsafe extern "C" fn(*const abi::OnlineRecognizer, *const abi::OnlineStream) -> i32
            ),
            reset: symbol!(
                "SherpaOnnxOnlineStreamReset",
                unsafe extern "C" fn(*const abi::OnlineRecognizer, *const abi::OnlineStream)
            ),
            finished: symbol!(
                "SherpaOnnxOnlineStreamInputFinished",
                unsafe extern "C" fn(*const abi::OnlineStream)
            ),
            version,
            onnx_version: native_string(unsafe { onnx_fn() })?,
            git_revision: native_string(unsafe { git_fn() })?,
            _library: library,
        })
    }
}

fn native_string(pointer: *const std::ffi::c_char) -> Result<String> {
    if pointer.is_null() {
        bail!("Sherpa returned a null string");
    }
    // SAFETY: the pinned native API returns a valid nul-terminated string.
    Ok(unsafe { CStr::from_ptr(pointer) }.to_str()?.to_owned())
}

struct NativeJson<'a>(&'a Api, *const std::ffi::c_char);
impl Drop for NativeJson<'_> {
    fn drop(&mut self) {
        // SAFETY: this guard owns exactly one result allocated by this API.
        unsafe { (self.0.free_result)(self.1) };
    }
}

struct SherpaEngine {
    stream: Option<NonNull<abi::OnlineStream>>,
    recognizer: NonNull<abi::OnlineRecognizer>,
    api: Api,
    _strings: Vec<CString>,
    committed: String,
    latest: String,
    pending: Option<String>,
}

impl SherpaEngine {
    fn load(dll: &Path, models: &ModelPaths) -> Result<Self> {
        let api = Api::load(dll)?;
        let mut strings = Vec::new();
        for path in [
            &models.encoder,
            &models.decoder,
            &models.joiner,
            &models.tokens,
        ] {
            strings.push(CString::new(
                path.to_str().context("Sherpa model paths must be UTF-8")?,
            )?);
        }
        strings.push(CString::new("cpu")?);
        strings.push(CString::new("greedy_search")?);
        // SAFETY: the complete official repr(C) layout consists only of raw
        // pointers and numbers; the C header requires zero initialization.
        let mut config: abi::OnlineRecognizerConfig = unsafe { std::mem::zeroed() };
        config.feat_config.sample_rate = SAMPLE_RATE;
        config.feat_config.feature_dim = 80;
        config.model_config.transducer.encoder = strings[0].as_ptr();
        config.model_config.transducer.decoder = strings[1].as_ptr();
        config.model_config.transducer.joiner = strings[2].as_ptr();
        config.model_config.tokens = strings[3].as_ptr();
        config.model_config.provider = strings[4].as_ptr();
        config.model_config.num_threads = 1;
        config.decoding_method = strings[5].as_ptr();
        config.enable_endpoint = 1;
        config.ctc_fst_decoder_config.max_active = 4;
        // SAFETY: all pointed-to strings remain owned until recognizer teardown.
        let recognizer = NonNull::new(unsafe { (api.create)(&config) }.cast_mut())
            .context("Sherpa could not load this streaming model")?;
        Ok(Self {
            stream: None,
            recognizer,
            api,
            _strings: strings,
            committed: String::new(),
            latest: String::new(),
            pending: None,
        })
    }

    fn stream(&self) -> Result<*const abi::OnlineStream> {
        self.stream
            .map(|s| s.as_ptr().cast_const())
            .context("No active Sherpa dictation")
    }

    fn snapshot(&mut self) -> Result<()> {
        let stream = self.stream()?;
        // SAFETY: recognizer and stream belong to the same loaded API and are live.
        let pointer = unsafe { (self.api.result)(self.recognizer.as_ptr(), stream) };
        if pointer.is_null() {
            bail!("Sherpa returned no recognition result");
        }
        let result = NativeJson(&self.api, pointer);
        #[derive(Deserialize)]
        struct Text {
            text: String,
        }
        // SAFETY: result JSON is valid until its RAII guard is dropped.
        let text: Text = serde_json::from_slice(unsafe { CStr::from_ptr(result.1) }.to_bytes())?;
        drop(result);
        let segment = text.text.trim();
        // SAFETY: same live handle pair as above; resetting preserves the stream object.
        let endpoint = unsafe { (self.api.endpoint)(self.recognizer.as_ptr(), stream) } != 0;
        let full = if endpoint {
            append_segment(&mut self.committed, segment);
            unsafe { (self.api.reset)(self.recognizer.as_ptr(), stream) };
            self.committed.clone()
        } else {
            let mut full = self.committed.clone();
            append_segment(&mut full, segment);
            full
        };
        if full != self.latest {
            self.latest = full.clone();
            self.pending = Some(full);
        }
        Ok(())
    }

    fn drain(&mut self) -> Result<()> {
        let stream = self.stream()?;
        // SAFETY: this engine exclusively owns both native handles.
        while unsafe { (self.api.ready)(self.recognizer.as_ptr(), stream) } != 0 {
            unsafe { (self.api.decode)(self.recognizer.as_ptr(), stream) };
            self.snapshot()?;
        }
        Ok(())
    }
}

fn append_segment(text: &mut String, segment: &str) {
    if !segment.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(segment);
    }
}

impl DictationEngine for SherpaEngine {
    fn start(&mut self) -> Result<()> {
        self.cancel();
        // SAFETY: recognizer remains loaded and owns this new stream.
        self.stream =
            NonNull::new(unsafe { (self.api.create_stream)(self.recognizer.as_ptr()) }.cast_mut());
        if self.stream.is_none() {
            bail!("Sherpa could not create a stream");
        }
        Ok(())
    }

    fn push_audio(&mut self, pcm: Vec<f32>) -> Result<()> {
        let count = i32::try_from(pcm.len())?;
        let stream = self.stream()?;
        // SAFETY: accept_waveform copies the samples during this call; pcm stays live.
        unsafe { (self.api.accept)(stream, SAMPLE_RATE, pcm.as_ptr(), count) };
        self.drain()
    }

    fn poll_partial(&mut self) -> Result<Option<String>> {
        Ok(self.pending.take())
    }

    fn finish(&mut self) -> Result<Transcription> {
        let stream = self.stream()?;
        let silence = [0.0f32; 4800];
        // SAFETY: exact official stop order: pad, input-finished, drain readiness.
        unsafe {
            (self.api.accept)(stream, SAMPLE_RATE, silence.as_ptr(), silence.len() as i32);
            (self.api.finished)(stream);
        }
        self.drain()?;
        self.snapshot()?;
        let text = self.latest.clone();
        self.cancel();
        Ok(Transcription {
            text,
            language: None,
        })
    }

    fn cancel(&mut self) {
        if let Some(stream) = self.stream.take() {
            // SAFETY: take guarantees one destruction, before its recognizer/DLL.
            unsafe { (self.api.destroy_stream)(stream.as_ptr()) };
        }
        self.committed.clear();
        self.latest.clear();
        self.pending = None;
    }

    fn is_streaming(&self) -> bool {
        true
    }
}

impl Drop for SherpaEngine {
    fn drop(&mut self) {
        self.cancel();
        // SAFETY: no stream remains; the DLL is still owned by self.api.
        unsafe { (self.api.destroy)(self.recognizer.as_ptr()) };
    }
}

/// Accelerated fixture evaluation, not a measurement of physical hotkey latency.
/// Runtime/model files must have externally supplied SHA256 pins before use.
pub async fn evaluate_fixture(
    dll: &Path,
    dll_sha256: &str,
    bundle: &Path,
    wav: &Path,
    download: bool,
) -> Result<serde_json::Value> {
    ModelManager::verify_sherpa_file(dll, dll_sha256)?;
    let paths = ModelManager::prepare_sherpa_bundle(bundle, download).await?;
    let mut reader = hound::WavReader::open(wav)?;
    let spec = reader.spec();
    if spec.channels != 1
        || spec.sample_rate != SAMPLE_RATE as u32
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
        || reader.duration() as usize > MAX_SAMPLES
    {
        bail!("Expected at most five minutes of 16 kHz mono PCM16 audio");
    }
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|sample| sample.map(|s| f32::from(s) / 32768.0))
        .collect::<std::result::Result<_, _>>()?;
    let load = Instant::now();
    let mut engine = SherpaEngine::load(dll, &paths)?;
    let load_ms = load.elapsed().as_secs_f64() * 1000.0;
    let total_samples = samples.len();
    let fed = std::cell::Cell::new(0usize);
    let feed = Instant::now();
    let mut first_partial_ms = None;
    let mut first_partial_audio_ms = None;
    let mut partial_count = 0;
    let mut partial_before_end = false;
    let chunks = samples.chunks(CHUNK_SAMPLES).map(|chunk| {
        fed.set(fed.get() + chunk.len());
        chunk.to_vec()
    });
    // The last request to the iterator establishes the simulated key-up boundary.
    let released = std::cell::Cell::new(None);
    let mut chunks = chunks;
    let chunks = std::iter::from_fn(|| {
        let next = chunks.next();
        if next.is_none() {
            released.set(Some(Instant::now()));
        }
        next
    });
    let result = run_engine(&mut engine, chunks, |partial| {
        if !partial.trim().is_empty() {
            first_partial_ms.get_or_insert_with(|| feed.elapsed().as_secs_f64() * 1000.0);
            first_partial_audio_ms.get_or_insert(fed.get() as f64 / 16.0);
            partial_count += 1;
            partial_before_end |= fed.get() < total_samples;
        }
    })?;
    let tail_ms = released
        .get()
        .context("No fixture end timestamp")?
        .elapsed()
        .as_secs_f64()
        * 1000.0;
    Ok(
        serde_json::json!({ "text": result.text, "audio_ms": total_samples as f64 / 16.0,
        "load_ms": load_ms, "first_partial_ms": first_partial_ms, "first_partial_audio_ms": first_partial_audio_ms,
        "tail_ms": tail_ms, "partial_count": partial_count, "partial_before_end": partial_before_end,
        "stream_mode": true, "fallback_used": false, "feed_mode": "accelerated_160ms_chunks",
        "runtime_sha256": dll_sha256.to_ascii_lowercase(), "model_manifest_sha256": paths.manifest_sha256,
        "runtime_version": engine.api.version, "onnxruntime_version": engine.api.onnx_version,
        "native_git_revision": engine.api.git_revision }),
    )
}

#[cfg(test)]
mod tests;
