use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug, Clone, Default)]
#[command(name = "omilia", about = "Omilia - Speech to Text")]
pub struct CliArgs {
    /// Start with the main window hidden
    #[arg(long)]
    pub start_hidden: bool,

    /// Disable the system tray icon
    #[arg(long)]
    pub no_tray: bool,

    /// Toggle transcription on/off (sent to running instance)
    #[arg(long)]
    pub toggle_transcription: bool,

    /// Toggle transcription with the current Raw/Clean setting (legacy alias)
    #[arg(long)]
    pub toggle_post_process: bool,

    /// Cancel the current operation (sent to running instance)
    #[arg(long)]
    pub cancel: bool,

    /// Enable debug mode with verbose logging
    #[arg(long)]
    pub debug: bool,

    /// Transcribe this WAV (16 kHz mono) headlessly and exit. Runs the same
    /// batch transcription path as the app — no microphone and no
    /// download (the model must already be installed). Long audio is still
    /// chunked at pauses, as in the app.
    #[arg(short = 'f', long, value_name = "WAV")]
    pub transcribe_file: Option<PathBuf>,

    /// Feed --transcribe-file through the live recording path at real-time
    /// speed, then finalize. No microphone, paste or settings changes.
    #[arg(long, requires = "transcribe_file")]
    pub incremental: bool,

    /// Include up to 256 timed overlay snapshots per headless incremental run.
    /// Only records the supplied fixture; never listens to microphone sessions.
    #[arg(long, requires_all = ["incremental", "json"])]
    pub partial_trace: bool,

    /// Installed TinyASR pack id for --transcribe-file.
    #[arg(long)]
    pub model: Option<String>,

    /// Explicit recognition language for a headless run; does not change settings.
    #[arg(long, requires = "transcribe_file", value_name = "CODE")]
    pub language: Option<String>,

    /// Compatibility flag: TinyASR exposes only its CPU device (index 0).
    #[arg(long, value_name = "N")]
    pub device_index: Option<usize>,

    /// List TinyASR CPU compute devices (with indices) and exit.
    #[arg(long)]
    pub list_devices: bool,

    /// List the available models (with ids) and exit. Pass an id to --model.
    /// Honors --json for machine-readable output.
    #[arg(long)]
    pub list_models: bool,

    /// Repeat the transcription N times (best_ms reports the fastest run).
    #[arg(long, value_name = "N")]
    pub repeat: Option<usize>,

    /// Emit --transcribe-file results as JSON.
    #[arg(long)]
    pub json: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_trace_requires_headless_incremental_json_mode() {
        assert!(CliArgs::try_parse_from(["omilia", "--partial-trace"]).is_err());
        assert!(CliArgs::try_parse_from([
            "omilia",
            "--partial-trace",
            "--incremental",
            "--transcribe-file",
            "fixture.wav",
        ])
        .is_err());
        let args = CliArgs::try_parse_from([
            "omilia",
            "--partial-trace",
            "--incremental",
            "--json",
            "--transcribe-file",
            "fixture.wav",
        ])
        .unwrap();
        assert!(args.partial_trace && args.incremental && args.json);
    }
}
