# 04: Humanoid Auto-Rigging, GPU LBS & BVH Motion Retargeting

**What to build:** Wire `OrtPoseDetector` into the upload pipeline so humanoid **Drawings** automatically receive a 17-joint **Humanoid Rig** (falling back automatically to a 3-bone **Wobble Rig** when detection or keypoint confidence is low), with segmented Linear Blend Skinning bone weights and limb depth ordering. On `/stage`, implement `GpuLbsDeformer` (`Three.js` `SkinnedMesh` and `Skeleton`) behind the pluggable `CharacterDeformer` interface (per ADR-0002) and retarget `.bvh` motion clips via `BVHLoader` so **Characters** perform gentle lobby idle/wave loops when paused and articulated dance motions.

**Blocked by:** 02: Offline Pose Model & Starter Asset Bundle, 03: Tracer Bullet Upload-to-Stage — Camera Upload, Shadow Cutout, Wobble Rig & Persistence

**Status:** ready-for-agent

- [ ] Server runs `OrtPoseDetector` on uploaded **Drawings**, generating a 17-joint **Humanoid Rig** when confidence meets threshold and falling back to a **Wobble Rig** for non-humanoid figures or low confidence
- [ ] Mesh generator computes per-vertex LBS bone weights (up to 4 bones, segmented by body part to prevent cross-limb tearing) and per-limb z-order layers
- [ ] `/stage` implements `GpuLbsDeformer` behind a pluggable `CharacterDeformer` interface (`init`, `updatePose`, `dispose`), rendering articulated **Humanoid Rigs** alongside **Wobble Rigs**
- [ ] BVH-to-2D retargeter adapts 3D `.bvh` bone orientations proportionally onto each **Character**'s unique limb lengths and plays idle/wave loops while no **Show Mode** track is active
- [ ] Unit/contract tests verify retargeting math, `CharacterDeformer` disposal without leaks, and real-ONNX golden classification between humanoid and non-humanoid **Drawings**
