"""Compare actual old/new Rust cleanup source on the same synthetic corpus.

Run against a separate, unmodified baseline checkout at 7596cf8. Creates
and builds a small temporary Rust harness; it does not modify either checkout.
"""

import argparse
import hashlib
import json
import pathlib
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
AUDIO_TOOLKIT = pathlib.Path("src-tauri/src/audio_toolkit")
CORPUS = ROOT / "tests/fixtures/tinyasr-cleanup-comparison.json"
RUST = r'''
use compare_cleanup::{baseline, cleanup, text::OutputLanguageEvidence as E};
use serde_json::{json, Value};
use std::{hint::black_box, time::Instant};
type Rule = fn(&str, &E, &Option<Vec<String>>, bool) -> String;
fn bench(name: &str, rule: Rule, cases: &[Value]) -> Value {
    let mut ms = Vec::new();
    let mut correct = 0;
    let mut warm_errors = 0;
    let mut first_cases = 0;
    for case in cases {
        let input = case["input"].as_str().unwrap();
        let expected = case["expected"].as_str().unwrap();
        let language = case["language"].as_str()
            .map_or(E::Unknown, |l| E::ModelDetected(l.into()));
        first_cases += usize::from(rule(input, &language, &None, true) == expected);
        let _ = rule(input, &language, &None, true);
        correct += usize::from(rule(input, &language, &None, true) == expected);
        for _ in 0..100 {
            let start = Instant::now();
            let out = black_box(rule(input, &language, &None, true));
            ms.push(start.elapsed().as_secs_f64() * 1e3);
            warm_errors += usize::from(out != expected);
        }
    }
    ms.sort_by(f64::total_cmp);
    json!({"engine":name,"cases":cases.len(),"warm_exact":correct,
        "first_exact":first_cases,"iterations_per_case":100,
        "timed_mismatches":warm_errors,"p50_ms":ms[ms.len()/2],
        "p95_ms":ms[ms.len()*95/100]})
}
fn main() {
    let path = std::env::args_os().nth(1).expect("fixture path");
    let input = std::fs::read_to_string(path).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&input).unwrap();
    println!("{}", serde_json::to_string_pretty(&json!({
        "scope": "actual text rules only; release build, same process and corpus",
        "results": [
            bench("base-7596cf8", baseline::clean_final_text, &cases),
            bench("candidate", cleanup::clean_final_text, &cases)
        ]
    })).unwrap());
}
'''


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", required=True, type=pathlib.Path)
    args = parser.parse_args()
    baseline = args.baseline.resolve()
    current = ROOT / AUDIO_TOOLKIT
    earlier = baseline / AUDIO_TOOLKIT
    if digest(earlier / "text.rs") != digest(current / "text.rs"):
        parser.error("this comparison requires the unchanged shared text.rs helper")
    with tempfile.TemporaryDirectory(prefix="omilia-rules-") as directory:
        project = pathlib.Path(directory)
        (project / "src").mkdir()
        (project / "Cargo.toml").write_text(
            '[package]\nname = "compare-cleanup"\nversion = "0.1.0"\nedition = "2021"\n'
            '[dependencies]\nonce_cell = "=1.21.4"\nregex = "=1.13.2"\n'
            'natural = "=0.5.0"\nstrsim = "=0.11.1"\nserde_json = "=1.0.158"\n'
        )
        (project / "src/lib.rs").write_text(
            "\n".join(
                f"#[path = {json.dumps(str(path))}]\npub mod {name};"
                for name, path in (
                    ("text", current / "text.rs"),
                    ("cleanup", current / "cleanup.rs"),
                    ("baseline", earlier / "cleanup.rs"),
                )
            )
        )
        (project / "src/main.rs").write_text(RUST)
        result = json.loads(
            subprocess.check_output(
                [
                    "cargo", "run", "--release", "--manifest-path",
                    str(project / "Cargo.toml"), "--", str(CORPUS),
                ],
                text=True,
            )
        )
        result.update({
            "corpus_sha256": digest(CORPUS),
            "baseline_source_sha256": digest(earlier / "cleanup.rs"),
            "candidate_source_sha256": digest(current / "cleanup.rs"),
            "shared_text_source_sha256": digest(current / "text.rs"),
        })
        print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
