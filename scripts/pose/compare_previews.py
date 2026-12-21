#!/usr/bin/env python3
"""Compare Rig selection through the upload preview API."""

import argparse
from contextlib import contextmanager
import csv
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import random
import select
import subprocess
import tempfile
from time import monotonic
from urllib.error import HTTPError
from urllib.request import Request, urlopen

HUMANOID = "humanoid"
NON_HUMANOID = "non-humanoid"
MODEL = "drawn_humanoid_pose.onnx"
LISTENING = "Birthday Bash server listening on http://0.0.0.0:"


def digest(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def write_json(path, value):
    pending = path.with_suffix(".tmp")
    pending.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
    pending.replace(path)


def load_manifest(path):
    rows = json.loads(path.read_text(encoding="utf-8"))
    seen_names = set()
    seen_hashes = set()
    seen_sources = set()
    classes = set()
    for row in rows:
        name = row["case"]
        if not re.fullmatch(r"[a-zA-Z0-9_-]+", name) or name in seen_names:
            raise ValueError(f"{path}: invalid or repeated case ID {name}")
        seen_names.add(name)
        expected = row["expected"]
        if expected not in (HUMANOID, NON_HUMANOID):
            raise ValueError(f"{path}: invalid expected class for {name}")
        classes.add(expected)
        file = (path.parent / row["file"]).resolve()
        if not file.is_relative_to(path.parent.resolve()):
            raise ValueError(f"{path}: case {name} must use a file inside the manifest directory")
        if file.suffix.lower() not in (".jpg", ".jpeg", ".png"):
            raise ValueError(f"{path}: case {name} must use a JPEG or PNG file")
        checksum = digest(file)
        if checksum != row["sha256"] or checksum in seen_hashes:
            raise ValueError(f"{path}: changed or repeated Drawing for {name}")
        seen_hashes.add(checksum)
        source = archive_path(row)
        if source:
            if source in seen_sources:
                raise ValueError(f"{path}: repeated archive Drawing {source}")
            seen_sources.add(source)
        row["file"] = file
    if classes != {HUMANOID, NON_HUMANOID}:
        raise ValueError(f"{path}: include humanoid and non-humanoid Drawings")
    return rows


def archive_path(row):
    source = row.get("source", "")
    return source if source.startswith("amateur_drawings/") else None


def load_sets(calibration, release):
    sets = {"calibration": load_manifest(calibration), "release": load_manifest(release)}
    hashes = [{row["sha256"] for row in rows} for rows in sets.values()]
    sources = [{source for row in rows if (source := archive_path(row))} for rows in sets.values()]
    if hashes[0] & hashes[1] or sources[0] & sources[1]:
        raise ValueError("Calibration and release contain the same Drawing")
    return sets


@contextmanager
def preview_server(binary, assets):
    with tempfile.TemporaryDirectory(prefix="pose-preview-") as directory:
        root = Path(directory)
        with (root / "server.log").open("w+b") as log, subprocess.Popen(
            [str(binary.resolve()), "--assets-dir", str(assets.resolve()), "--data-dir", str(root / "state"),
             "--port", "0"],
            stdout=subprocess.PIPE, stderr=log, bufsize=0,
        ) as process:
            try:
                deadline = monotonic() + 30
                while select.select([process.stdout], [], [], max(0, deadline - monotonic()))[0]:
                    line = process.stdout.readline().decode()
                    if not line or monotonic() >= deadline:
                        break
                    if line.startswith(LISTENING):
                        yield f"http://127.0.0.1:{int(line.removeprefix(LISTENING))}"
                        return
                log.seek(0)
                raise RuntimeError(f"Preview server failed to start: {log.read().decode(errors='replace')}")
            finally:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()


def upload(base, path, checksum):
    boundary = "PoseComparison"
    mime = "image/png" if path.suffix.lower() == ".png" else "image/jpeg"
    header = (f'--{boundary}\r\nContent-Disposition: form-data; name="drawing"; '
              f'filename="drawing.{path.suffix.lower().lstrip(".")}"\r\nContent-Type: {mime}\r\n\r\n')
    drawing = path.read_bytes()
    if sha256(drawing).hexdigest() != checksum:
        raise ValueError(f"Drawing changed: {path}")
    body = header.encode() + drawing + f"\r\n--{boundary}--\r\n".encode()
    request = Request(base + "/api/previews?update_character=false", data=body,
                      headers={"Content-Type": f"multipart/form-data; boundary={boundary}"})
    try:
        with urlopen(request, timeout=30) as response:
            preview = json.load(response)
    except HTTPError as error:
        if error.code == 422:
            return {"rig_type": "rejected"}, None
        raise
    if preview["rig_type"] not in (HUMANOID, "wobble"):
        raise ValueError(f"Unexpected default Rig {preview['rig_type']}")
    with urlopen(base + preview["texture_url"], timeout=30) as response:
        return preview, response.read()


def capture(binary, assets, rows, directory):
    results = {}
    directory.mkdir(parents=True, exist_ok=True)
    with preview_server(binary, assets) as base:
        for index, row in enumerate(rows, 1):
            preview, texture = upload(base, row["file"], row["sha256"])
            name = row["case"]
            preview_file = directory / f"{index:03}.png"
            if texture is not None:
                preview_file.write_bytes(texture)
            preview = {key: preview[key] for key in ("rig_type", "bones", "uncertain_joints") if key in preview}
            if texture is not None:
                preview["texture"] = preview_file.name
            results[name] = preview
    return results


def score(rows, baseline, candidate):
    cases = {row["case"]: row["expected"] for row in rows}
    metrics = {}
    for model, results in (("baseline", baseline), ("candidate", candidate)):
        missed = [name for name, kind in cases.items() if kind == HUMANOID and results[name]["rig_type"] != HUMANOID]
        false = [name for name, kind in cases.items() if kind != HUMANOID and results[name]["rig_type"] == HUMANOID]
        metrics[model] = {"correct": len(cases) - len(missed) - len(false), "missed_humanoid": missed,
                          "false_humanoid": false}
    paired = [name for name, kind in cases.items() if kind == HUMANOID and
              baseline[name]["rig_type"] == candidate[name]["rig_type"] == HUMANOID]
    return {"drawings": len(cases), "humanoid_drawings": sum(kind == HUMANOID for kind in cases.values()),
            "rig_selection_passed": metrics["candidate"]["correct"] >= metrics["baseline"]["correct"],
            "models": metrics, "paired_humanoid": paired}


def blind_review(output, report):
    from PIL import Image, ImageDraw

    directory = output / "review"
    directory.mkdir()
    captures = json.loads((output / "previews.json").read_text(encoding="utf-8"))
    shuffled = [(model, case) for case in report["paired_humanoid"] for model in captures]
    random.Random(4242).shuffle(shuffled)
    key = {f"{index:03}": pair for index, pair in enumerate(shuffled, 1)}
    for identifier, (model, case) in key.items():
        preview = captures[model][case]
        with Image.open(output / model / preview["texture"]) as texture:
            image = Image.new("RGBA", texture.size, "white")
            image.alpha_composite(texture.convert("RGBA"))
        draw = ImageDraw.Draw(image)
        positions = [tuple(bone["position"]) for bone in preview["bones"]]
        width = max(1, round(max(image.size) / 210))
        for bone, position in zip(preview["bones"], positions):
            if bone["parent"] is not None:
                draw.line((positions[bone["parent"]], position), fill="#303d75", width=width)
        radius = width * 2
        for bone, (x, y) in zip(preview["bones"], positions):
            fill = "#ff795f" if bone["name"] in preview["uncertain_joints"] else "#ffcb63"
            draw.ellipse((x - radius, y - radius, x + radius, y + radius), fill=fill, outline="#303d75")
        image.save(directory / f"{identifier}.png")
    write_json(output / "review-key.json", key)
    with (directory / "counts.csv").open("w", newline="", encoding="utf-8") as template:
        writer = csv.writer(template)
        writer.writerow(("preview", "corrections"))
        writer.writerows((identifier, "") for identifier in key)


def score_corrections(report, path, key):
    totals = {"baseline": 0, "candidate": 0}
    expected = {(model, case) for case in report["paired_humanoid"] for model in totals}
    if len(key) != len(expected) or {tuple(pair) for pair in key.values()} != expected:
        raise ValueError("Joint review key does not match the paired Humanoid Drawings")
    seen = set()
    with path.open(newline="", encoding="utf-8") as source:
        for row in csv.DictReader(source):
            identifier = row["preview"]
            if identifier in seen or identifier not in key:
                raise ValueError(f"Unexpected joint review preview: {identifier}")
            seen.add(identifier)
            model, _ = key[identifier]
            value = row.get("corrections") or ""
            if not value.isdecimal() or not 0 <= int(value) <= 17:
                raise ValueError(f"Invalid correction count for {identifier}")
            totals[model] += int(value)
    if not key or seen != set(key):
        raise ValueError("Review every paired Humanoid Drawing")
    return {"joint_corrections": totals, "joint_corrections_passed": totals["candidate"] < totals["baseline"]}


def compare(binary, baseline, candidate, rows, output):
    models = {"baseline": baseline, "candidate": candidate}
    model_hashes = {name: digest(assets / MODEL) for name, assets in models.items()}
    server_hash = digest(binary)
    captures = {name: capture(binary, assets, rows, output / name) for name, assets in models.items()}
    if digest(binary) != server_hash or any(digest(assets / MODEL) != model_hashes[name] for name, assets in models.items()):
        raise ValueError("A model or the server changed during preview comparison")
    write_json(output / "previews.json", captures)
    report = score(rows, **captures)
    report["model_sha256"] = model_hashes
    report["server_sha256"] = server_hash
    write_json(output / "comparison.json", report)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--calibration", type=Path, required=True)
    parser.add_argument("--release", type=Path, required=True)
    parser.add_argument("--set", choices=("calibration", "release"), required=True)
    parser.add_argument("--baseline-assets", type=Path, required=True)
    parser.add_argument("--candidate-assets", type=Path, required=True)
    parser.add_argument("--binary", type=Path, default=Path("target/release/birthday-bash"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = load_sets(args.calibration, args.release)[args.set]
    args.output.mkdir(parents=True, exist_ok=False)
    report = compare(args.binary, args.baseline_assets, args.candidate_assets, rows, args.output)
    print(json.dumps(report, indent=2))
    if not report["rig_selection_passed"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
