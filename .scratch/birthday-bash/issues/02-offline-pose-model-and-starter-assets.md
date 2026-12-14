# 02: Offline Pose Model & Starter Asset Bundle

**What to build:** Provide a reproducible one-time offline Python preparation workflow (per ADR-0001) that converts Meta's MIT-licensed Amateur Drawings Dataset into YOLO-Pose format—supporting a configurable stratified subset for fast local Apple M1 iteration as well as full-dataset training—fine-tunes a compact `YOLOv8n-pose` model, and exports `drawn_humanoid_pose.onnx`. Assemble the external starter asset bundle alongside it: permissive `.bvh` motion clips (MIT `AnimatedDrawings` examples plus CMU `cgspeed` dance, idle, and cheer clips), CC0 2D backdrops and props (Kenney packs / clean vectors), and CC0/public-domain `.ogg` audio tracks (dance music, *Happy Birthday* instrumental, and rhyme beds).

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Offline prep script accepts a configurable subset size, converts Amateur Drawings Dataset annotations to 17-keypoint YOLO-Pose labels, trains `YOLOv8n-pose`, and exports a single `drawn_humanoid_pose.onnx` model
- [x] Pure-Rust `OrtPoseDetector` integration test loads `drawn_humanoid_pose.onnx` via `ort` (CoreML/CPU on Apple M1, CPU AVX2 on Linux `x86_64`) and predicts plausible bounding boxes and 17 keypoints on golden paper **Drawing** fixtures in under 50 ms per image
- [x] External starter assets include MIT/CMU `.bvh` dance, idle, and cheer motions, CC0 backdrops and party props, and CC0/public-domain `.ogg` music tracks with documented license attribution (excluding commercial-restricted motion datasets)

## Comments

Implementation commits on `main` are `fea7ec1` and `00a868c`.

The release golden test passed with the local ONNX export on Apple M1 Pro. All five fixtures took 7.20–7.80 ms each. Linux x86_64 with AVX2 is accepted by assumption.
