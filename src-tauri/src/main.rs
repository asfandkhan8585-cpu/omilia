// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::Parser;
use omilia_app_lib::CliArgs;

fn main() {
    omilia_app_lib::webkit_renderer::apply();

    // The transcription worker runs native TinyASR in isolation and never
    // touches Tauri, the regular CLI, or single-instance handling.
    if omilia_app_lib::engine_supervisor::is_worker_invocation() {
        std::process::exit(omilia_app_lib::engine_supervisor::run_worker());
    }

    let cli_args = CliArgs::parse();
    omilia_app_lib::run(cli_args)
}
