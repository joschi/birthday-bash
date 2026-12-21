#!/usr/bin/env python3
"""Train pose candidates and record evaluation and hardware checks."""

import argparse
from datetime import datetime, timezone
import fcntl
import json
import os
from pathlib import Path
import platform
import subprocess
import sys

from compare_previews import MODEL, archive_path, blind_review, compare, digest, load_sets, score_corrections, write_json
from prepare import set_detection_cutoff

SCRIPTS = Path(__file__).resolve().parent
PROJECT = SCRIPTS.parents[1]
TARGETS = {"macos-arm64": ("Darwin", "arm64"), "linux-x86_64": ("Linux", "x86_64")}


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


class Run:
    def __init__(self, path, config):
        self.path = path
        self.root = path.parent
        self.config = config
        self.binary = Path(config.get("binary", PROJECT / "target/release/birthday-bash"))
        if path.exists():
            self.status = read_json(path)
        else:
            assignments = config["hardware"]
            for target in TARGETS:
                if not isinstance(assignments.get(target), str) or not assignments[target].strip():
                    raise ValueError(f"Record an owner or test location for {target}")
            self.status = {
                "steps": {},
                "hardware": {target: {"owner_or_location": assignments[target], "state": "pending"}
                             for target in TARGETS},
            }

    def save(self):
        self.status["updated_at"] = datetime.now(timezone.utc).isoformat()
        write_json(self.path, self.status)

    def pin(self, key, value):
        prior = self.status.setdefault(key, value)
        if prior != value:
            raise ValueError(f"{key} changed. Use a new run with a fresh release set.")
        self.save()

    def step(self, name, action):
        self.status["current_stage"] = name
        steps = self.status["steps"]
        previous = steps.get(name, {})
        if previous.get("state") == "passed":
            return previous["result"]
        attempt = previous.get("attempt", 0) + 1
        entry = {"state": "running", "attempt": attempt}
        steps[name] = entry
        self.save()

        def progress(message):
            entry["progress"] = message
            self.save()

        try:
            result = action(attempt, progress)
        except (Exception, KeyboardInterrupt) as error:
            entry.update(state="failed", error=str(error) or type(error).__name__)
            self.save()
            raise
        entry.update(state="passed", result=result)
        self.save()
        return result

    def command(self, name, command, progress, env=None, stream=False):
        log = self.root / f"{name}.log"
        progress(f"See {log.name}")
        with log.open("w", encoding="utf-8") as output, subprocess.Popen(
            command, cwd=PROJECT, env=env, stdout=subprocess.PIPE if stream else output,
            stderr=subprocess.STDOUT, text=True,
        ) as process:
            try:
                if stream:
                    for line in process.stdout:
                        output.write(line)
                        output.flush()
                        progress(line.strip())
                if process.wait():
                    raise RuntimeError(f"Command failed. See {log}")
            finally:
                if process.poll() is None:
                    process.terminate()
        return {"log": log.name}

    def prepare(self, sets, excluded):
        if not os.access(self.binary, os.X_OK):
            raise ValueError(f"Build the release server before training: {self.binary}")
        config = self.config
        sizes = config["image_sizes"]
        if not sizes or len(set(sizes)) != len(sizes) or any(size not in range(32, 641, 32) for size in sizes):
            raise ValueError("Use distinct model input sizes in multiples of 32 from 32 to 640")
        sample_dir = self.root / "sample"
        inputs = {field: digest(Path(config[field])) for field in ("annotations", "baseline_paths", "weights")}
        self.pin("training_inputs", inputs)
        exclude_file = self.root / "evaluation-paths.txt"
        exclude_file.write_text("".join(f"{path}\n" for path in sorted(excluded)), encoding="utf-8")
        sample_manifest = sample_dir / "sample.json"
        stage = [
            sys.executable, "-u", str(SCRIPTS / "stage-sample.py"), "--annotations", config["annotations"],
            "--destination", str(sample_dir), "--baseline-paths", config["baseline_paths"],
            "--exclude-paths", str(exclude_file), "--size", str(config["sample_size"]),
            "--reserve-size", str(config["reserve_size"]), "--seed", str(config["seed"]),
        ]
        if "archive" in config:
            stage.extend(["--archive", config["archive"]])
        self.step("download", lambda attempt, progress: self.command(
            f"download-{attempt}", stage, progress, stream=True))
        training = read_json(sample_manifest)["train-validation"]
        training_paths = {row["file"] for row in training}
        if training_paths & excluded:
            raise ValueError("An evaluation Drawing is in the training sample")
        test_hashes = {row["sha256"] for rows in sets.values() for row in rows}
        images = sample_dir / "train-validation"
        for path in training_paths:
            if digest(images / path) in test_hashes:
                raise ValueError(f"An evaluation Drawing matches training file {path}")
        self.pin("sample_sha256", digest(sample_manifest))
        splits = None
        for size in sizes:
            def train(attempt, progress):
                work = self.root / f"train-{size}-{attempt}"
                assets = work / "export"
                command = [
                    sys.executable, str(SCRIPTS / "prepare.py"), "--annotations", config["annotations"],
                    "--images", str(images), "--sample-manifest", str(sample_manifest), "--weights", config["weights"],
                    "--work-dir", str(work), "--assets-dir", str(assets), "--image-size", str(size),
                ]
                for option in ("seed", "batch", "epochs", "device"):
                    command.extend([f"--{option}", str(config[option])])
                result = self.command(work.name, command, progress)
                return {**result, "assets": str(assets), "sha256": digest(assets / MODEL),
                        "splits_sha256": digest(work / "dataset/splits.json")}

            candidate = self.step(f"train-{size}", train)
            if splits is not None and candidate["splits_sha256"] != splits:
                raise ValueError("Candidate training and validation splits differ")
            splits = candidate["splits_sha256"]
            assets = Path(candidate["assets"])
            if digest(assets / MODEL) != candidate["sha256"]:
                raise ValueError(f"Export for {size} px changed")
            self.evaluate(f"calibration-{size}", assets, sets["calibration"])
        self.status["current_stage"] = "choose candidate on calibration set"
        self.save()

    def evaluate(self, name, assets, rows, review=False):
        self.pin("server_sha256", digest(self.binary))
        def evaluate(attempt, progress):
            directory = self.root / f"{name}-{attempt}"
            progress(f"Upload {len(rows)} Drawings with each model")
            report = compare(self.binary, Path(self.config["baseline_assets"]), assets, rows, directory)
            result = {"report": str(directory / "comparison.json"), "rig_selection_passed": report["rig_selection_passed"],
                      "candidate_sha256": report["model_sha256"]["candidate"]}
            if review and report["rig_selection_passed"] and report["paired_humanoid"]:
                blind_review(directory, report)
                result["review"] = str(directory / "review" / "counts.csv")
            return result

        return self.step(name, evaluate)

    def calibrate(self, assets, rows, cutoff):
        if cutoff is not None:
            import onnx

            if not 0.55 <= cutoff <= 1.0:
                raise ValueError("The model cutoff must be between 0.55 and 1.0")
            model_path = assets / MODEL
            name = f"cutoff-{cutoff}-{digest(model_path)}"

            def export(attempt, progress):
                destination = self.root / f"{name}-{attempt}"
                progress(f"Write calibrated model to {destination.name}")
                model = onnx.load(model_path)
                set_detection_cutoff(model, cutoff)
                onnx.checker.check_model(model)
                destination.mkdir()
                onnx.save(model, destination / MODEL)
                return {"assets": str(destination), "sha256": digest(destination / MODEL)}

            candidate = self.step(name, export)
            assets = Path(candidate["assets"])
            if digest(assets / MODEL) != candidate["sha256"]:
                raise ValueError("The calibrated export changed")
        self.evaluate(f"calibration-{digest(assets / MODEL)}", assets, rows)

    def release(self, assets, rows, corrections):
        if not os.access(self.binary, os.X_OK):
            raise ValueError(f"Build the release server before evaluation: {self.binary}")
        candidate = digest(assets / MODEL)
        if not any(name.startswith("calibration-") and step.get("result", {}).get("candidate_sha256") == candidate
                   for name, step in self.status["steps"].items()):
            raise ValueError("Compare this exact model on the calibration set before release evaluation")
        self.pin("release_model_sha256", candidate)
        result = self.evaluate("release", assets, rows, review=True)
        report_path = Path(result["report"])
        report = read_json(report_path)
        if corrections is not None:
            self.status["joint_review"] = score_corrections(
                report, corrections, read_json(report_path.with_name("review-key.json")))
        elif not report["paired_humanoid"]:
            self.status["joint_review"] = {"joint_corrections_passed": False}
        self.release_status()
        if self.status["release_state"] == "failed":
            raise ValueError(f"Candidate failed release evaluation. See {self.path}")

    def hardware(self, target, assets):
        if "release_model_sha256" not in self.status or digest(assets / MODEL) != self.status["release_model_sha256"]:
            raise ValueError("Use the model selected for this release evaluation")
        if (platform.system(), platform.machine()) != TARGETS[target]:
            raise ValueError(f"Run this check on {target}")
        if target == "linux-x86_64" and "avx2" not in Path("/proc/cpuinfo").read_text().split():
            raise ValueError("The Linux pose check requires AVX2")
        hardware = self.status["hardware"][target]
        hardware.update(state="running", machine=platform.node(), os=platform.platform())
        self.save()
        env = {**os.environ, "BIRTHDAY_BASH_POSE_MODEL": str((assets / MODEL).resolve())}
        try:
            result = self.step(f"pose-{target}", lambda attempt, progress: self.command(
                f"pose-{target}-{attempt}", ["make", "check-pose"], progress, env))
        except (Exception, KeyboardInterrupt):
            hardware.update(state="failed")
            self.save()
            raise
        hardware.update(state="passed", log=result["log"], model_sha256=self.status["release_model_sha256"])
        self.release_status()

    def release_status(self):
        result = self.status["steps"].get("release", {}).get("result", {})
        review = self.status.get("joint_review", {})
        if result.get("rig_selection_passed") is False or review.get("joint_corrections_passed") is False:
            state = "failed"
        elif not (result.get("rig_selection_passed") and review.get("joint_corrections_passed")):
            state = "pending joint review"
        elif any(check["state"] != "passed" for check in self.status["hardware"].values()):
            state = "pending hardware checks"
        else:
            state = "passed"
        self.status["release_state"] = state
        self.status["current_stage"] = "release verification"
        self.save()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("config", type=Path)
    parser.add_argument("--phase", choices=("prepare", "calibration", "release", "hardware"), default="prepare")
    parser.add_argument("--candidate-assets", type=Path)
    parser.add_argument("--corrections", type=Path)
    parser.add_argument("--cutoff", type=float)
    parser.add_argument("--target", choices=TARGETS)
    args = parser.parse_args()
    if args.phase != "prepare" and args.candidate_assets is None:
        parser.error("--candidate-assets is required for calibration, release, and hardware checks")
    if args.phase == "hardware" and not args.target:
        parser.error("--target is required for hardware checks")
    if args.cutoff is not None and args.phase != "calibration":
        parser.error("--cutoff is available only in the calibration phase")
    if args.corrections is not None and args.phase != "release":
        parser.error("--corrections is available only in the release phase")
    config = read_json(args.config)
    for field in ("binary", "annotations", "weights", "baseline_assets", "baseline_paths",
                  "calibration_manifest", "release_manifest"):
        if field in config:
            config[field] = str(Path(config[field]).resolve())
    root = Path(config["run_dir"]).resolve()
    root.mkdir(parents=True, exist_ok=True)
    with (root / ".run.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        run = Run(root / "status.json", config)
        run.pin("config_sha256", digest(args.config))
        run.status.pop("last_error", None)
        run.status["current_stage"] = f"validate {args.phase} inputs"
        run.save()
        try:
            if args.phase == "hardware":
                run.hardware(args.target, args.candidate_assets)
            else:
                calibration, release = (Path(config[f"{name}_manifest"]) for name in ("calibration", "release"))
                sets = load_sets(calibration, release)
                excluded = {source for rows in sets.values() for row in rows if (source := archive_path(row))}
                baseline_paths = Path(config["baseline_paths"])
                if excluded.intersection(baseline_paths.read_text(encoding="utf-8").splitlines()):
                    raise ValueError("An evaluation Drawing was used by the baseline")
                run.pin("manifest_sha256", {"calibration": digest(calibration), "release": digest(release)})
                run.pin("baseline_paths_sha256", digest(baseline_paths))
                run.pin("baseline_model_sha256", digest(Path(config["baseline_assets"]) / MODEL))
                if args.phase in ("prepare", "calibration") and "release_model_sha256" in run.status:
                    raise ValueError("Release evaluation already started. Use a fresh release set for a new candidate.")
                if args.phase == "prepare":
                    run.prepare(sets, excluded)
                elif args.phase == "calibration":
                    run.calibrate(args.candidate_assets, sets["calibration"], args.cutoff)
                else:
                    run.release(args.candidate_assets, sets["release"], args.corrections)
        except (Exception, KeyboardInterrupt) as error:
            run.status["last_error"] = str(error) or type(error).__name__
            run.save()
            raise


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError) as error:
        raise SystemExit(str(error)) from error
