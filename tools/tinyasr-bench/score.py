"""Word-error rate from the adapter-only harness's recorded output."""
import argparse
import ast
import json
import pathlib
import re
import unicodedata


def normalize(text):
    return "".join(
        " " if unicodedata.category(c).startswith("P") or c.isspace() else c
        for c in unicodedata.normalize("NFC", text.casefold())
        if unicodedata.category(c) not in ("Mn", "Me")
    ).split()


def errors(reference, hypothesis):
    row = list(range(len(hypothesis) + 1))
    for i, expected in enumerate(reference, 1):
        new = [i]
        for j, actual in enumerate(hypothesis, 1):
            new.append(min(row[j] + 1, new[j-1] + 1, row[j-1] + (expected != actual)))
        row = new
    return row[-1]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("log", type=pathlib.Path)
    parser.add_argument("references", type=pathlib.Path)
    args = parser.parse_args()
    log = args.log.read_text(encoding="utf-8")
    refs = [normalize(x["reference"]) for x in json.loads(args.references.read_text(encoding="utf-8"))]
    count = sum(map(len, refs))
    for label, pattern in [
        ("Batch", r"^batch_ms=.*? batch=(.*)$"),
        ("Stream", r"^first_partial=.*? final=(.*)$"),
    ]:
        hypotheses = re.findall(pattern, log, re.M)
        if len(hypotheses) != len(refs):
            raise ValueError("fixture count differs from the reference manifest")
        counts = [errors(ref, normalize(ast.literal_eval(hyp)))
                  for ref, hyp in zip(refs, hypotheses, strict=True)]
        print(f"{label}: {counts} = {sum(counts)}/{count} words, {sum(counts)/count:.2%} WER")


if __name__ == "__main__":
    main()
