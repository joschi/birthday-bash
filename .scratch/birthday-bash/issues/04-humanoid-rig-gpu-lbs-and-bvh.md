# 04: Humanoid Auto-Rigging, GPU LBS & BVH Motion Retargeting

**What to build:** Wire `OrtPoseDetector` into the upload pipeline so humanoid **Drawings** automatically receive a 17-joint **Humanoid Rig** (falling back automatically to a 3-bone **Wobble Rig** when detection or keypoint confidence is low), with segmented Linear Blend Skinning bone weights and limb depth ordering. On `/stage`, implement `GpuLbsDeformer` (`Three.js` `SkinnedMesh` and `Skeleton`) behind the pluggable `CharacterDeformer` interface (per ADR-0002) and retarget `.bvh` motion clips via `BVHLoader` so **Characters** perform gentle lobby idle/wave loops when paused and articulated dance motions.

**Blocked by:** 02: Offline Pose Model & Starter Asset Bundle, 03: Tracer Bullet Upload-to-Stage — Camera Upload, Shadow Cutout, Wobble Rig & Persistence

**Status:** resolved

## Renderer scope

[Ticket 03](03-upload-to-stage-wobble-tracer.md) added GPU skinning and procedural bounce for the **Wobble Rig**. Apply [ADR 0002](../../../docs/adr/0002-threejs-pluggable-lbs-over-arap.md) by using the shared `CharacterDeformer` interface and `GpuLbsDeformer` for both **Rig** types. Keep the procedural bounce for **Wobble Rigs** and add BVH retargeting for **Humanoid Rigs**.

## Acceptance criteria

- [x] Server runs `OrtPoseDetector` on uploaded **Drawings**, generating a 17-joint **Humanoid Rig** when confidence meets threshold and falling back to a **Wobble Rig** for non-humanoid figures or low confidence
- [x] Mesh generator computes per-vertex LBS bone weights (up to 4 bones, segmented by body part to prevent cross-limb tearing) and per-limb z-order layers
- [x] `/stage` implements `GpuLbsDeformer` behind a pluggable `CharacterDeformer` interface (`init`, `updatePose`, `dispose`), rendering articulated **Humanoid Rigs** alongside **Wobble Rigs**
- [x] BVH-to-2D retargeter adapts 3D `.bvh` bone orientations proportionally onto each **Character**'s unique limb lengths and plays idle/wave loops while no **Show Mode** track is active
- [x] Unit/contract tests verify retargeting math, `CharacterDeformer` disposal without leaks, and real-ONNX golden classification between humanoid and non-humanoid **Drawings**

## Rig selection examples

| Drawing or detector result | Expected result |
| --- | --- |
| The held-out upright humanoid Drawing, including its shadowed and rotated variants | A **Humanoid Rig** with 17 joints |
| The non-humanoid cake Drawing | A **Wobble Rig** |
| A readable Drawing with a detected box and keypoint confidence below the threshold | A **Wobble Rig** |
| A readable Drawing with confident face and torso keypoints and low confidence in all elbows, wrists, knees, and ankles | A **Wobble Rig** |
| A humanoid Drawing with touching limbs | A **Humanoid Rig** whose faces use separate vertices and joint weights for each limb layer |
| Blank paper with a shadow | A retry message and no new **Character** |

Use the [pose test fixtures](../../../tests/fixtures/pose/README.md) for the humanoid and cake examples.

## Comments

Implementation commits on `main` are `b3d43f8` and `127a798`.

- `make check` passed. It ran the Rust tests, lint, type checks, and all eight Playwright tests.
- The release golden tests passed with the local ONNX model on macOS arm64. The upright, shadowed, and rotated Drawings received Humanoid Rigs. The cake received a Wobble Rig. The detector rejected blank paper. Inference took 7.88 to 12.04 ms per fixture.
- Chromium returned to the initial WebGL buffer and texture counts after it removed both Rig types from the Stage.

### Standards

The review found one glossary issue and three readability issues. Commit `127a798` uses Rig terms for rest vectors, names the joint and layer identifiers, shares rest pose conversion, and uses distinct names for the coordinate references.

### Spec

Commit `127a798` adds limb confidence checks, gives each depth layer its own vertices, and verifies WebGL resource release. It also keeps the wave continuous through 180 degrees.

The Stage uses the idle and wave clips when there is no active track. It selects dance when it receives an active track state. Playwright supplied this state. Live playback control and audio sync are part of [ticket 07](07-curated-show-modes-and-audio-sync.md).

Linux x86_64 verification is open. [Ticket 08](08-release-packaging-and-10-character-load.md) covers cross-platform release and load checks.
