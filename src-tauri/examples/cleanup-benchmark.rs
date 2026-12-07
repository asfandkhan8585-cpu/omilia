//! Offline text-only benchmark. Run before/after on the identical corpus.
use omilia_app_lib::audio_toolkit::{cleanup::clean_final_text, OutputLanguageEvidence};
use serde::Deserialize;
use serde_json::json;
use std::hint::black_box;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct Case {
    input: String,
    expected: String,
    language: Option<String>,
    category: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cases: Vec<Case> = serde_json::from_str(include_str!("../../tests/fixtures/cleanup.json"))?;
    let mut times = Vec::new();
    let mut results = Vec::new();
    for case in &cases {
        let language = case
            .language
            .as_ref()
            .map_or(OutputLanguageEvidence::Unknown, |l| {
                OutputLanguageEvidence::ModelDetected(l.clone())
            });
        let process = || clean_final_text(&case.input, &language, &None, true);
        let cold = Instant::now();
        let first = process();
        let cold_us = cold.elapsed().as_secs_f64() * 1e6;
        // The bounded facade may return raw while its cache is still cold.
        // Warm outside timing, then count every measured wrong/raw result.
        let warm = Instant::now();
        let mut warmup_calls = 0;
        while process() != case.expected && warm.elapsed() < Duration::from_secs(2) {
            warmup_calls += 1;
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut timed_mismatches = 0;
        for _ in 0..100 {
            let start = Instant::now();
            let output = black_box(process());
            times.push(start.elapsed().as_secs_f64() * 1e6);
            timed_mismatches += usize::from(output != case.expected);
        }
        let actual = process();
        results.push(
            json!({"input":case.input,"expected":case.expected,"actual":actual,
            "category":case.category,"exact":actual == case.expected,"cold_us":cold_us,
            "first_output":first,"first_exact":first == case.expected,
            "warmup_calls":warmup_calls,"timed_mismatches":timed_mismatches}),
        );
    }
    times.sort_by(f64::total_cmp);
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "scope":"synthetic text-only, excludes ASR/loading/paste", "iterations_per_case":100,
            "cases":cases.len(),"exact":results.iter().filter(|r|r["exact"] == true).count(),
            "p50_us":times[times.len()/2], "p95_us":times[times.len()*95/100],
            "max_us":times.last(),"results":results
        }))?
    );
    Ok(())
}
