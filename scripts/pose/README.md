# Prepare the pose model

Use Python 3.15 for preparation. The server uses Rust and ONNX Runtime for
inference. It needs no Python installation or internet connection at runtime.

## Get the inputs

1. Download the annotations and the resized image archive from the
   [Amateur Drawings Dataset](https://github.com/facebookresearch/AnimatedDrawings#amateur-drawings-dataset).
   The archive is about 50 GB. Make space for both the archive and the extracted files.
   Extract it into a directory that contains `amateur_drawings/`.
2. Download the [YOLO26n-pose checkpoint](https://github.com/ultralytics/assets/releases/download/v8.4.0/yolo26n-pose.pt).
3. Set up the training environment while online.

   ```sh
   python3.15 -m venv data/pose-venv-3.15
   . data/pose-venv-3.15/bin/activate
   python -m pip install -r scripts/pose/requirements.txt
   ```

The dataset is MIT-licensed. Ultralytics distributes the checkpoint and its
training tools under AGPL-3.0 or a commercial license. Follow the
[Ultralytics license terms](https://www.ultralytics.com/license) before
redistributing a fine-tuned model.

## Convert, train, and export offline

Run from the repo root. Use an unused work directory for each run.

```sh
python scripts/pose/prepare.py \
  --annotations /path/to/amateur_drawings_annotations.json \
  --images /path/to/extracted-archive \
  --weights /path/to/yolo26n-pose.pt \
  --work-dir /path/to/pose-iteration \
  --subset-size 512 --device mps --batch 8 --epochs 10
```

The subset is sampled by Drawing aspect ratio and bounding-box coverage. The
seed controls selection and the train/validation split. The links point to
the extracted Drawings. Each label contains a normalized box and 17 COCO
keypoints, with visibility preserved.

- Omit `--subset-size` to use the full dataset. The script excludes the test
  Drawing from training and validation.
- Add `--allow-partial` with `--subset-size` to use files from a partial extraction.
- Use `--convert-only` to inspect labels and the split before training.
- Use `--device cpu` on a CPU or a CUDA device number such as `--device 0` on a
  CUDA machine. MPS requires a Metal-enabled Python process on Apple silicon.
- Use `--assets-dir` to choose another export directory. The default destination
  is `assets/drawn_humanoid_pose.onnx`. Treat a small subset model as an iteration
  artifact until it passes the golden test.
- Use `--min-detection-confidence` to store a cutoff measured for that model in
  the ONNX export. The detector uses `0.55` when the export has no cutoff.

## Stream a fixed sample

Use `stage-sample.py` to read the resized archive online and keep only the
selected files. Supply one archive path per line in `--baseline-paths` for
all Drawings that the baseline model used for training or validation.
The download can reconnect after a read error. A new process reads the archive
from the start and keeps the selected files already saved.

```sh
python scripts/pose/stage-sample.py \
  --annotations /path/to/amateur_drawings_annotations.json \
  --destination data/pose-5000 --baseline-paths /path/to/baseline-paths.txt \
  --size 5000 --reserve-size 100
```

Use `--images data/pose-5000/train-validation` and
`--sample-manifest data/pose-5000/sample.json` in `prepare.py`. The test
reserve excludes both the baseline archive paths and the new sample.
Choose the test Drawings from this reserve before training. Each run writes
its Drawing IDs and archive paths to `dataset/splits.json`.

Use the same sample and seed for each input size. Give each run its own
`--work-dir` and `--assets-dir` so each ONNX export has a separate path.

## Compare and record a pose run

Build the server with `cargo build --release --bin birthday-bash`. Run the
commands below from the repository root with the pose Python environment.

Prepare two manifests, one for calibration and one for release evaluation.
Each is a JSON list with both humanoid and non-humanoid Drawings. File paths
are relative to the manifest and must stay inside its directory. Set `source`
to the archive path for Drawings from Meta, including copies and conversions.
Give each Drawing a unique case ID and record its SHA-256 digest.

```json
[
  {"case": "stick-01", "file": "stick.png", "expected": "humanoid", "sha256": "<digest>"},
  {"case": "dog-01", "file": "dog.png", "expected": "non-humanoid", "sha256": "<digest>"}
]
```

Use the calibration set to choose the model and cutoff. Use the release set
to check that choice. Include narrow stick figures and non-humanoid Drawings
that could produce false Humanoid Rigs. Give the run these inputs in a JSON
file. Paths in this file are relative to the repository root.

```json
{
  "run_dir": "data/pose-run",
  "annotations": "data/pose-inputs/annotations.json",
  "weights": "data/pose-inputs/yolo26n-pose.pt",
  "baseline_assets": "assets",
  "baseline_paths": "data/pose-inputs/baseline-paths.txt",
  "calibration_manifest": "data/pose-inputs/calibration/manifest.json",
  "release_manifest": "data/pose-inputs/release/manifest.json",
  "sample_size": 5000,
  "reserve_size": 100,
  "seed": 42,
  "image_sizes": [320, 512],
  "epochs": 24,
  "batch": 16,
  "device": "mps",
  "hardware": {
    "macos-arm64": "<owner or Apple silicon test location>",
    "linux-x86_64": "<owner or physical Linux AVX2 test location>"
  }
}
```

1. Run `python scripts/pose/run.py config.json`. This validates both manifests,
   streams the sample, trains the candidates on the same splits, and compares
   their upload previews on the calibration set. Read `status.json` in the
   run directory for progress, logs, model digests, and check results. Repeat
   the command with the same configuration to resume. The archive scan starts
   from the beginning after a process restart. It keeps files already saved.
2. Select the candidate and fix its cutoff using calibration results. To test a
   cutoff without retraining, run `python scripts/pose/run.py config.json --phase calibration
   --candidate-assets CANDIDATE_DIR --cutoff VALUE`. Use the export path in
   `status.json` for the chosen cutoff. Omit `--cutoff` to compare an existing
   export. The report lists missed Humanoid Rigs and false Humanoid Rigs by case.
3. Run `python scripts/pose/run.py config.json --phase release --candidate-assets CANDIDATE_DIR`.
   This binds the release set to that model digest for this run. If Rig selection
   passes, review the anonymous preview images in the recorded review directory.
   Count each joint that needs a drag once. Fill in `counts.csv` for the same
   humanoid Drawings on both models. Repeat the command with `--corrections COUNTS.csv`.
   The candidate must select the correct Rig at least as often and need fewer
   corrections on those Drawings. If evaluation changes the model or cutoff,
   make a new run with fresh release Drawings.
4. On each release machine run `python scripts/pose/run.py config.json --phase hardware
   --target TARGET --candidate-assets CANDIDATE_DIR`. Use `macos-arm64` and
   `linux-x86_64` on their respective hardware. Copy the config, `status.json`
   and the selected export to the other machine if necessary. Bring back the
   updated `status.json` and check log before the next check.
   A release passes when Rig selection, joint review, and both hardware checks pass.

## Verify the model

```sh
make check-pose
```

Run the test on both an Apple M1 and Linux x86_64 with AVX2. ONNX Runtime
tries CoreML on macOS arm64 and uses its CPU provider for unsupported
operations. On Linux, it uses the CPU provider and detects the supported CPU
instructions. The detector test warms the session, then measures each inference with
letterboxing and output decoding. It checks the box location, keypoints,
and rejection of a blank and non-humanoid Drawing. The upload test checks
Rig selection through the server. Set
`BIRTHDAY_BASH_POSE_MODEL` to test an export in a different directory.
