# Fine-tuned YOLOv8n-pose ONNX over Meta `.mar` Archives

Meta's `AnimatedDrawings` distributes `drawn_humanoid_detector.mar` and `drawn_humanoid_pose_estimator.mar` (~668 MB combined) as TorchServe archives built on legacy OpenMMLab (`mmcv-full==1.7.0`, `mmdet==2.27.0`), which require Python/PyTorch at runtime or fragile legacy `mmdeploy` exports. We instead fine-tune a single compact `YOLOv8n-pose` model offline on Meta's MIT-licensed Amateur Drawings Dataset (~180k drawings) and export one `.onnx` file for pure-Rust `ort` inference, keeping runtime dependencies minimal and inference fast on both Ryzen 7 5825U CPU and Apple M1.

## Considered Options

- **TorchServe / Python sidecar with `.mar` archives:** Rejected because it violates minimal-dependency Linux/macOS goals and adds heavy runtime memory overhead.
- **Direct `mmdeploy` ONNX conversion of `.mar`:** Rejected as a primary path due to legacy `mmcv-full` version pinning and two-stage model size (~668 MB), though kept as an offline accuracy benchmark.
