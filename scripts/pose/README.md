# Prepare the pose model

Use Python 3.12 for preparation. The server uses Rust and ONNX Runtime for
inference. It needs no Python installation or internet connection at runtime.

## Get the inputs

1. Download the annotations and the resized image archive from the
   [Amateur Drawings Dataset](https://github.com/facebookresearch/AnimatedDrawings#amateur-drawings-dataset).
   The archive is about 50 GB. Make space for both the archive and the extracted files.
   Extract it into a directory that contains `amateur_drawings/`.
2. Download the [YOLOv8n-pose checkpoint](https://github.com/ultralytics/assets/releases/download/v8.3.0/yolov8n-pose.pt).
3. Set up the training environment while online.

   ```sh
   python3.12 -m venv .venv-pose
   . .venv-pose/bin/activate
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
  --weights /path/to/yolov8n-pose.pt \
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
