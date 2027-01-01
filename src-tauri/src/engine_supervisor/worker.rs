//! The worker process: the isolated TinyASR recognition engine. Owns
//! the model, session and stream, and serves [`Request`]s until the parent
//! closes its stdin.
//!
//! A dedicated thread reads stdin so the parent's writes never block, and
//! the worker exits the moment the parent goes away, even if hung.

use super::protocol::{
    read_message, write_message, DeviceInfo, DeviceSelector, LoadedInfo, Request, Response,
};
use super::protocol::{Capabilities, RunOptions, StreamText, StreamUpdate, Task, Transcript};
use super::LOG_LEVEL_ENV;
use crate::tinyasr_engine::{Engine, Session};
use log::{error, LevelFilter, Log, Metadata, Record};
use std::fs::File;
use std::io::{self, BufReader, Write};
use std::path::Path;
use std::sync::mpsc;
use std::thread;
/// Prefix on worker log lines so the parent can tell them apart from raw
/// native output (e.g. a `native assertion` message right before an abort).
pub(super) const LOG_LINE_PREFIX: &str = "\u{1}";

/// A request as handed from the stdin reader to the main loop.
struct Incoming {
    request: Request,
    pcm: Vec<f32>,
}

pub fn run() -> i32 {
    // The worker owns the per-run engine scratch, so it needs the same glibc
    // tuning as the app (#1792). Before anything allocates.
    crate::memory::init_allocator();
    #[cfg(unix)]
    ignore_app_signals();
    #[cfg(target_os = "linux")]
    set_process_name();
    // Take the real stdout for the protocol before any native code runs, and
    // point fd 1 at stderr: native runtimes may write to stdout, and any stray
    // byte there would corrupt the protocol stream.
    let protocol_out = match take_stdout_for_protocol() {
        Ok(file) => file,
        Err(e) => {
            eprintln!("transcribe worker: failed to claim stdout: {e}");
            return 2;
        }
    };
    init_logger();

    let (requests_tx, requests) = mpsc::channel();
    if let Err(e) = thread::Builder::new()
        .name("transcribe-worker-in".into())
        .spawn(move || read_requests(requests_tx))
    {
        error!("Failed to start the request reader: {}", e);
        return 2;
    }

    inject_fault("init", false);

    let mut output = protocol_out;
    let mut session: Option<(Engine, LoadedInfo)> = None;

    while let Ok(Incoming { request, pcm }) = requests.recv() {
        let finished_run = matches!(request, Request::Run { .. });
        let response = match request {
            Request::Hello { list_devices } => Response::Hello {
                devices: list_devices.then(|| {
                    inject_fault("list", false);
                    vec![DeviceInfo::cpu()]
                }),
            },
            Request::Load {
                path,
                vad_path,
                backend: _,
                device,
            } => {
                // Free any previous model first to avoid holding two at once.
                drop(session.take());
                match load(&path, &vad_path, device) {
                    Ok(loaded) => {
                        let info = loaded.1.clone();
                        session = Some(loaded);
                        Response::Loaded(info)
                    }
                    Err(e) => Response::Error(e),
                }
            }
            Request::Run { options } => match session.as_mut() {
                Some((session, info)) => {
                    inject_fault("run", info.on_gpu);
                    match language_for(session, &options).and_then(|language| {
                        session
                            .transcribe_with_context(
                                &language,
                                &pcm,
                                &options
                                    .vocabulary
                                    .iter()
                                    .map(String::as_str)
                                    .collect::<Vec<_>>(),
                            )
                            .map(|text| Transcript {
                                text,
                                language: Some(language),
                            })
                            .map_err(|error| error.to_string())
                    }) {
                        Ok(transcript) => Response::Transcript(transcript),
                        Err(error) => Response::Error(error),
                    }
                }
                None => not_loaded(),
            },
            Request::StreamBegin { run, stream: _ } => match session.as_mut() {
                Some((session, _)) => match language_for(session, &run).and_then(|language| {
                    session
                        .session(&language)
                        .map(|mut stream| {
                            stream.set_context_phrases(
                                &run.vocabulary
                                    .iter()
                                    .map(String::as_str)
                                    .collect::<Vec<_>>(),
                            );
                            (stream, language)
                        })
                        .map_err(|e| e.to_string())
                }) {
                    Ok((stream, language)) => {
                        if write_message(&mut output, &Response::Ok, None).is_err() {
                            return 1;
                        }
                        if let Err(e) = serve_stream(stream, &requests, &mut output, language) {
                            error!("Protocol write failed during stream: {}", e);
                            return 1;
                        }
                        crate::memory::trim_freed_memory();
                        continue;
                    }
                    Err(e) => Response::Error(e.to_string()),
                },
                None => not_loaded(),
            },
            Request::Feed | Request::Finalize { .. } | Request::StreamReset => {
                Response::Error("no active stream".to_string())
            }
        };
        if let Err(e) = write_message(&mut output, &response, None) {
            error!("Protocol write failed: {}", e);
            return 1;
        }
        // After the reply, so it never delays the transcript.
        if finished_run {
            drop(pcm);
            crate::memory::trim_freed_memory();
        }
    }
    // Unreachable in practice: the reader exits the process on EOF.
    0
}

/// The stdin reader. Forwards requests to the main loop, and ends the
/// process when the parent closes stdin (unload, quit, or the parent died).
/// Cancels never reach the worker: the parent kills it instead. `_exit`
/// skips C++ static destructors, so a model still alive at that point can't
/// trip ggml-metal's teardown asserts, and the OS reclaims its CPU and GPU
/// memory.
fn read_requests(requests: mpsc::Sender<Incoming>) -> ! {
    let mut input = BufReader::new(io::stdin().lock());
    loop {
        match read_message::<Request>(&mut input) {
            Ok(Some((request, pcm))) => {
                if requests.send(Incoming { request, pcm }).is_err() {
                    exit_now(1);
                }
            }
            Ok(None) => exit_now(0),
            Err(e) => {
                error!("Protocol read failed: {}", e);
                exit_now(1);
            }
        }
    }
}

fn exit_now(code: i32) -> ! {
    let _ = io::stderr().flush();
    // SAFETY: `_exit` only ends the process; nothing runs afterwards.
    unsafe { libc::_exit(code) }
}

/// Serve requests against an active stream until it is finalized or reset.
fn serve_stream(
    mut stream: Session<'_>,
    requests: &mpsc::Receiver<Incoming>,
    output: &mut impl Write,
    language: String,
) -> io::Result<()> {
    let mut previous = String::new();
    let mut revision: i32 = 0;
    let mut samples: u64 = 0;
    while let Ok(Incoming { request, pcm }) = requests.recv() {
        let (response, done) = match request {
            Request::Feed => {
                inject_fault("feed", false);
                samples = samples.saturating_add(pcm.len() as u64);
                let full = stream.push(&pcm);
                let changed = full != previous;
                if changed {
                    revision = revision.saturating_add(1);
                    previous = full.clone();
                }
                let duration_ms = (samples / 16) as i64;
                // Adapter exposes a full mutable preview, not stable timestamps.
                // All preview is tentative; never invent committed audio timings.
                let update = StreamUpdate {
                    revision,
                    input_received_ms: duration_ms,
                    buffered_ms: duration_ms,
                    tentative_changed: changed,
                    ..Default::default()
                };
                let text = changed.then(|| StreamText {
                    full: full.clone(),
                    tentative: full,
                    committed: String::new(),
                });
                (Response::Fed { update, text }, false)
            }
            Request::Finalize { want_language } => {
                inject_fault("finalize", false);
                let full = stream.finish();
                let duration_ms = (samples / 16) as i64;
                let update = StreamUpdate {
                    revision: revision.saturating_add(1),
                    input_received_ms: duration_ms,
                    audio_committed_ms: duration_ms,
                    committed_changed: true,
                    tentative_changed: !previous.is_empty(),
                    ..Default::default()
                };
                (
                    Response::Finalized {
                        update,
                        text: StreamText {
                            committed: full.clone(),
                            full,
                            tentative: String::new(),
                        },
                        language: want_language.then(|| language.clone()),
                    },
                    true,
                )
            }
            Request::StreamReset => (Response::Ok, true),
            _ => (
                Response::Error("a stream is active; finalize or reset it first".to_string()),
                false,
            ),
        };
        write_message(output, &response, None)?;
        if done {
            break;
        }
    }
    Ok(())
}

fn not_loaded() -> Response {
    Response::Error("no model loaded".to_string())
}

fn language_for(engine: &Engine, options: &RunOptions) -> Result<String, String> {
    if options.task != Task::Transcribe || options.target_language.is_some() {
        return Err("TinyASR does not translate".into());
    }
    let languages = engine.languages();
    let normalize = |s: &str| s.to_ascii_lowercase().replace('_', "-");
    match options.language.as_deref() {
        Some(code) => languages
            .into_iter()
            .find(|language| normalize(language) == normalize(code))
            .ok_or_else(|| format!("Loaded pack does not support {code}")),
        None => Err("Select one language before starting TinyASR".into()),
    }
}

fn load(
    path: &Path,
    vad_path: &Path,
    selector: DeviceSelector,
) -> Result<(Engine, LoadedInfo), String> {
    if matches!(selector, DeviceSelector::Index(index) if index != 0) {
        return Err("TinyASR has one CPU device (index 0)".into());
    }
    inject_fault("load", false);
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(4);
    let engine = Engine::load(path, vad_path, threads)
        .map_err(|e| format!("Failed to load TinyASR pack: {e}"))?;
    let info = LoadedInfo {
        arch: "tinyasr".into(),
        variant: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        backend: "CPU".into(),
        device: "TinyASR CPU".into(),
        on_gpu: false,
        capabilities: Capabilities {
            languages: engine.languages(),
            supports_streaming: true,
            supports_translate: false,
            supports_language_detect: false,
        },
        supports_initial_prompt: false,
        supports_long_form: true,
        supports_vocabulary: true,
    };
    Ok((engine, info))
}

/// Debug-build fault injection for exercising crash/hang recovery:
/// `OMILIA_WORKER_FAULT=<abort|segv|hang>@<init|list|load|run|feed|finalize>`
/// (`abort` is what `native assertion` ends in, `segv` a real invalid memory write)
/// (`init` is backend registration, before the hello). With `OMILIA_WORKER_FAULT_ONCE=<marker
/// path>` it fires only in the first worker to reach that stage (the marker
/// file records that it fired). With `OMILIA_WORKER_FAULT_GPU_ONLY=1` it fires
/// only on a GPU (backend init and device listing count as GPU work unless
/// the worker is CPU-only), so recovery on CPU can succeed.
#[cfg(debug_assertions)]
fn inject_fault(stage: &str, on_gpu: bool) {
    let Ok(spec) = std::env::var("OMILIA_WORKER_FAULT") else {
        return;
    };
    let Some((kind, at)) = spec.split_once('@') else {
        return;
    };
    if at != stage {
        return;
    }
    if !on_gpu && std::env::var_os("OMILIA_WORKER_FAULT_GPU_ONLY").is_some() {
        return;
    }
    if let Some(marker) = std::env::var_os("OMILIA_WORKER_FAULT_ONCE") {
        if std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&marker)
            .is_err()
        {
            return;
        }
    }
    eprintln!("injected fault: {kind} at {stage}");
    match kind {
        "abort" => std::process::abort(),
        // SAFETY: deliberately crash the worker with a real invalid memory
        // write, as a faulting driver does: SIGSEGV on Unix, an access
        // violation on Windows (where raising SIGSEGV only exits with code
        // 3). On Unix, restore the default disposition first so Rust's
        // stack-overflow handler doesn't get involved.
        "segv" => unsafe {
            #[cfg(unix)]
            libc::signal(libc::SIGSEGV, libc::SIG_DFL);
            std::ptr::write_volatile(std::ptr::null_mut::<u32>(), 1);
        },
        "hang" => loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        },
        _ => {}
    }
}

#[cfg(not(debug_assertions))]
fn inject_fault(_stage: &str, _on_gpu: bool) {}

/// Logs go to stderr as `\x01LEVEL\ttarget\tmessage` lines; the parent
/// re-logs them at the same level.
struct StderrLogger;

impl Log for StderrLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let message = record.args().to_string();
        let mut stderr = io::stderr().lock();
        for line in message.lines() {
            let _ = writeln!(
                stderr,
                "{LOG_LINE_PREFIX}{}\t{}\t{}",
                record.level(),
                record.target(),
                line
            );
        }
    }

    fn flush(&self) {
        let _ = io::stderr().flush();
    }
}

fn init_logger() {
    static LOGGER: StderrLogger = StderrLogger;
    let level = std::env::var(LOG_LEVEL_ENV)
        .ok()
        .and_then(|v| v.parse::<LevelFilter>().ok())
        .unwrap_or(LevelFilter::Info);
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(level);
    }
}

/// SIGUSR2 toggles transcription in the app (and WebKitGTK uses SIGUSR1).
/// Aimed at Omilia by name, e.g. the README's `pkill -USR2 -n omilia`, one
/// can reach this worker instead, and its default action would kill it.
#[cfg(unix)]
fn ignore_app_signals() {
    // SAFETY: setting a signal's disposition to SIG_IGN has no preconditions.
    unsafe {
        libc::signal(libc::SIGUSR1, libc::SIG_IGN);
        libc::signal(libc::SIGUSR2, libc::SIG_IGN);
    }
}

/// Started from /proc/self/exe, the kernel names this process "exe". Name it
/// as Omilia's, but not `omilia`: `pkill`/`killall` match names case-sensitively,
/// so `pkill -USR2 -n omilia` keeps reaching the app, never this newer process.
#[cfg(target_os = "linux")]
fn set_process_name() {
    // SAFETY: PR_SET_NAME copies a NUL-terminated name of up to 16 bytes.
    unsafe {
        libc::prctl(libc::PR_SET_NAME, c"Omilia-worker".as_ptr());
    }
}

#[cfg(unix)]
fn take_stdout_for_protocol() -> io::Result<File> {
    use std::os::fd::FromRawFd;
    // SAFETY: plain fd duplication; the new fd is owned by the returned File.
    unsafe {
        let fd = libc::dup(libc::STDOUT_FILENO);
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        if libc::dup2(libc::STDERR_FILENO, libc::STDOUT_FILENO) < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(File::from_raw_fd(fd))
    }
}

#[cfg(windows)]
fn take_stdout_for_protocol() -> io::Result<File> {
    use std::os::windows::io::FromRawHandle;
    // Native code writes through the CRT's fd 1, so redirect that one. The
    // protocol uses the OS handle behind a CRT duplicate of the original.
    // SAFETY: CRT fd duplication; the duplicate's handle is owned by the File
    // for the rest of the process.
    unsafe {
        let fd = libc::dup(1);
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        if libc::dup2(2, 1) < 0 {
            return Err(io::Error::last_os_error());
        }
        let handle = libc::get_osfhandle(fd);
        if handle == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(File::from_raw_handle(handle as _))
    }
}
