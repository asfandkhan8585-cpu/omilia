// Fails publication if a bundled model or retired ASR runtime is present.
// Accepts an extracted installer directory, or a dpkg/rpm listing for Linux.
import { readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { pathToFileURL } from "node:url";

export const requiredNotices = [
  "TinyASR-LICENSE.txt",
  "Silero-MIT.txt",
  "Omilia-LICENSE.txt",
  "Omilia-THIRD-PARTY-NOTICES.txt",
];

export function auditPackagePaths(paths) {
  const names = paths.map((path) => basename(path.replaceAll("\\", "/")));
  const forbidden = names.filter((name, index) => {
    return (
      /(?:^|\/)resources\/models\//iu.test(
        paths[index].replaceAll("\\", "/"),
      ) ||
      /\.(?:gguf|onnx|tzf|tlid|tpar|tflite|safetensors|pt|pth)(?:\.gz)?$/i.test(
        name,
      ) ||
      /^(?:tinylid|tinypar)\.bin(?:\.gz)?$/iu.test(name) ||
      /^(?:lib)?(?:ggml|transcribe|sherpa[-_]onnx|onnxruntime).*(?:\.dll|\.dylib|\.so(?:\.\d+)*)$/i.test(
        name,
      ) ||
      /^(?:vcomp140\.dll|omilia-streaming-fixture(?:\.exe)?)$/i.test(name) ||
      /(?:whisper|parakeet|silero|tinyasr|tinylid)[-_.].*\.(?:bin|model)(?:\.gz)?$/i.test(
        name,
      )
    );
  });
  const missing = requiredNotices.filter((name) => !names.includes(name));
  return { forbidden, missing };
}

function walk(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    return entry.isDirectory() ? walk(path) : [path];
  });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [rootOrFlag, listing] = process.argv.slice(2);
  if (!rootOrFlag || (rootOrFlag === "--listing" && !listing)) {
    throw new Error(
      "Usage: node tools/check-package-contents.mjs [--listing] <directory-or-listing>",
    );
  }
  const paths =
    rootOrFlag === "--listing"
      ? readFileSync(listing, "utf8")
          .split(/\r?\n/u)
          .filter(Boolean)
          // dpkg -c lists mode/owner/size/time then a path (and possibly a symlink target);
          // rpm -qpl emits just the path. The audited files' names contain no spaces.
          .map((line) => line.split(" -> ")[0].trim().split(/\s+/u).at(-1))
      : walk(rootOrFlag);
  const { forbidden, missing } = auditPackagePaths(paths);
  if (forbidden.length || missing.length) {
    console.error(
      "Unexpected bundled speech artifacts:",
      forbidden,
      "Missing legal notices:",
      missing,
    );
    process.exitCode = 1;
  } else {
    console.log(
      `PASS: ${paths.length} entries; no speech weights/legacy ASR runtime, all four legal notices present`,
    );
  }
}
