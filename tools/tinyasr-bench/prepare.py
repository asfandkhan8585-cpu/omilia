"""Fetch only the pinned public benchmark assets into an explicit scratch dir.

Never run as part of the installer. This utility is optional and requires an
online connection; subsequent recognition does not.
"""
import argparse
import gzip
import hashlib
import json
import pathlib
import shutil
import subprocess
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "docs/evidence/tinyasr-native-bench.json"


def sha256(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def fetch(url, path, expected_sha256):
    if path.exists():
        if sha256(path) != expected_sha256:
            raise ValueError(f"existing file failed SHA-256: {path}")
        return
    staging = path.with_name(path.name + ".part")
    with urllib.request.urlopen(url, timeout=90) as source, staging.open("wb") as out:
        shutil.copyfileobj(source, out)
    if sha256(staging) != expected_sha256:
        raise ValueError(f"download failed SHA-256: {staging}")
    staging.replace(path)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=pathlib.Path, help="scratch directory for test files")
    parser.add_argument("--urdu", action="store_true", help="also fetch three FLEURS Urdu clips and convert with ffmpeg")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    evidence = json.loads(EVIDENCE.read_text(encoding="utf-8"))
    models = evidence["model_files"]
    for model in models["models"]:
        filename = pathlib.Path(model["model"]).name
        if filename.startswith("hi-mr-ur") and not args.urdu:
            continue
        path = args.output / filename
        unpacked = path.with_suffix("")
        fetch(
            f"https://huggingface.co/TelegramMessenger/TinyASR/resolve/{models['revision']}/{model['model']}",
            path, model["compressed_sha256"],
        )
        if not unpacked.exists():
            staging = unpacked.with_name(unpacked.name + ".part")
            with gzip.open(path, "rb") as compressed, staging.open("wb") as out:
                shutil.copyfileobj(compressed, out)
            if sha256(staging) != model["unpacked_sha256"]:
                raise ValueError(f"unpacked model failed SHA-256: {staging}")
            staging.replace(unpacked)
        if sha256(unpacked) != model["unpacked_sha256"]:
            raise ValueError(f"existing unpacked model failed SHA-256: {unpacked}")
        print(f"Verified {filename}", flush=True)
    if not args.urdu:
        return

    # Official FLEURS dataset viewer returns temporary authenticated asset
    # URLs. Verify revision, row ID, data hash before using any of these bytes.
    src = evidence["fleurs_source"]
    url = "https://datasets-server.huggingface.co/rows?dataset=google%2Ffleurs&config=ur_pk&split=test&offset=0&length=3"
    with urllib.request.urlopen(url, timeout=30) as response:
        response = json.load(response)
    refs = []
    for item, expected in zip(response["rows"], src["rows"], strict=True):
        row = item["row"]
        asset_url = row["audio"][0]["src"]
        if item["row_idx"] != expected["row"] or row["id"] != expected["id"]:
            raise ValueError("FLEURS row changed; don't compare against historical measurement")
        if src["dataset_revision"] not in asset_url:
            raise ValueError("FLEURS dataset revision changed")
        path = args.output / f"fleurs-ur-pk-test-{expected['row']}.wav"
        fetch(asset_url, path, expected["original_sha256"])
        converted = path.with_name(path.stem + "-pcm16.wav")
        if not converted.exists():
            subprocess.run(
                ["ffmpeg", "-nostdin", "-v", "error", "-n", "-i", str(path),
                 "-ar", "16000", "-ac", "1", "-c:a", "pcm_s16le", str(converted)],
                check=True,
            )
        refs.append({"row": expected["row"], "id": expected["id"],
                     "file": converted.name, "reference": row["transcription"]})
    (args.output / "fleurs-ur-references.json").write_text(
        json.dumps(refs, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )


if __name__ == "__main__":
    main()
