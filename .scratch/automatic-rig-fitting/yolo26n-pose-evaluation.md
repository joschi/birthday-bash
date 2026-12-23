# Evaluate YOLO26n-pose

Compare YOLO26n-pose with the current YOLOv8n-pose model and a YOLOv8n-pose
model with the same training budget. Use the same split of 5,000 Drawings
for both training runs. Use 320 px inputs, seed 42, 24 epochs, and batches
of 16.

Use the previous 60 cases for calibration. Freeze the 60 release cases
before training. The release set contains 40 humanoid Drawings, including
11 narrow stick figures, and 20 negative cases. The negative cases include
three animal Drawings from the Amateur Drawings Dataset, 11 generated
animal Drawings, and six generated blank uploads.

Choose the confidence cutoff on the calibration set. Record the SHA-256
digest of each export before the release check. Report missed and incorrect
Humanoid Rigs separately. For each comparison, count joint corrections on
the release Drawings where both models select a Humanoid Rig. Use anonymous
previews. Count each joint that needs a drag once. Count a joint if it misses
the visible anatomy or puts a visible limb in the wrong position. Include a
hidden joint only if its position affects the fit of a visible limb.

The candidate qualifies for release if it needs fewer joint corrections
than the current model and increases neither Rig error count. It must also
pass `make check-pose` on macOS arm64 and Linux x86_64 with AVX2. Use the
same ONNX export for both checks. The latency limit is 50 ms per Drawing
after warm-up.

Keep the single ONNX model and offline inference from
[ADR 0001](../../docs/adr/0001-yolo-pose-onnx-over-mar.md). Allow a decoder
change if the export requires a different output format.

## Run record

- Train on an Apple M1 Pro with MPS, Python 3.12.16, PyTorch 2.16.0, and
  Ultralytics 8.4.251.
- Use the YOLO26n-pose checkpoint from the Ultralytics `v8.4.0` asset
  release. The pretrained export has shape `[1, 56, 2100]` at 320 px. The
  existing Rust decoder processed two calibration uploads with this export.
- Export the raw pose tensor with `nms=None`. In this version of
  Ultralytics, `nms=False` selects the end-to-end output when the model
  supports it.
- Test cutoffs from 0.55 through 0.85 in steps of 0.05 on the calibration
  set. Minimize increases in the two error counts against the current model.
  Break ties with the total number of correct selections, then with fewer
  incorrect Humanoid Rigs, then with the lower cutoff.
- The frozen release manifest has SHA-256 digest
  `dc918ce3062aae896c4be0fa4218bbf5f4a730ad5d33b5b67757317121fcfdc2`.

## Release set results

The two training runs used identical split files. Calibration selected
0.70 for matched YOLOv8n-pose and 0.75 for YOLO26n-pose.

| Model | Cutoff | Correct of 60 | Missed Humanoid Rigs | Incorrect Humanoid Rigs | Missed narrow stick figures of 11 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Current YOLOv8n-pose | 0.55 | 26 | 20 | 14 | 7 |
| Matched YOLOv8n-pose | 0.70 | 31 | 21 | 8 | 5 |
| YOLO26n-pose | 0.75 | 34 | 20 | 6 | 5 |

| Comparison | Paired Drawings | YOLOv8n-pose corrections | YOLO26n-pose corrections |
| --- | ---: | ---: | ---: |
| Current model | 18 | 45 | 12 |
| Matched training | 17 | 16 | 18 |

YOLO26n-pose passed all three quality checks against the current model.
One reviewer counted corrections from 55 anonymous previews. All incorrect
Humanoid Rigs came from animal Drawings. The set includes generated animals
and blank uploads.

The selected YOLO26n-pose export is at
`data/pose-yolo26/calibration/yolo26/0.75/assets/drawn_humanoid_pose.onnx`.
Its SHA-256 digest is
`031fe31877cd4355532e441d3218becca932c9545e7e04bb6d282c786d3cf737`.
The case lists and review counts are in `data/pose-yolo26/release-results/`.

## Hardware checks

All three models passed the four pose tests on an Apple M1 Pro with
macOS 27.3.1. The table shows the time per Drawing after warm-up.

| Model | Minimum | Maximum |
| --- | ---: | ---: |
| Current YOLOv8n-pose | 6.55 ms | 8.16 ms |
| Matched YOLOv8n-pose | 5.41 ms | 10.30 ms |
| YOLO26n-pose | 5.52 ms | 11.16 ms |

The maintainer approved release of this export with only the macOS hardware
results. The Linux x86_64 AVX2 check was skipped for this release.
