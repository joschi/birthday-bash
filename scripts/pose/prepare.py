#!/usr/bin/env python3
"""Convert the Amateur Drawings Dataset and export a local pose model."""

import argparse
from collections import defaultdict
import json
import math
import os
from pathlib import Path
import random
import shutil
import tempfile

COCO_KEYPOINTS = (
    "nose left_eye right_eye left_ear right_ear left_shoulder right_shoulder "
    "left_elbow right_elbow left_wrist right_wrist left_hip right_hip "
    "left_knee right_knee left_ankle right_ankle"
).split()
FLIP_INDEX = [0, 2, 1, 4, 3, 6, 5, 8, 7, 10, 9, 12, 11, 14, 13, 16, 15]
GOLDEN_DRAWING_ID = 2841


def stratified_order(groups, rng):
    """Interleave groups in proportion to their size."""
    ranked = []
    for stratum, group in groups.items():
        rng.shuffle(group)
        ranked.extend(((index + 0.5) / len(group), rng.random(), stratum, item)
                      for index, item in enumerate(group))
    return [(stratum, item) for _, _, stratum, item in sorted(ranked)]


def select_drawings(args, excluded_paths=(), included_ids=None):
    with args.annotations.open(encoding="utf-8") as source:
        data = json.load(source)
    categories = [category["id"] for category in data["categories"]
                  if category.get("keypoints") == COCO_KEYPOINTS]
    if len(categories) != 1:
        raise ValueError("Expected one category with 17 COCO keypoints")

    annotations = defaultdict(list)
    for annotation in data["annotations"]:
        if annotation["category_id"] == categories[0] and not annotation.get("iscrowd"):
            annotations[annotation["image_id"]].append(annotation)

    groups = defaultdict(list)
    missing = 0
    golden_path = next((drawing["file_name"] for drawing in data["images"]
                        if drawing["id"] == GOLDEN_DRAWING_ID), None)
    excluded_paths = set(excluded_paths) | {golden_path}
    for drawing in sorted(data["images"], key=lambda item: item["id"]):
        if drawing["file_name"] in excluded_paths:
            continue
        if included_ids is not None and drawing["id"] not in included_ids:
            continue
        poses = annotations[drawing["id"]]
        if not poses:
            continue
        path = args.images / drawing["file_name"]
        if args.allow_partial and not path.is_file():
            missing += 1
            continue
        width, height = drawing["width"], drawing["height"]
        aspect = width / height
        orientation = "portrait" if aspect < 0.85 else "landscape" if aspect > 1.15 else "square"
        # Meta scales the longest side to at most 512 pixels.
        scale = min(1.0, 512 / max(width, height))
        largest = max(pose["bbox"][2] * pose["bbox"][3] for pose in poses)
        coverage = largest / (width * height * scale ** 2)
        stratum = orientation, min(3, max(0, int(coverage * 4)))
        groups[stratum].append((drawing["id"], path, poses))

    rng = random.Random(args.seed)
    selected = stratified_order(groups, rng)
    count = args.subset_size if args.subset_size is not None else len(selected)
    if not 2 <= count <= len(selected):
        raise ValueError(f"Expected 2 to {len(selected)} available Drawings, got {count}")
    selected = selected[:count]

    # Sample validation across the selected strata.
    validation_groups = defaultdict(list)
    for stratum, item in selected:
        validation_groups[stratum].append(item)
    validation_count = min(count - 1, max(1, round(count * 0.15)))
    validation = {item[0] for _, item in
                  stratified_order(validation_groups, rng)[:validation_count]}
    if missing:
        print(f"Partial archive: {missing} annotated Drawings unavailable", flush=True)
    return [item for _, item in selected], validation


def normalize(value, limit):
    return min(1.0, max(0.0, value / limit))


def yolo_label(annotation, width, height):
    x, y, box_width, box_height = annotation["bbox"]
    points = annotation["keypoints"]
    if len(points) != 51 or not all(math.isfinite(value) for value in [x, y, box_width, box_height, *points]):
        raise ValueError(f"Invalid annotation {annotation['id']}")
    left, top = normalize(x, width), normalize(y, height)
    right, bottom = normalize(x + box_width, width), normalize(y + box_height, height)
    if not (left < right and top < bottom):
        raise ValueError(f"Empty bounding box in annotation {annotation['id']}")
    box = [(left + right) / 2, (top + bottom) / 2, right - left, bottom - top]
    label = ["0", *(f"{value:.8f}" for value in box)]
    for px, py, visibility in zip(points[::3], points[1::3], points[2::3]):
        if visibility not in (0, 1, 2):
            raise ValueError(f"Invalid visibility in annotation {annotation['id']}")
        if visibility:
            label.extend([f"{normalize(px, width):.8f}", f"{normalize(py, height):.8f}", str(int(visibility))])
        else:
            label.extend(["0", "0", "0"])
    return " ".join(label)


def convert(args):
    from PIL import Image

    requested = None
    if args.sample_manifest:
        sample = json.loads(args.sample_manifest.read_text(encoding="utf-8"))["train-validation"]
        requested = {item["id"]: item["file"] for item in sample}
        if len(requested) != len(sample) or len(set(requested.values())) != len(sample):
            raise ValueError("The sample manifest contains repeated IDs or paths")
    selected, validation = select_drawings(args, included_ids=requested)
    if requested is not None:
        actual = {drawing_id: source.relative_to(args.images).as_posix() for drawing_id, source, _ in selected}
        if actual != requested:
            raise ValueError("Training sample differs from the sample manifest")
    dataset = args.work_dir / "dataset"
    if dataset.exists():
        raise ValueError(f"Dataset directory already exists: {dataset}")
    args.work_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.work_dir) as temporary:
        stage = Path(temporary) / "dataset"
        for split in ("train", "val"):
            (stage / "images" / split).mkdir(parents=True)
            (stage / "labels" / split).mkdir(parents=True)
        manifest = {"train": [], "val": []}
        for drawing_id, source, poses in selected:
            split = "val" if drawing_id in validation else "train"
            with Image.open(source) as drawing:
                width, height = drawing.size
            if max(width, height) > 512:
                raise ValueError(f"Use Meta's resized archive. Drawing exceeds 512 pixels: {source}")
            labels = [yolo_label(pose, width, height) for pose in poses]
            (stage / "images" / split / f"{drawing_id}{source.suffix.lower()}").symlink_to(source)
            (stage / "labels" / split / f"{drawing_id}.txt").write_text(
                "\n".join(labels) + "\n", encoding="utf-8"
            )
            manifest[split].append({"id": drawing_id, "file": source.relative_to(args.images).as_posix()})
        (stage / "splits.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        (stage / "pose.yaml").write_text(
            f"path: {json.dumps(str(dataset))}\n"
            "train: images/train\nval: images/val\nnames: {0: humanoid}\n"
            f"kpt_shape: [17, 3]\nflip_idx: {FLIP_INDEX}\n",
            encoding="utf-8",
        )
        stage.rename(dataset)
    print(f"Converted {len(selected) - len(validation)} train and {len(validation)} validation Drawings", flush=True)
    return dataset / "pose.yaml"


def set_detection_cutoff(graph, confidence):
    import onnx

    if not 0.55 <= confidence <= 1.0:
        raise ValueError("The model cutoff must be between 0.55 and 1.0")
    onnx.helper.set_model_props(graph, {
        **{item.key: item.value for item in graph.metadata_props},
        "birthday_bash_min_detection_confidence": str(confidence),
    })


def train_and_export(args, dataset):
    config_dir = args.work_dir / "ultralytics"
    config_dir.mkdir(exist_ok=True)
    os.environ["YOLO_OFFLINE"] = "true"
    os.environ["YOLO_CONFIG_DIR"] = str(config_dir)
    os.environ["YOLO_AUTOINSTALL"] = "false"
    os.environ.setdefault("MPLCONFIGDIR", str(args.work_dir / "matplotlib"))
    os.environ.setdefault("PYTORCH_ENABLE_MPS_FALLBACK", "1")
    import matplotlib
    import onnx
    import torch
    from ultralytics import YOLO, settings

    if args.device == "mps":
        if not torch.backends.mps.is_available():
            raise ValueError("Metal acceleration is unavailable. Use --device cpu.")
        from ultralytics.utils import loss

        # Ultralytics 8.3.175 copies these pose constants to MPS without a cast.
        loss.OKS_SIGMA = loss.OKS_SIGMA.astype("float32")
    # Ultralytics checks for Arial even when plots are off. Use the local font.
    shutil.copyfile(matplotlib.get_data_path() + "/fonts/ttf/DejaVuSans.ttf", config_dir / "Arial.ttf")
    settings.update({"sync": False})
    detector = YOLO(str(args.weights), task="pose")
    detector.train(
        data=str(dataset), project=str(args.work_dir), name="train", exist_ok=True,
        epochs=args.epochs, imgsz=args.image_size, batch=args.batch, device=args.device,
        seed=args.seed, deterministic=True, workers=0, amp=False, plots=False,
        degrees=90.0,
    )
    model = YOLO(str(detector.trainer.best), task="pose")
    # Export raw candidates for the Birthday Bash decoder.
    exported = Path(model.export(
        format="onnx", imgsz=args.image_size, batch=1, opset=17, dynamic=False,
        simplify=False, nms=None, device="cpu",
    ))
    graph = onnx.load(exported)
    if args.min_detection_confidence is not None:
        set_detection_cutoff(graph, args.min_detection_confidence)
    onnx.checker.check_model(graph)
    output, = graph.graph.output
    dims = [dim.dim_value for dim in output.type.tensor_type.shape.dim]
    if len(dims) != 3 or dims[:2] != [1, 56] or dims[2] <= 0:
        raise ValueError(f"Unexpected pose tensor shape: {dims}")
    if args.min_detection_confidence is not None:
        onnx.save(graph, exported)
    args.assets_dir.mkdir(parents=True, exist_ok=True)
    target = args.assets_dir / "drawn_humanoid_pose.onnx"
    with tempfile.TemporaryDirectory(dir=args.assets_dir) as temporary:
        staging = Path(temporary) / target.name
        shutil.copyfile(exported, staging)
        staging.replace(target)
    print(f"Exported {target}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--annotations", type=Path, required=True)
    parser.add_argument("--images", type=Path, required=True, help="directory above amateur_drawings/")
    parser.add_argument("--work-dir", type=Path, required=True)
    parser.add_argument("--assets-dir", type=Path, default=Path("assets"))
    parser.add_argument("--subset-size", type=int, help="number of Drawings across both splits")
    parser.add_argument("--sample-manifest", type=Path, help="use the sample from stage-sample.py")
    parser.add_argument("--allow-partial", action="store_true", help="use only files present in a partial archive")
    parser.add_argument("--convert-only", action="store_true")
    parser.add_argument("--weights", type=Path, help="local Ultralytics pose checkpoint")
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--image-size", type=int, default=320)
    parser.add_argument("--min-detection-confidence", type=float, help="store a model cutoff in the ONNX export")
    parser.add_argument("--epochs", type=int, default=50)
    parser.add_argument("--batch", type=int, default=16)
    parser.add_argument("--device", default="cpu", help="cpu, mps, or a CUDA device number")
    args = parser.parse_args()
    args.images = args.images.resolve()
    args.work_dir = args.work_dir.resolve()
    if args.allow_partial and args.subset_size is None:
        parser.error("--allow-partial requires --subset-size")
    if args.sample_manifest and args.subset_size is not None:
        parser.error("Use only one of --sample-manifest and --subset-size")
    if not args.convert_only and (args.weights is None or not args.weights.is_file()):
        parser.error("Provide a local checkpoint with --weights")
    if args.image_size not in range(32, 641, 32):
        parser.error("--image-size must be a multiple of 32 from 32 to 640")
    if args.min_detection_confidence is not None and not 0.55 <= args.min_detection_confidence <= 1.0:
        parser.error("--min-detection-confidence must be between 0.55 and 1.0")
    if args.epochs < 1 or args.batch < 1:
        parser.error("--epochs and --batch must be positive")
    try:
        dataset = convert(args)
        if not args.convert_only:
            train_and_export(args, dataset)
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
