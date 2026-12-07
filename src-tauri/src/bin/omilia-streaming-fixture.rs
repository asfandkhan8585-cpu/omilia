#[cfg(all(windows, target_arch = "x86_64"))]
fn main() {
    use clap::Parser;
    use std::path::PathBuf;
    #[derive(Parser)]
    struct Args {
        #[arg(long)]
        runtime: PathBuf,
        #[arg(long)]
        runtime_sha256: String,
        /// Directory containing model.json and its four checksummed assets.
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        wav: PathBuf,
        /// Fetch missing model assets using the ModelManager transport.
        #[arg(long)]
        download: bool,
        /// Feed the fixture at wall-clock speed through the M4 router/worker.
        #[arg(long)]
        paced: bool,
        /// Run the M5 native stop proof and this many warmed dictations (max 200).
        #[arg(long, default_value_t = 0, conflicts_with = "paced")]
        soak: usize,
    }
    let args = Args::parse();
    let result = (|| -> anyhow::Result<()> {
        if args.paced || args.soak > 0 {
            struct FixtureLogger;
            impl log::Log for FixtureLogger {
                fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
                    metadata.target().contains("transcription::sherpa")
                }
                fn log(&self, record: &log::Record<'_>) {
                    if self.enabled(record.metadata()) {
                        eprintln!("{} {}", record.level(), record.args());
                    }
                }
                fn flush(&self) {}
            }
            static LOGGER: FixtureLogger = FixtureLogger;
            log::set_logger(&LOGGER).map_err(|e| anyhow::anyhow!("Fixture logger: {e}"))?;
            log::set_max_level(log::LevelFilter::Debug);
            let root = args
                .bundle
                .parent()
                .ok_or_else(|| anyhow::anyhow!("Bundle requires an asset root"))?;
            anyhow::ensure!(
                root.join("runtime/sherpa-onnx-c-api.dll").canonicalize()?
                    == args.runtime.canonicalize()?,
                "Paced runtime must match asset root"
            );
            let pins: serde_json::Value =
                serde_json::from_slice(&std::fs::read(root.join("preparation.json"))?)?;
            anyhow::ensure!(
                pins["runtime_sha256"].as_str()
                    == Some(args.runtime_sha256.to_ascii_lowercase().as_str()),
                "Runtime SHA256 differs from preparation pin"
            );
            let report = if args.paced {
                omilia_app_lib::evaluate_sherpa_paced_fixture(root, &args.wav)?
            } else {
                omilia_app_lib::evaluate_sherpa_controller_fixture(root, &args.wav, args.soak)?
            };
            println!("{}", serde_json::to_string(&report)?);
            if args.soak > 0 {
                anyhow::ensure!(
                    report["passed"] == true,
                    "M5 native proof failed; inspect emitted report"
                );
            }
            return Ok(());
        }
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let report = runtime.block_on(omilia_app_lib::evaluate_sherpa_fixture(
            &args.runtime,
            &args.runtime_sha256,
            &args.bundle,
            &args.wav,
            args.download,
        ))?;
        println!("{}", serde_json::to_string(&report)?);
        Ok(())
    })();
    if let Err(error) = result {
        eprintln!("Streaming fixture failed: {error:#}");
        std::process::exit(1);
    }
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
fn main() {
    eprintln!("The dynamic Sherpa fixture backend currently supports Windows x64.");
    std::process::exit(2);
}
