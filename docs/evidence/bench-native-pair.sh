#!/usr/bin/env bash
# Optional, Linux x86_64 proof only. No application source or installs changed.
set -euo pipefail
repo=$(cd -- "$(dirname -- "$0")/../.." && pwd)
assets=$(cd -- "${1:?Supply a directory prepared by tools/tinyasr-bench/prepare.py --urdu}" && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/omilia-paired-native.XXXXXX")
printf 'Scratch output: %s\n' "$work"
cd "$work"
curl --fail --location --silent --show-error --max-time 120 -o native.tar.gz https://github.com/handy-computer/transcribe.cpp/releases/download/v0.4.0/transcribe-native-0.4.0-linux-x86_64-cpu-vulkan.tar.gz
curl --fail --location --silent --show-error --max-time 120 -o transcribe_cpp-0.4.0-py3-none-any.whl https://github.com/handy-computer/transcribe.cpp/releases/download/v0.4.0/transcribe_cpp-0.4.0-py3-none-any.whl
curl --fail --location --silent --show-error --max-time 120 -o whisper-tiny-Q8_0.gguf https://huggingface.co/handy-computer/whisper-tiny-gguf/resolve/6687f30c99641ee265df421e582354adbc8848fc/whisper-tiny-Q8_0.gguf
sha256sum --check <<'SHA'
f229adb9018bb7e33042137f92942022a5d76bfc5e16efd7a11cc9b115e86ea2  native.tar.gz
c6dd091848006c7881d46b4066aa687782f49302c4253c0cb45396976cb0abcd  transcribe_cpp-0.4.0-py3-none-any.whl
325b9c7997cd1eff81ef709d55766565e71be696130cc3a3d444713798706834  whisper-tiny-Q8_0.gguf
SHA
# Stage exactly the verified CPU libraries; don't load Vulkan.
python3 - <<'PY_STAGE'
from pathlib import Path, PurePosixPath
import tarfile, zipfile
root = Path.cwd()
native = root / "cpu-native"
native.mkdir()
with tarfile.open("native.tar.gz", "r:gz") as archive:
    for member in archive:
        name = PurePosixPath(member.name).name
        if name in {"libtranscribe.so", "libggml-base.so", "libggml.so", "contract.json"} or (name.startswith("libggml-cpu-") and name.endswith(".so")):
            if not member.isfile():
                raise ValueError(f"not a regular file: {name}")
            with archive.extractfile(member) as source, (native / name).open("wb") as target:
                target.write(source.read())
wheel = root / "python-api"
wheel.mkdir()
with zipfile.ZipFile(root / "transcribe_cpp-0.4.0-py3-none-any.whl") as package:
    for name in package.namelist():
        target = (wheel / name).resolve()
        if not target.is_relative_to(wheel):
            raise ValueError(f"path escapes scratch: {name}")
        if not name.endswith("/"):
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(package.read(name))
PY_STAGE
# Verify all exact fixtures and native model paths before benchmarking.
python3 - "$repo" "$assets" <<'PY_CHECK'
import hashlib, json, pathlib, sys
repo, assets = map(pathlib.Path, sys.argv[1:])
evidence = json.loads((repo / "docs/evidence/tinyasr-paired-native-batch.json").read_text())
def check(path, digest):
    with path.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != digest:
            raise ValueError(f"fixture/model SHA-256 differs: {path}")
for name, info in evidence["new"]["audio_models"].items():
    check(assets / name, info["sha256"])
for lang, results in evidence["cases"].items():
    for case in results["new"]["cases"]:
        path = (repo / "tests/fixtures" if lang == "en" else assets) / case["fixture"]
        check(path, case["input_sha256"])
PY_CHECK
cat > old_batch.py <<'PY_OLD'
from pathlib import Path
import array, json, resource, sys, time, wave, statistics
import transcribe_cpp as tc
model,lang,*paths=sys.argv[1:]
def read_pcm(path):
    with wave.open(path,'rb') as f:
        assert (f.getframerate(),f.getnchannels(),f.getsampwidth(),f.getcomptype())==(16000,1,2,'NONE')
        samples=array.array('h',f.readframes(f.getnframes()))
        if sys.byteorder!='little': samples.byteswap()
        return array.array('f',(x/32768.0 for x in samples))
t=time.perf_counter()
with tc.Model(model,backend='cpu') as m:
    assert m.backend.lower()=='cpu',m.backend
    with m.session(n_threads=2) as session:
        load=(time.perf_counter()-t)*1000
        out={'native_version':tc.native_version(),'native_commit':tc.native_commit(),'backend':m.backend,'threads':2,'load_ms':load,'cases':[]}
        for path in paths:
            pcm=read_pcm(path)
            durations=[];texts=[]
            for _ in range(3):
                t=time.perf_counter(); text=session.run(pcm,task='transcribe',language=lang).text
                durations.append((time.perf_counter()-t)*1000);texts.append(text)
            out['cases'].append({'fixture':Path(path).name,'audio_seconds':len(pcm)/16000,'batch_ms_trials':durations,'median_ms':statistics.median(durations),'stable':len(set(texts))==1,'text':texts[-1]})
        out['peak_rss_kib']=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
print(json.dumps(out,ensure_ascii=False,indent=2))
PY_OLD
mkdir -p new-batch/src
python3 - "$repo" <<'PY_CARGO'
import json, pathlib, sys
repo = pathlib.Path(sys.argv[1])
p = pathlib.Path("new-batch")
(p / "Cargo.toml").write_text(
    '[package]\nname="omilia-isolated-batch-pair"\nversion="0.0.1"\nedition="2021"\n'
    '[dependencies]\nanyhow="=1.0.102"\nhound="=3.5.1"\nserde_json="=1.0.149"\n'
    'tinyasr={path='+json.dumps(str(repo / "src-tauri/vendor/tinyasr"))+'}\n'
)
(p / "src/main.rs").write_text('#![allow(dead_code)]\n#[path = '+json.dumps(str(repo / "src-tauri/src/tinyasr_engine.rs"))+']\nmod adapter;\n')
PY_CARGO
cat >> new-batch/src/main.rs <<'RS_NEW'
use std::{path::Path,time::Instant};
use anyhow::Result;
fn main()->Result<()>{
    let args:Vec<_>=std::env::args().collect();
    let t=Instant::now();
    let engine=adapter::Engine::load(Path::new(&args[1]),Path::new(&args[2]),2)?;
    let load=t.elapsed().as_secs_f64()*1000.;
    let mut cases=Vec::new();
    for p in &args[4..]{
        let reader=hound::WavReader::open(p)?;
        let spec=reader.spec();assert_eq!((spec.sample_rate,spec.channels,spec.bits_per_sample,spec.sample_format),(16000,1,16,hound::SampleFormat::Int));
        let pcm:Vec<f32>=reader.into_samples::<i16>().map(|x|x.map(|x|x as f32/32768.)).collect::<std::result::Result<_,_>>()?;
        let mut trials=Vec::new();let mut texts=Vec::new();
        for _ in 0..3{
            let t=Instant::now();let text=engine.transcribe(&args[3],&pcm)?;
            trials.push(t.elapsed().as_secs_f64()*1000.);texts.push(text);
        }
        let mut ordered=trials.clone();ordered.sort_by(f64::total_cmp);
        cases.push(serde_json::json!({"fixture":Path::new(p).file_name().unwrap().to_string_lossy(),"audio_seconds":pcm.len() as f64/16000.,"batch_ms_trials":trials,"median_ms":ordered[1],"stable":texts.windows(2).all(|w|w[0]==w[1]),"text":texts.last()}));
    }
    let status=std::fs::read_to_string("/proc/self/status")?;
    let rss=status.lines().find(|s|s.starts_with("VmHWM:")).unwrap().split_whitespace().nth(1).unwrap().parse::<u64>()?;
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({"threads":2,"backend":"CPU","api":tinyasr::version(),"load_ms":load,"peak_rss_kib":rss,"cases":cases}))?);
    Ok(())
}
RS_NEW
cargo build --manifest-path new-batch/Cargo.toml --release --target-dir "$work/target"
new="$work/target/release/omilia-isolated-batch-pair"
export TRANSCRIBE_LIBRARY="$work/cpu-native/libtranscribe.so"
export LD_LIBRARY_PATH="$work/cpu-native"
export PYTHONPATH="$work/python-api"
timeout 100 python3 old_batch.py "$work/whisper-tiny-Q8_0.gguf" en "$repo"/tests/fixtures/synthetic-{05,30,60}s.wav > old-en.json 2> old-en.log
timeout 100 "$new" "$assets/en-ru-uk.tzf" "$assets/silero_vad.onnx" en "$repo"/tests/fixtures/synthetic-{05,30,60}s.wav > new-en.json 2> new-en.log
timeout 100 python3 old_batch.py "$work/whisper-tiny-Q8_0.gguf" ur "$assets"/fleurs-ur-pk-test-{0,1,2}-pcm16.wav > old-ur.json 2> old-ur.log
timeout 100 "$new" "$assets/hi-mr-ur.tzf" "$assets/silero_vad.onnx" ur "$assets"/fleurs-ur-pk-test-{0,1,2}-pcm16.wav > new-ur.json 2> new-ur.log
# Exact existing scoring algorithm, no external transcripts copied into the repo.
python3 - "$repo" "$assets" <<'PY_SCORE'
import json, pathlib, runpy, sys
repo, assets = map(pathlib.Path, sys.argv[1:])
scorer = runpy.run_path(str(repo / "tools/tinyasr-bench/score.py"))
normalize, errors = scorer["normalize"], scorer["errors"]
for lang, refs_path in (("en", repo / "docs/evidence/m1-batch-baseline.json"), ("ur", assets / "fleurs-ur-references.json")):
    refs = {x.get("fixture") or x.get("file"): normalize(x["reference"]) for x in json.loads(refs_path.read_text())}
    for engine in ("old", "new"):
        result = json.loads(pathlib.Path(f"{engine}-{lang}.json").read_text())
        count, err, medians = 0, 0, []
        for case in result["cases"]:
            ref = refs[case["fixture"]]
            count += len(ref)
            err += errors(ref, normalize(case["text"]))
            medians.append(round(case["median_ms"], 2))
        print(f"{engine} {lang}: {err}/{count} words, {err / count:.2%} WER; median batch ms={medians}, peak process RSS={result['peak_rss_kib']} KiB")
PY_SCORE
printf 'Raw timing output is in %s\n' "$work"
